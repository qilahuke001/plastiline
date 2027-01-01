use crate::lineart::{
    process_raw_view, CameraState, HiddenLineOptions, LineArtSnapshot, LineLayers, Pt2,
    RawExtractionResult, ShadedOverlay, SubViewLayers,
};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const PLASTICITY_URL: &str = "http://127.0.0.1:8982";

fn norm3(v: [f64; 3]) -> [f64; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-12);
    [v[0] / l, v[1] / l, v[2] / l]
}

pub fn angle_between_deg(a: [f64; 3], b: [f64; 3]) -> f64 {
    let na = norm3(a);
    let nb = norm3(b);
    let dot = (na[0] * nb[0] + na[1] * nb[1] + na[2] * nb[2]).clamp(-1.0, 1.0);
    dot.acos().to_degrees()
}

fn wrap_pi(mut a: f64) -> f64 {
    let two_pi = std::f64::consts::TAU;
    while a > std::f64::consts::PI {
        a -= two_pi;
    }
    while a < -std::f64::consts::PI {
        a += two_pi;
    }
    a
}

/// Convert turntable camera (direction, up) to spherical (azimuth, elevation) in radians.
/// Near the Z poles (|nz| > 0.995), extract azimuth from `up` so rotated Top/Bottom views
/// also restore their exact in-plane orientation.
fn cam_to_az_el(dir: [f64; 3], up: [f64; 3]) -> (f64, f64) {
    let nd = norm3(dir);
    let nu = norm3(up);
    let el = nd[2].clamp(-1.0, 1.0).asin();
    let az = if nd[2].abs() > 0.995 {
        if nd[2] > 0.0 {
            (-nu[1]).atan2(-nu[0])
        } else {
            nu[1].atan2(nu[0])
        }
    } else {
        nd[1].atan2(nd[0])
    };
    (az, el)
}

#[cfg(windows)]
mod win_orbit {
    use std::ffi::c_void;
    use std::thread;
    use std::time::Duration;

    type HWND = *mut c_void;
    type BOOL = i32;
    type LPARAM = isize;
    type WPARAM = usize;
    type UINT = u32;

    #[repr(C)]
    struct RECT {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    type EnumWindowsProc = unsafe extern "system" fn(HWND, LPARAM) -> BOOL;

    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(lp_enum_func: EnumWindowsProc, l_param: LPARAM) -> BOOL;
        fn IsWindowVisible(h_wnd: HWND) -> BOOL;
        fn IsIconic(h_wnd: HWND) -> BOOL;
        fn GetWindowThreadProcessId(h_wnd: HWND, lpdw_process_id: *mut u32) -> u32;
        fn GetClassNameW(h_wnd: HWND, lp_class_name: *mut u16, n_max_count: i32) -> i32;
        fn FindWindowExW(
            h_wnd_parent: HWND,
            h_wnd_child_after: HWND,
            lpsz_class: *const u16,
            lpsz_window: *const u16,
        ) -> HWND;
        fn GetClientRect(h_wnd: HWND, lp_rect: *mut RECT) -> BOOL;
        fn PostMessageW(h_wnd: HWND, msg: UINT, w_param: WPARAM, l_param: LPARAM) -> BOOL;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(dw_desired_access: u32, b_inherit_handle: BOOL, dw_process_id: u32) -> *mut c_void;
        fn QueryFullProcessImageNameW(
            h_process: *mut c_void,
            dw_flags: u32,
            lp_exe_name: *mut u16,
            lpdw_size: *mut u32,
        ) -> BOOL;
        fn CloseHandle(h_object: *mut c_void) -> BOOL;
    }

    unsafe fn process_exe_name(pid: u32) -> Option<String> {
        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
        let hproc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if hproc.is_null() {
            return None;
        }
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(hproc, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(hproc);
        if ok == 0 || len == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }

    unsafe extern "system" fn enum_cb(hwnd: HWND, l_param: LPARAM) -> BOOL {
        if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
            return 1;
        }
        let mut cls_buf = [0u16; 128];
        let clen = GetClassNameW(hwnd, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
        if clen <= 0 {
            return 1;
        }
        let cls = String::from_utf16_lossy(&cls_buf[..clen as usize]);
        if cls != "Chrome_WidgetWin_1" {
            return 1;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return 1;
        }
        if let Some(exe) = process_exe_name(pid) {
            let basename = exe
                .rsplit(|c| c == '\\' || c == '/')
                .next()
                .unwrap_or("")
                .to_lowercase();
            if basename.contains("plasticity") && !basename.contains("plastiline") {
                let slot = &mut *(l_param as *mut Option<HWND>);
                *slot = Some(hwnd);
                return 0;
            }
        }
        1
    }

    /// Locate Plasticity's Chromium viewport child HWND and client dimensions (without stealing focus).
    pub fn find_plasticity_canvas() -> Option<(usize, i32, i32)> {
        unsafe {
            let mut found: Option<HWND> = None;
            EnumWindows(enum_cb, (&mut found as *mut Option<HWND>) as LPARAM);
            let top = found?;
            let child_cls: Vec<u16> = "Chrome_RenderWidgetHostHWND\0".encode_utf16().collect();
            let rwh = FindWindowExW(top, std::ptr::null_mut(), child_cls.as_ptr(), std::ptr::null());
            let target = if !rwh.is_null() { rwh } else { top };
            let mut cr = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if GetClientRect(target, &mut cr) == 0 {
                return None;
            }
            let w = cr.right - cr.left;
            let h = cr.bottom - cr.top;
            if w < 120 || h < 120 {
                return None;
            }
            Some((target as usize, w, h))
        }
    }

    fn make_lparam(x: i32, y: i32) -> LPARAM {
        (((y as i16 as u16) as isize) << 16) | ((x as i16 as u16) as isize)
    }

    /// Post a non-intrusive background middle-mouse-button orbit drag to Plasticity's viewport HWND.
    /// Does not move the user's real cursor or steal window focus.
    pub fn post_mmb_drag(hwnd_val: usize, x0: i32, y0: i32, x1: i32, y1: i32, steps: i32) {
        const WM_MOUSEMOVE: UINT = 0x0200;
        const WM_MBUTTONDOWN: UINT = 0x0207;
        const WM_MBUTTONUP: UINT = 0x0208;
        const MK_MBUTTON: WPARAM = 0x0010;

        let hwnd = hwnd_val as HWND;
        let steps = steps.clamp(3, 18);
        unsafe {
            PostMessageW(hwnd, WM_MOUSEMOVE, 0, make_lparam(x0, y0));
            thread::sleep(Duration::from_millis(6));
            PostMessageW(hwnd, WM_MBUTTONDOWN, MK_MBUTTON, make_lparam(x0, y0));
            thread::sleep(Duration::from_millis(6));
            for i in 1..steps {
                let t = i as f64 / steps as f64;
                let xi = (x0 as f64 + (x1 - x0) as f64 * t).round() as i32;
                let yi = (y0 as f64 + (y1 - y0) as f64 * t).round() as i32;
                PostMessageW(hwnd, WM_MOUSEMOVE, MK_MBUTTON, make_lparam(xi, yi));
                thread::sleep(Duration::from_millis(4));
            }
            PostMessageW(hwnd, WM_MOUSEMOVE, MK_MBUTTON, make_lparam(x1, y1));
            thread::sleep(Duration::from_millis(6));
            PostMessageW(hwnd, WM_MBUTTONUP, 0, make_lparam(x1, y1));
            thread::sleep(Duration::from_millis(50));
        }
    }
}

#[cfg(not(windows))]
mod win_orbit {
    pub fn find_plasticity_canvas() -> Option<(usize, i32, i32)> {
        None
    }
    pub fn post_mmb_drag(_hwnd_val: usize, _x0: i32, _y0: i32, _x1: i32, _y1: i32, _steps: i32) {}
}

pub struct PlasticityClient {
    agent: ureq::Agent,
    session_id: Option<String>,
    req_id: AtomicU64,
    wait_notifier: Option<Box<dyn Fn(&str) + Send>>,
}

const NAMED_VIEWS: &[(&str, &str, [f64; 3], [f64; 3])] = &[
    ("front", "正视图", [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]),
    ("back", "背视图", [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
    ("right", "右视图", [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
    ("left", "左视图", [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
    ("top", "顶视图", [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
    ("bottom", "底视图", [0.0, 0.0, -1.0], [0.0, -1.0, 0.0]),
    ("iso", "右前等轴", [0.57735027, -0.57735027, 0.57735027], [-0.40824829, 0.40824829, 0.81649658]),
    ("isoTL", "左前等轴", [-0.57735027, -0.57735027, 0.57735027], [0.40824829, 0.40824829, 0.81649658]),
    ("isoBL", "左前仰视", [-0.57735027, -0.57735027, -0.57735027], [-0.40824829, -0.40824829, 0.81649658]),
    ("isoBR", "右前仰视", [0.57735027, -0.57735027, -0.57735027], [0.40824829, -0.40824829, 0.81649658]),
];

pub fn resolve_named_view(view_mode: &str, cam: &CameraState) -> (&'static str, &'static str, f64) {
    for &(key, label, _, _) in NAMED_VIEWS {
        if key == view_mode {
            return (key, label, 0.0);
        }
    }
    let d = cam.direction;
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-9);
    let nx = d[0] / len;
    let ny = d[1] / len;
    let nz = d[2] / len;

    // 1. Check 6 axial (2D orthographic face-on) views first:
    // Only snap to a flat 2D axial view if the camera is genuinely face-on (within 10 deg of the axis).
    let mut best_axial = ("front", "正视图", -2.0_f64);
    for &(key, label, dir, _) in &NAMED_VIEWS[..6] {
        let dot = nx * dir[0] + ny * dir[1] + nz * dir[2];
        if dot > best_axial.2 {
            best_axial = (key, label, dot);
        }
    }
    let axial_angle = best_axial.2.clamp(-1.0, 1.0).acos().to_degrees();
    if axial_angle <= 10.0 {
        return (best_axial.0, best_axial.1, axial_angle);
    }

    // 2. Camera is a 3D oblique view (> 10 deg off every pure axis):
    // Prefer matching one of the 4 3D isometric views (iso / isoTL / isoBL / isoBR) when facing the front hemisphere
    // so oblique 3D angles (e.g. 20 deg tilted from bottom like #5) keep a 3D perspective instead of collapsing to a flat 2D square.
    let mut best_iso = ("iso", "右前等轴", -2.0_f64);
    for &(key, label, dir, _) in &NAMED_VIEWS[6..] {
        let dot = nx * dir[0] + ny * dir[1] + nz * dir[2];
        if dot > best_iso.2 {
            best_iso = (key, label, dot);
        }
    }
    let iso_angle = best_iso.2.clamp(-1.0, 1.0).acos().to_degrees();

    // If camera is within 50 deg of a 3D isometric view, prefer the 3D iso view over collapsing to a flat axial face
    if iso_angle <= 50.0 {
        return (best_iso.0, best_iso.1, iso_angle);
    }

    // Otherwise (back hemisphere where Plasticity has no back-iso named view), fall back to closest axial view
    (best_axial.0, best_axial.1, axial_angle)
}

impl PlasticityClient {
    pub fn new() -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(2))
            .timeout_read(Duration::from_secs(45))
            .build();
        Self {
            agent,
            session_id: None,
            req_id: AtomicU64::new(1),
            wait_notifier: None,
        }
    }

    pub fn set_wait_notifier<F>(&mut self, f: F)
    where
        F: Fn(&str) + Send + 'static,
    {
        self.wait_notifier = Some(Box::new(f));
    }

    fn next_id(&self) -> u64 {
        self.req_id.fetch_add(1, Ordering::Relaxed)
    }

    fn post_rpc(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let body = json!({
            "jsonrpc": "2.0",
            "id": self.next_id(),
            "method": method,
            "params": params
        });
        let mut req = self
            .agent
            .post(PLASTICITY_URL)
            .set("Content-Type", "application/json")
            .set("Accept", "application/json, text/event-stream");
        if let Some(sid) = &self.session_id {
            req = req.set("Mcp-Session-Id", sid);
        }
        let resp = req
            .send_json(body)
            .map_err(|e| format!("Plasticity 连接失败 (127.0.0.1:8982): {}", e))?;

        if let Some(sid) = resp.header("mcp-session-id").or_else(|| resp.header("Mcp-Session-Id")) {
            self.session_id = Some(sid.to_string());
        }

        let ct = resp.header("content-type").unwrap_or("").to_lowercase();
        let mut text = String::new();
        {
            use std::io::Read;
            resp.into_reader()
                .take(128 * 1024 * 1024)
                .read_to_string(&mut text)
                .map_err(|e| format!("读取 Plasticity 响应失败: {}", e))?;
        }

        let parsed: Value = if ct.contains("text/event-stream") || text.starts_with("event:") || text.starts_with("data:") {
            let mut last_json = None;
            for line in text.lines() {
                if let Some(rest) = line.strip_prefix("data:") {
                    let trimmed = rest.trim();
                    if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
                        if v.get("result").is_some() || v.get("error").is_some() {
                            last_json = Some(v);
                        }
                    }
                }
            }
            last_json.ok_or_else(|| {
                let preview: String = text.chars().take(120).collect();
                format!("无法解析 Plasticity SSE 响应: {}", preview)
            })?
        } else {
            serde_json::from_str(&text).map_err(|e| {
                let preview: String = text.chars().take(120).collect();
                format!("Plasticity JSON 解析失败: {} ({})", e, preview)
            })?
        };

        if let Some(err) = parsed.get("error") {
            return Err(format!("Plasticity RPC 错误: {}", err));
        }
        Ok(parsed.get("result").cloned().unwrap_or(Value::Null))
    }

    pub fn ensure_initialized(&mut self) -> Result<(), String> {
        if self.session_id.is_some() {
            return Ok(());
        }
        let _ = self.post_rpc(
            "initialize",
            json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "PlastiLine", "version": "2.0.2" }
            }),
        )?;
        // Send initialized notification (best-effort)
        let mut req = self
            .agent
            .post(PLASTICITY_URL)
            .set("Content-Type", "application/json")
            .set("Accept", "application/json, text/event-stream");
        if let Some(sid) = &self.session_id {
            req = req.set("Mcp-Session-Id", sid);
        }
        let _ = req.send_json(json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        }));
        Ok(())
    }

    fn call_tool(&mut self, name: &str, arguments: Value) -> Result<Value, String> {
        let (val, _imgs) = self.call_tool_with_images(name, arguments)?;
        Ok(val)
    }

    fn call_tool_with_images(
        &mut self,
        name: &str,
        arguments: Value,
    ) -> Result<(Value, Vec<String>), String> {
        if let Err(e) = self.ensure_initialized() {
            self.session_id = None;
            return Err(e);
        }
        let res = match self.post_rpc("tools/call", json!({ "name": name, "arguments": arguments })) {
            Ok(v) => v,
            Err(_) => {
                self.session_id = None;
                self.ensure_initialized()?;
                self.post_rpc("tools/call", json!({ "name": name, "arguments": arguments }))?
            }
        };

        let mut text_val: Option<Value> = None;
        let mut images: Vec<String> = Vec::new();
        if let Some(arr) = res.get("content").and_then(|c| c.as_array()) {
            for item in arr {
                if item.get("type").and_then(|x| x.as_str()) == Some("image") {
                    if let Some(b64) = item.get("data").and_then(|x| x.as_str()) {
                        images.push(b64.to_string());
                    }
                } else if text_val.is_none() {
                    if let Some(t) = item.get("text").and_then(|x| x.as_str()) {
                        if let Ok(v) = serde_json::from_str::<Value>(t) {
                            if let Some(err) = v.get("error") {
                                return Err(format!("Plasticity 执行错误: {}", err));
                            }
                            text_val = Some(v);
                        } else {
                            text_val = Some(Value::String(t.to_string()));
                        }
                    }
                }
            }
        }
        Ok((text_val.unwrap_or(res), images))
    }

    pub fn status_frame_info(&mut self) -> Result<(CameraState, f64, Option<String>, Option<String>), String> {
        let (cam, aspect, fp, ac, _, _) = self.status_frame_info_full()?;
        Ok((cam, aspect, fp, ac))
    }

    pub fn status_frame_info_full(
        &mut self,
    ) -> Result<(CameraState, f64, Option<String>, Option<String>, bool, bool), String> {
        let st = self.call_tool("status", json!({}))?;
        let frame = st
            .get("frame")
            .ok_or_else(|| "Plasticity status 未返回视口信息".to_string())?;
        let cam = frame
            .get("camera")
            .ok_or_else(|| "Plasticity status 未返回相机信息".to_string())?;
        let parse3 = |k: &str, def: [f64; 3]| -> [f64; 3] {
            cam.get(k)
                .and_then(|a| a.as_array())
                .filter(|a| a.len() >= 3)
                .map(|a| [
                    a[0].as_f64().unwrap_or(def[0]),
                    a[1].as_f64().unwrap_or(def[1]),
                    a[2].as_f64().unwrap_or(def[2]),
                ])
                .unwrap_or(def)
        };
        let fw = frame.get("width").and_then(|v| v.as_f64()).unwrap_or(1600.0).max(1.0);
        let fh = frame.get("height").and_then(|v| v.as_f64()).unwrap_or(900.0).max(1.0);
        let aspect = (fw / fh).clamp(0.25, 6.0);
        let camera = CameraState {
            direction: parse3("direction", [0.57735, -0.57735, 0.57735]),
            up: parse3("up", [-0.40825, 0.40825, 0.81650]),
            target: parse3("target", [0.0, 0.0, 0.0]),
            height: cam.get("height").and_then(|v| v.as_f64()).unwrap_or(0.25),
            projection: frame
                .get("projection")
                .and_then(|p| p.as_str())
                .unwrap_or("orthographic")
                .to_string(),
        };
        let file_path = st
            .get("filePath")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let active_command = st
            .get("activeCommand")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let viewport_visible = st
            .get("visibility")
            .and_then(|v| v.as_str())
            .map_or(true, |s| s == "visible");
        let sel_count = st
            .get("selection")
            .and_then(|s| s.as_object())
            .map(|obj| {
                ["solids", "sheets", "groups", "faces", "edges", "vertices"]
                    .iter()
                    .map(|k| obj.get(*k).and_then(|v| v.as_u64()).unwrap_or(0))
                    .sum::<u64>()
            })
            .unwrap_or(0);
        Ok((camera, aspect, file_path, active_command, sel_count > 0, viewport_visible))
    }

    /// Detect Plasticity Isolate Mode (`.`) when selection is empty:
    /// Plasticity 27.1's `scene.isHidden` / `scene.isVisible` do not reflect Isolate Mode,
    /// whereas `screenshot` renders ONLY the currently isolated bodies on a transparent canvas.
    /// Returns `Some(isolated_body_ids)` only when Isolate Mode is empirically detected;
    /// returns `None` in Normal Mode (zero false positives) or when selection is non-empty.
    pub fn detect_isolated_body_ids(
        &mut self,
        live_cam: &CameraState,
        has_selection: bool,
        viewport_visible: bool,
    ) -> Option<Vec<i64>> {
        if has_selection || !viewport_visible || live_cam.projection != "orthographic" {
            return None;
        }
        let cam_h = live_cam.height;
        if !cam_h.is_finite() || cam_h <= 1e-6 {
            return None;
        }

        // 1. Grab read-only live viewport screenshot (reflects Isolate Mode exactly)
        let (_, images) = self.call_tool_with_images("screenshot", json!({})).ok()?;
        let live_b64 = images.first()?;
        let (lw, lh, live_rgba) = decode_png_rgba_b64(live_b64)?;
        if lw < 16 || lh < 16 {
            return None;
        }

        // Build half-res alpha masks (dil1 ~2px & dil2 ~4px)
        let gw = (lw + 1) / 2;
        let gh = (lh + 1) / 2;
        let mut alpha_half = vec![0u8; gw * gh];
        let mut painted_px = 0usize;
        for y in 0..lh {
            let row = y * lw * 4;
            let hy = y / 2;
            let hrow = hy * gw;
            for x in 0..lw {
                if live_rgba[row + x * 4 + 3] > 10 {
                    painted_px += 1;
                    alpha_half[hrow + (x / 2)] = 1;
                }
            }
        }
        if painted_px < 16 {
            return None;
        }

        let dilate_half = |src: &[u8], rad: isize| -> Vec<u8> {
            let mut dst = vec![0u8; gw * gh];
            for y in 0..gh {
                let row = y * gw;
                for x in 0..gw {
                    if src[row + x] == 0 {
                        continue;
                    }
                    let y0 = (y as isize - rad).max(0) as usize;
                    let y1 = (y as isize + rad).min(gh as isize - 1) as usize;
                    let x0 = (x as isize - rad).max(0) as usize;
                    let x1 = (x as isize + rad).min(gw as isize - 1) as usize;
                    for yy in y0..=y1 {
                        let drow = yy * gw;
                        for xx in x0..=x1 {
                            dst[drow + xx] = 1;
                        }
                    }
                }
            }
            dst
        };

        let mask_dil1 = dilate_half(&alpha_half, 1);
        let mask_dil2 = dilate_half(&alpha_half, 2);

        let pack_bits_b64 = |mask: &[u8]| -> String {
            let mut packed = vec![0u8; (mask.len() + 7) / 8];
            for (i, &v) in mask.iter().enumerate() {
                if v != 0 {
                    packed[i >> 3] |= 1u8 << (i & 7);
                }
            }
            encode_b64_bytes(&packed)
        };
        let dil1_b64 = pack_bits_b64(&mask_dil1);
        let dil2_b64 = pack_bits_b64(&mask_dil2);

        // 2. Stage 1 inside Plasticity JS: project ALL mesh vertices of ALL non-hidden bodies onto half-res masks
        let stage1_cfg = json!({
            "lw": lw,
            "lh": lh,
            "gw": gw,
            "gh": gh,
            "dir": live_cam.direction,
            "up": live_cam.up,
            "tgt": live_cam.target,
            "camH": cam_h,
            "dil1B64": dil1_b64,
            "dil2B64": dil2_b64
        });
        let stage1_code = format!(
            r#"const CFG = {stage1_cfg};
function isEffectivelyHidden(ref) {{
  let cur = ref;
  while (cur !== undefined && cur !== null) {{
    if (scene.isHidden(cur)) return true;
    if (typeof scene.isVisible === "function" && !scene.isVisible(cur)) return true;
    cur = scene.parent(cur);
  }}
  return false;
}}
const ids = [...scene.solids, ...scene.sheets].filter(id => !isEffectivelyHidden(id));
if (ids.length <= 1) return {{ total: ids.length, rejected: 0, survivors: ids }};
function b64ToBytes(b64) {{
  const chars = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  const lut = new Int16Array(128).fill(-1);
  for (let i = 0; i < chars.length; i++) lut[chars.charCodeAt(i)] = i;
  const out = new Uint8Array(Math.floor(b64.length * 3 / 4));
  let o = 0, buf = 0, bits = 0;
  for (let i = 0; i < b64.length; i++) {{
    const c = b64.charCodeAt(i);
    if (c === 61) break;
    const v = c < 128 ? lut[c] : -1;
    if (v < 0) continue;
    buf = (buf << 6) | v; bits += 6;
    if (bits >= 8) {{ bits -= 8; out[o++] = (buf >> bits) & 255; }}
  }}
  return out;
}}
const m1 = b64ToBytes(CFG.dil1B64);
const m2 = b64ToBytes(CFG.dil2B64);
const gw = CFG.gw, gh = CFG.gh, lw = CFG.lw, lh = CFG.lh;
const hasBit = (m, hx, hy) => {{
  if (hx < 0 || hx >= gw || hy < 0 || hy >= gh) return false;
  const idx = hy * gw + hx;
  return ((m[idx >> 3] >> (idx & 7)) & 1) !== 0;
}};
const norm3 = (v) => {{ const l = Math.hypot(v[0],v[1],v[2])||1; return [v[0]/l,v[1]/l,v[2]/l]; }};
const cross3 = (a,b) => [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]];
const z = norm3(CFG.dir);
let x = cross3(CFG.up, z);
if (Math.hypot(x[0],x[1],x[2]) < 1e-6) x = cross3([0,1,0], z);
x = norm3(x);
const y = cross3(z, x);
const tx = CFG.tgt[0], ty = CFG.tgt[1], tz = CFG.tgt[2];
const scaleY = lh / CFG.camH;
const ff = render.facetFaces(ids, {{ curveChordTolerance: 0.025 }});
const pos = ff.faces && ff.faces.positions ? ff.faces.positions : [];
const posOff = ff.faces && ff.faces.positionOffsets ? ff.faces.positionOffsets : [];
let rejected = 0;
const survivors = [];
for (let b = 0; b < ids.length; b++) {{
  const s = posOff[b] || 0;
  const e = (b + 1 < posOff.length) ? posOff[b + 1] : pos.length;
  const nV = Math.floor((e - s) / 3);
  if (nV === 0) continue;
  const step = nV > 1200 ? Math.floor(nV / 1200) : 1;
  let inFrustum = 0, out2 = 0, out1 = 0;
  for (let i = 0; i < nV; i += step) {{
    const o = s + i * 3;
    const dx = pos[o] - tx, dy = pos[o+1] - ty, dz = pos[o+2] - tz;
    const cx = dx*x[0] + dy*x[1] + dz*x[2];
    const cy = dx*y[0] + dy*y[1] + dz*y[2];
    const sx = lw * 0.5 + cx * scaleY;
    const sy = lh * 0.5 - cy * scaleY;
    if (sx >= 6 && sx < lw - 6 && sy >= 6 && sy < lh - 6) {{
      inFrustum++;
      const hx = Math.floor(sx * 0.5), hy = Math.floor(sy * 0.5);
      if (!hasBit(m2, hx, hy)) out2++;
      if (!hasBit(m1, hx, hy)) out1++;
    }}
  }}
  if (inFrustum === 0) continue;
  if (inFrustum >= 3 && out2 * 100 >= inFrustum * 15) {{
    rejected++;
  }} else if (out2 === 0 && out1 * 100 <= inFrustum * 8) {{
    survivors.push(ids[b]);
  }} else if (out2 > 0) {{
    rejected++;
  }}
}}
return {{ total: ids.length, rejected, survivors }};"#
        );

        let st1_reply = self
            .call_tool(
                "execute",
                json!({
                    "code": stage1_code,
                    "preview": true,
                    "description": "Detect Plasticity Isolate Mode via viewport alpha projection"
                }),
            )
            .ok()?;
        let st1 = st1_reply.get("value")?;
        let rejected = st1.get("rejected").and_then(|v| v.as_u64()).unwrap_or(0);
        if rejected == 0 {
            return None;
        }
        let survivors: Vec<i64> = st1
            .get("survivors")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|x| x.as_i64()).collect())
            .unwrap_or_default();
        if survivors.is_empty() {
            return None;
        }
        if survivors.len() == 1 {
            return Some(survivors);
        }

        // 3. Stage 2: verify each survivor against full-res `screenshot` alpha (1px),
        // tight 1px CAD edges (3 samples/edge), and exact pixel-aligned `capture` luma diff!
        let cap_h = (lh.min(640) as usize).max(256);
        let cap_w = (((cap_h as f64) * (lw as f64) / (lh as f64)).round() as usize).max(256);
        let stage2_cfg = json!({
            "survivors": survivors,
            "lw": lw,
            "lh": lh,
            "capW": cap_w,
            "capH": cap_h,
            "dir": live_cam.direction,
            "up": live_cam.up,
            "tgt": live_cam.target,
            "camH": cam_h
        });
        let stage2_code = format!(
            r#"const CFG = {stage2_cfg};
const norm3 = (v) => {{ const l = Math.hypot(v[0],v[1],v[2])||1; return [v[0]/l,v[1]/l,v[2]/l]; }};
const cross3 = (a,b) => [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]];
const z = norm3(CFG.dir);
let x = cross3(CFG.up, z);
if (Math.hypot(x[0],x[1],x[2]) < 1e-6) x = cross3([0,1,0], z);
x = norm3(x);
const y = cross3(z, x);
const dist = Math.max(CFG.camH * 4.0, 20.0);
const tgt = CFG.tgt;
const eye = [tgt[0]+z[0]*dist, tgt[1]+z[1]*dist, tgt[2]+z[2]*dist];
const viewMat = new Float64Array([x[0],x[1],x[2],0, y[0],y[1],y[2],0, z[0],z[1],z[2],0, eye[0],eye[1],eye[2],1]);
const S = CFG.camH * 0.5;
const projMat = new Float64Array([1/S,0,0,0, 0,1/S,0,0, 0,0,-2/(dist*4-0.001),0, 0,0,-(dist*4+0.001)/(dist*4-0.001),1]);
const I = new Float64Array([1,0,0,0, 0,1,0,0, 0,0,1,0, 0,0,0,1]);
const hlr = render.hiddenLines(CFG.survivors, {{
  camera: {{ projection: projMat, view: viewMat, viewport: I }},
  includeEdges: true,
  includeSilhouette: true,
  includeSmooth: false,
  includeInvisible: false,
  curveChordTolerance: 0.002,
  curveChordAngle: 12 * Math.PI / 180
}});
const geo = hlr.geo, meta = hlr.meta;
const nRows = Math.floor(meta.length / 13);
const perBody = new Map();
for (const id of CFG.survivors) perBody.set(id, {{ pts: [], vpts: [], minX: 1e9, maxX: -1e9, minY: 1e9, maxY: -1e9 }});
const lw = CFG.lw, lh = CFG.lh;
const addPt = (st, nx, ny) => {{
  const sx = lw * 0.5 + nx * (lh * 0.5);
  const sy = lh * 0.5 - ny * (lh * 0.5);
  if (sx < 2 || sx >= lw - 2 || sy < 2 || sy >= lh - 2) return;
  if (sx < st.minX) st.minX = sx; if (sx > st.maxX) st.maxX = sx;
  if (sy < st.minY) st.minY = sy; if (sy > st.maxY) st.maxY = sy;
  if (st.pts.length < 72) st.pts.push([Math.round(sx * 10) / 10, Math.round(sy * 10) / 10]);
}};
for (let i = 0; i < nRows; i++) {{
  const o = i * 13;
  if (meta[o + 8] === 1007) continue;
  const bid = meta[o + 1];
  const st = perBody.get(bid);
  if (!st) continue;
  const c7 = meta[o + 7], off = meta[o + 11], len = meta[o + 12];
  if (len <= 0) continue;
  if (c7 === 3005 && len === 5) {{
    addPt(st, geo[off] + geo[off+2], geo[off+1]);
    addPt(st, geo[off] - geo[off+2], geo[off+1]);
    addPt(st, geo[off], geo[off+1] + geo[off+3]);
    addPt(st, geo[off], geo[off+1] - geo[off+3]);
  }} else if (c7 === 3004 && len === 11) {{
    addPt(st, geo[off+5], geo[off+6]);
    addPt(st, geo[off+7], geo[off+8]);
  }} else if (len >= 2) {{
    const x0 = geo[off], y0 = geo[off+1], x1 = geo[off+(len-1)*2], y1 = geo[off+(len-1)*2+1];
    const mid = Math.floor(len / 2);
    addPt(st, geo[off + mid*2], geo[off + mid*2 + 1]);
    if (len === 2) {{
      addPt(st, x0 + (x1 - x0) * 0.25, y0 + (y1 - y0) * 0.25);
      addPt(st, x0 + (x1 - x0) * 0.75, y0 + (y1 - y0) * 0.75);
    }} else {{
      const q1 = Math.floor(len / 4), q3 = Math.floor((len * 3) / 4);
      addPt(st, geo[off + q1*2], geo[off + q1*2 + 1]);
      addPt(st, geo[off + q3*2], geo[off + q3*2 + 1]);
    }}
  }}
}}
const ff = render.facetFaces(CFG.survivors, {{ curveChordTolerance: 0.02 }});
const pos = ff.faces && ff.faces.positions ? ff.faces.positions : [];
const posOff = ff.faces && ff.faces.positionOffsets ? ff.faces.positionOffsets : [];
const scaleY = lh / CFG.camH;
let uMinX = 1e9, uMaxX = -1e9, uMinY = 1e9, uMaxY = -1e9;
for (let b = 0; b < CFG.survivors.length; b++) {{
  const st = perBody.get(CFG.survivors[b]);
  const s = posOff[b] || 0;
  const e = (b + 1 < posOff.length) ? posOff[b + 1] : pos.length;
  const nV = Math.floor((e - s) / 3);
  const vStep = nV > 160 ? Math.floor(nV / 160) : 1;
  for (let i = 0; i < nV; i++) {{
    const o = s + i * 3;
    const dx = pos[o] - tgt[0], dy = pos[o+1] - tgt[1], dz = pos[o+2] - tgt[2];
    const cx = dx*x[0] + dy*x[1] + dz*x[2];
    const cy = dx*y[0] + dy*y[1] + dz*y[2];
    if (cx < uMinX) uMinX = cx; if (cx > uMaxX) uMaxX = cx;
    if (cy < uMinY) uMinY = cy; if (cy > uMaxY) uMaxY = cy;
    if (i % vStep === 0) {{
      const sx = lw * 0.5 + cx * scaleY;
      const sy = lh * 0.5 - cy * scaleY;
      if (sx >= 2 && sx < lw - 2 && sy >= 2 && sy < lh - 2) {{
        st.vpts.push([Math.round(sx), Math.round(sy)]);
      }}
    }}
  }}
}}
capture({{
  label: "isolate_verify",
  bodies: CFG.survivors,
  camera: {{ direction: CFG.dir, up: CFG.up }},
  projection: "orthographic",
  margin: 0.0,
  width: CFG.capW,
  height: CFG.capH,
  background: "transparent",
  shading: "viewport"
}});
const bodyEdges = [];
for (const [id, st] of perBody.entries()) {{
  if (st.pts.length > 0) {{
    bodyEdges.push({{ id, pts: st.pts, vpts: st.vpts, box: [st.minX, st.minY, st.maxX, st.maxY] }});
  }}
}}
return {{ bodyEdges, unionCamBox: [uMinX, uMinY, uMaxX, uMaxY] }};"#
        );

        let (st2_reply, st2_imgs) = self
            .call_tool_with_images(
                "execute",
                json!({
                    "code": stage2_code,
                    "preview": true,
                    "description": "Verify isolated bodies against live viewport edges"
                }),
            )
            .ok()?;
        let st2_val = st2_reply.get("value")?;
        let body_edges = st2_val.get("bodyEdges").and_then(|v| v.as_array())?;

        let mut live_edge = vec![0u8; lw * lh];
        for y in 1..(lh - 1) {
            let row = y * lw * 4;
            for x in 1..(lw - 1) {
                let i = row + x * 4;
                let a = live_rgba[i + 3];
                if a < 30 {
                    continue;
                }
                let lum = 0.299 * (live_rgba[i] as f32)
                    + 0.587 * (live_rgba[i + 1] as f32)
                    + 0.114 * (live_rgba[i + 2] as f32);
                let a_min = live_rgba[i - 4 + 3]
                    .min(live_rgba[i + 4 + 3])
                    .min(live_rgba[i - lw * 4 + 3])
                    .min(live_rgba[i + lw * 4 + 3]);
                let lum_l = 0.299 * (live_rgba[i - 4] as f32)
                    + 0.587 * (live_rgba[i - 4 + 1] as f32)
                    + 0.114 * (live_rgba[i - 4 + 2] as f32);
                let lum_r = 0.299 * (live_rgba[i + 4] as f32)
                    + 0.587 * (live_rgba[i + 4 + 1] as f32)
                    + 0.114 * (live_rgba[i + 4 + 2] as f32);
                let lum_u = 0.299 * (live_rgba[i - lw * 4] as f32)
                    + 0.587 * (live_rgba[i - lw * 4 + 1] as f32)
                    + 0.114 * (live_rgba[i - lw * 4 + 2] as f32);
                let lum_d = 0.299 * (live_rgba[i + lw * 4] as f32)
                    + 0.587 * (live_rgba[i + lw * 4 + 1] as f32)
                    + 0.114 * (live_rgba[i + lw * 4 + 2] as f32);
                let grad = (lum_r - lum_l).abs().max((lum_d - lum_u).abs());
                if lum < 36.0 || a_min < 128 || grad > 35.0 {
                    live_edge[y * lw + x] = 1;
                }
            }
        }
        let has_live_edge = |px: f64, py: f64, rad: isize| -> bool {
            let ix = px.round() as isize;
            let iy = py.round() as isize;
            for dy in -rad..=rad {
                let yy = iy + dy;
                if yy < 0 || yy >= lh as isize {
                    continue;
                }
                let row = (yy as usize) * lw;
                for dx in -rad..=rad {
                    let xx = ix + dx;
                    if xx >= 0 && xx < lw as isize && live_edge[row + (xx as usize)] != 0 {
                        return true;
                    }
                }
            }
            false
        };

        let cand_decoded = st2_imgs.first().and_then(|b64| decode_png_rgba_b64(b64));
        let union_cam_box = st2_val.get("unionCamBox").and_then(|v| v.as_array()).and_then(|a| {
            if a.len() >= 4 {
                Some([a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?, a[3].as_f64()?])
            } else {
                None
            }
        });
        let cand_alpha_box = cand_decoded.as_ref().map(|(cw, ch, crgba)| {
            let (mut x0, mut y0, mut x1, mut y1) = (*cw, *ch, 0usize, 0usize);
            for y in 0..*ch {
                let row = y * cw * 4;
                for x in 0..*cw {
                    if crgba[row + x * 4 + 3] > 10 {
                        x0 = x0.min(x);
                        y0 = y0.min(y);
                        x1 = x1.max(x);
                        y1 = y1.max(y);
                    }
                }
            }
            (x0, y0, x1, y1)
        });

        let dark_density = |rgba: &[u8], w: usize, h: usize, x0: f64, y0: f64, x1: f64, y1: f64| -> (f64, usize) {
            let ix0 = (x0.floor() as isize).clamp(0, w as isize - 1) as usize;
            let iy0 = (y0.floor() as isize).clamp(0, h as isize - 1) as usize;
            let ix1 = (x1.ceil() as isize).clamp(0, w as isize - 1) as usize;
            let iy1 = (y1.ceil() as isize).clamp(0, h as isize - 1) as usize;
            let mut tot = 0usize;
            let mut dark = 0usize;
            for y in iy0..=iy1 {
                let row = y * w * 4;
                for x in ix0..=ix1 {
                    let i = row + x * 4;
                    let a = rgba[i + 3];
                    tot += 1;
                    if a > 100 {
                        let lum = 0.299 * (rgba[i] as f32)
                            + 0.587 * (rgba[i + 1] as f32)
                            + 0.114 * (rgba[i + 2] as f32);
                        if lum < 32.0 {
                            dark += 1;
                        }
                    }
                }
            }
            if tot == 0 { (0.0, 0) } else { (dark as f64 / tot as f64, tot) }
        };

        let has_live_alpha1 = |px: f64, py: f64| -> bool {
            let ix = px.round() as isize;
            let iy = py.round() as isize;
            for dy in -1..=1 {
                let yy = iy + dy;
                if yy < 0 || yy >= lh as isize {
                    continue;
                }
                let row = (yy as usize) * lw * 4;
                for dx in -1..=1 {
                    let xx = ix + dx;
                    if xx >= 0 && xx < lw as isize && live_rgba[row + (xx as usize) * 4 + 3] > 10 {
                        return true;
                    }
                }
            }
            false
        };

        let scale_live = (lh as f64) / cam_h;
        let mut verified: Vec<i64> = Vec::new();
        for entry in body_edges {
            let Some(bid) = entry.get("id").and_then(|v| v.as_i64()) else { continue };
            let Some(pts) = entry.get("pts").and_then(|v| v.as_array()) else { continue };
            if pts.is_empty() {
                continue;
            }
            // Check 1: full-res 1px alpha containment on all sampled mesh vertices
            if let Some(vpts) = entry.get("vpts").and_then(|v| v.as_array()) {
                let mut v_out = 0usize;
                for vp in vpts {
                    if let Some(pa) = vp.as_array() {
                        if let (Some(px), Some(py)) = (pa.first().and_then(|v| v.as_f64()), pa.get(1).and_then(|v| v.as_f64())) {
                            if !has_live_alpha1(px, py) {
                                v_out += 1;
                            }
                        }
                    }
                }
                if !vpts.is_empty() && v_out * 100 > vpts.len() * 2 {
                    continue;
                }
            }
            // Check 2: tight 1px CAD edge match on live `screenshot`
            let mut hits = 0usize;
            for p in pts {
                if let Some(pa) = p.as_array() {
                    if let (Some(px), Some(py)) = (pa.first().and_then(|v| v.as_f64()), pa.get(1).and_then(|v| v.as_f64())) {
                        if has_live_edge(px, py, 1) {
                            hits += 1;
                        }
                    }
                }
            }
            let hit_ratio = (hits as f64) / (pts.len() as f64);
            if hit_ratio < 0.72 {
                continue;
            }

            // Check 3: for tiny parts (bolts/rivets) sitting right on top of a larger body's crease,
            // verify that `live` actually shows the same dense dark edge cluster as `cand`!
            let mut reject_tiny = false;
            if let (Some(box_arr), Some((cw, ch, crgba)), Some(ub), Some((ax0, ay0, ax1, ay1))) = (
                entry.get("box").and_then(|v| v.as_array()),
                cand_decoded.as_ref(),
                union_cam_box,
                cand_alpha_box,
            ) {
                if box_arr.len() >= 4 && ax1 > ax0 && ay1 > ay0 {
                    let lx0 = box_arr[0].as_f64().unwrap_or(0.0);
                    let ly0 = box_arr[1].as_f64().unwrap_or(0.0);
                    let lx1 = box_arr[2].as_f64().unwrap_or(0.0);
                    let ly1 = box_arr[3].as_f64().unwrap_or(0.0);
                    let area_live = (lx1 - lx0).max(1.0) * (ly1 - ly0).max(1.0);
                    if area_live < 1200.0 {
                        let (live_dr, _) = dark_density(&live_rgba, lw, lh, lx0 - 1.0, ly0 - 1.0, lx1 + 1.0, ly1 + 1.0);
                        let b_min_cx = (lx0 - (lw as f64) * 0.5) / scale_live;
                        let b_max_cx = (lx1 - (lw as f64) * 0.5) / scale_live;
                        let b_max_cy = ((lh as f64) * 0.5 - ly0) / scale_live;
                        let b_min_cy = ((lh as f64) * 0.5 - ly1) / scale_live;
                        let u_span_x = (ub[2] - ub[0]).max(1e-6);
                        let u_span_y = (ub[3] - ub[1]).max(1e-6);
                        let c_span_x = (ax1 - ax0) as f64;
                        let c_span_y = (ay1 - ay0) as f64;
                        let cx0 = (ax0 as f64) + ((b_min_cx - ub[0]) / u_span_x) * c_span_x;
                        let cx1 = (ax0 as f64) + ((b_max_cx - ub[0]) / u_span_x) * c_span_x;
                        let cy0 = (ay0 as f64) + ((ub[3] - b_max_cy) / u_span_y) * c_span_y;
                        let cy1 = (ay0 as f64) + ((ub[3] - b_min_cy) / u_span_y) * c_span_y;
                        let (cand_dr, _) = dark_density(crgba, *cw, *ch, cx0 - 1.0, cy0 - 1.0, cx1 + 1.0, cy1 + 1.0);
                        if cand_dr > 0.30 && live_dr < cand_dr * 0.72 {
                            reject_tiny = true;
                        }
                    }
                }
            }
            if !reject_tiny {
                verified.push(bid);
            }
        }

        if verified.is_empty() {
            Some(survivors)
        } else {
            Some(verified)
        }
    }

    #[allow(dead_code)]
    pub fn status_info(&mut self) -> Result<(CameraState, Option<String>, Option<String>), String> {
        self.status_frame_info().map(|(cam, _, fp, ac)| (cam, fp, ac))
    }

    /// If Plasticity currently has an unconfirmed interactive command open (e.g. `move-item`),
    /// notify the UI with a friendly live countdown and safely poll `status()` for up to 10 seconds
    /// until the user confirms (Enter / OK / Right-click) or cancels (Esc) in Plasticity.
    pub fn ensure_plasticity_ready(&mut self) -> Result<(), String> {
        let (_, _, _, mut active_cmd, _, _) = self.status_frame_info_full()?;
        let Some(first_cmd) = active_cmd.clone() else {
            return Ok(());
        };
        const MAX_WAIT_SECS: usize = 10;
        if let Some(ref notify) = self.wait_notifier {
            notify(&format!("{}|{}", first_cmd, MAX_WAIT_SECS));
        }
        let mut last_secs = MAX_WAIT_SECS;
        let mut last_cmd = first_cmd;
        // Poll every 250ms for up to 10 seconds (40 ticks) so UI never feels stuck
        for tick in 1..=(MAX_WAIT_SECS * 4) {
            std::thread::sleep(Duration::from_millis(250));
            match self.status_frame_info_full() {
                Ok((_, _, _, ac, _, _)) => {
                    active_cmd = ac;
                    match active_cmd {
                        None => return Ok(()),
                        Some(ref cur) => {
                            let rem = MAX_WAIT_SECS.saturating_sub(tick / 4).max(1);
                            if cur != &last_cmd || rem != last_secs {
                                last_cmd = cur.clone();
                                last_secs = rem;
                                if let Some(ref notify) = self.wait_notifier {
                                    notify(&format!("{}|{}", cur, rem));
                                }
                            }
                        }
                    }
                }
                Err(_) => break,
            }
        }
        if let Some(cmd) = active_cmd {
            return Err(format!(
                "Plasticity 里的操作（{}）尚未结束，请切回 Plasticity 点 OK / 按回车确认或按 Esc 取消后再点捕捉",
                cmd
            ));
        }
        Ok(())
    }

    pub fn ping_and_camera(&mut self) -> Result<CameraState, String> {
        self.status_frame_info().map(|(cam, _, _, _)| cam)
    }

    #[allow(dead_code)]
    fn capture_scene_meta(&mut self) -> Result<(usize, usize, String, [f64; 3]), String> {
        let code = r#"
function isEffectivelyHidden(ref) {
  let cur = ref;
  while (cur !== undefined && cur !== null) {
    if (scene.isHidden(cur)) return true;
    cur = scene.parent(cur);
  }
  return false;
}
function collectGroupBodies(groupKey, outSet) {
  const solidSheetSet = new Set([...scene.solids, ...scene.sheets]);
  const stack = [groupKey];
  while (stack.length > 0) {
    const gk = stack.pop();
    const kids = scene.children(gk) || [];
    for (const k of kids) {
      if (typeof k === "number") {
        if (solidSheetSet.has(k) && !isEffectivelyHidden(k)) outSet.add(k);
      } else if (typeof k === "string" && scene.groups.includes(k)) {
        if (!scene.isHidden(k)) stack.push(k);
      }
    }
  }
}
const selectedSet = new Set();
for (const id of [...selection.solids, ...selection.sheets]) selectedSet.add(id);
for (const gk of (selection.groups || [])) collectGroupBodies(gk, selectedSet);
const subSel = [...(selection.faces || []), ...(selection.edges || []), ...(selection.vertices || [])];
if (subSel.length > 0) {
  try {
    const owners = find.bodies(subSel).bodies || [];
    for (const b of owners) selectedSet.add(b);
  } catch (_) {}
}
let bodyIds = Array.from(selectedSet);
const selectionMode = bodyIds.length > 0 ? "selected" : "all";
if (bodyIds.length === 0) {
  bodyIds = [...scene.solids, ...scene.sheets].filter(id => !isEffectivelyHidden(id));
}
if (bodyIds.length === 0) {
  return { error: "NO_BODIES", message: "当前 Plasticity 场景中没有可见的实体或曲面。" };
}
const bb = ev.boxes(bodyIds).bboxes;
let minX=Infinity, minY=Infinity, minZ=Infinity, maxX=-Infinity, maxY=-Infinity, maxZ=-Infinity;
for (let i=0; i<bb.length; i+=6) {
  if (bb[i] < minX) minX = bb[i];
  if (bb[i+1] < minY) minY = bb[i+1];
  if (bb[i+2] < minZ) minZ = bb[i+2];
  if (bb[i+3] > maxX) maxX = bb[i+3];
  if (bb[i+4] > maxY) maxY = bb[i+4];
  if (bb[i+5] > maxZ) maxZ = bb[i+5];
}
return {
  bodyCount: bodyIds.length,
  edgeCount: 0,
  selectionMode,
  bboxMm: [+((maxX-minX)*1000).toFixed(2), +((maxY-minY)*1000).toFixed(2), +((maxZ-minZ)*1000).toFixed(2)]
};
"#;
        let reply = self.call_tool(
            "execute",
            json!({
                "code": code,
                "preview": true,
                "description": "Read scene bbox and selection metadata"
            }),
        )?;
        let val = reply.get("value").cloned().unwrap_or(Value::Null);
        if let Some(err) = val.get("error").and_then(|e| e.as_str()) {
            let msg = val.get("message").and_then(|m| m.as_str()).unwrap_or(err);
            return Err(msg.to_string());
        }
        let body_count = val.get("bodyCount").and_then(|v| v.as_u64()).unwrap_or(1) as usize;
        let edge_count = val.get("edgeCount").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let sel_mode = val
            .get("selectionMode")
            .and_then(|v| v.as_str())
            .unwrap_or("all")
            .to_string();
        let bbox_mm = val
            .get("bboxMm")
            .and_then(|a| a.as_array())
            .filter(|a| a.len() >= 3)
            .map(|a| [
                a[0].as_f64().unwrap_or(0.0),
                a[1].as_f64().unwrap_or(0.0),
                a[2].as_f64().unwrap_or(0.0),
            ])
            .unwrap_or([0.0, 0.0, 0.0]);
        Ok((body_count, edge_count, sel_mode, bbox_mm))
    }

    /// Capture line art using Plasticity 27.1's native `Export Hidden Line` SVG command
    /// (preserves exact Parasolid analytic arcs/Beziers and zero self-occlusion artifacts).
    #[allow(dead_code)]
    pub fn capture_lineart_native(
        &mut self,
        view_mode: &str,
        snapshot_index: usize,
    ) -> Result<LineArtSnapshot, String> {
        let (_, _, ac) = self.status_info()?;
        if let Some(cmd) = ac {
            return Err(format!(
                "Plasticity 当前正处于命令「{}」中，请先按 Esc 退出后再捕捉",
                cmd
            ));
        }

        let mut view_label = "当前视角";
        if view_mode != "current" {
            let (named, label, _) = resolve_named_view(view_mode, &CameraState::default());
            view_label = label;
            self.set_named_view(named, label)?;
            std::thread::sleep(Duration::from_millis(240));
        }

        let (live_cam, file_path, _) = self.status_info()?;
        let (body_count, edge_count, selection_mode, bbox_mm) = self.capture_scene_meta()?;

        let (raw_svg, layers) = crate::plasticity_native_svg::capture_via_native_export(
            file_path.as_deref(),
            || self.status_info().map(|(_, _, active)| active),
        )?;

        let dur = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let secs = dur.as_secs();
        let day_secs = (secs + 8 * 3600) % 86400;
        let hh = day_secs / 3600;
        let mm = (day_secs % 3600) / 60;
        let ss = day_secs % 60;

        Ok(LineArtSnapshot {
            id: format!("snap_{}_{}", dur.as_millis(), snapshot_index),
            name: format!("线稿 #{} · {}", snapshot_index, view_label),
            view_mode: view_mode.to_string(),
            created_at: format!("{:02}:{:02}:{:02}", hh, mm, ss),
            camera: live_cam,
            bbox_mm,
            body_count,
            edge_count: edge_count.max(layers.total_polylines()),
            selection_mode,
            raw_native_svg: Some(raw_svg),
            shaded_overlays: Vec::new(),
            sub_views: Vec::new(),
            color_style: None,
            px_per_mm: None,
            layers,
        })
    }

    fn set_named_view(&mut self, named: &str, label: &str) -> Result<(), String> {
        let code = format!(
            "viewport({{ view: {:?}, fit: \"all\" }}); return {:?};",
            named, named
        );
        let _ = self.call_tool(
            "execute",
            json!({
                "code": code,
                "preview": false,
                "description": format!("Sync 3D viewport camera to {} ({})", label, named)
            }),
        )?;
        Ok(())
    }

    pub fn sync_camera(&mut self, view_mode: &str, cam: &CameraState) -> Result<String, String> {
        self.ensure_plasticity_ready()?;
        // 1. Explicit named view button (front/back/left/right/top/bottom/iso/isoTL/isoBL/isoBR)
        if view_mode != "current" {
            let (named, label, _) = resolve_named_view(view_mode, cam);
            self.set_named_view(named, label)?;
            return Ok(format!("已精确同步 Plasticity 3D 视口 → {} ({})", label, named));
        }

        let target_dir = norm3(cam.direction);
        let target_up = norm3(cam.up);

        // 2. If saved camera already matches one of the 10 built-in views (both direction & up), snap directly once
        for &(key, label, ref_dir, ref_up) in NAMED_VIEWS {
            if angle_between_deg(target_dir, ref_dir) < 0.8 && angle_between_deg(target_up, ref_up) < 1.5 {
                self.set_named_view(key, label)?;
                return Ok(format!("已精确同步 Plasticity 3D 视口 → {} ({})", label, key));
            }
        }

        // 3. Direct closed-loop 3D orbit from Plasticity's CURRENT live camera (NO preset reset / zero-jump!):
        //    Reads current camera via MCP status(), computes shortest spherical delta (Δaz, Δel),
        //    and orbits directly to target via background Win32 MMB drag with adaptive gain calibration.
        let mut cur = self.ping_and_camera()?;
        if angle_between_deg(cur.direction, target_dir) < 0.7
            && angle_between_deg(cur.up, target_up) < 2.0
        {
            return Ok("Plasticity 3D 视口已处于当前线稿视角".to_string());
        }

        let Some((rwh, cw, ch)) = win_orbit::find_plasticity_canvas() else {
            let (named, label, angle_deg) = resolve_named_view(view_mode, cam);
            self.set_named_view(named, label)?;
            return Ok(format!(
                "已同步至最近视角「{}」(偏差 {:.0}° · 若需自由视角精确同步请取消最小化 Plasticity)",
                label, angle_deg
            ));
        };

        let (t_az, t_el) = cam_to_az_el(target_dir, target_up);

        // Three.js OrbitControls sensitivity ≈ 2π / viewport_height (adaptive secant refinement per drag)
        let init_gain = std::f64::consts::TAU / (ch as f64 - 38.0).max(200.0);
        let mut az_gain = -init_gain;
        let mut el_gain = init_gain;

        let margin_x = if cw > 420 { (cw as f64 * 0.10) as i32 } else { 24 };
        let margin_y = if ch > 320 { (ch as f64 * 0.10) as i32 } else { 24 };
        // Start drag at exact viewport center so Plasticity's orbit-around-cursor pivots near model center
        let cx = cw / 2;
        let cy = ch / 2;
        let max_dx = ((cw / 2 - margin_x) as f64 * 0.95).max(40.0);
        let max_dy = ((ch / 2 - margin_y) as f64 * 0.95).max(40.0);

        let mut prev_err = f64::INFINITY;
        for it in 0..5 {
            let d_err = angle_between_deg(cur.direction, target_dir);
            let u_err = angle_between_deg(cur.up, target_up);
            if d_err < 0.7 && u_err < 2.0 {
                break;
            }
            if it >= 2 && (prev_err - d_err) < 0.05 && d_err < 2.0 {
                break;
            }
            prev_err = d_err;

            let (c_az, c_el) = cam_to_az_el(cur.direction, cur.up);
            let err_az = wrap_pi(t_az - c_az);
            let err_el = t_el - c_el;
            let px_x = err_az / az_gain;
            let px_y = err_el / el_gain;
            if px_x.abs() < 1.2 && px_y.abs() < 1.2 {
                break;
            }

            let scale = 1.0_f64
                .min(max_dx / px_x.abs().max(1e-6))
                .min(max_dy / px_y.abs().max(1e-6));
            let dx = px_x * scale;
            let dy = px_y * scale;
            let x0 = cx;
            let y0 = cy;
            let x1 = (x0 as f64 + dx).round() as i32;
            let y1 = (y0 as f64 + dy).round() as i32;
            let steps = ((dx.hypot(dy) / 22.0).round() as i32).clamp(4, 16);

            win_orbit::post_mmb_drag(rwh, x0, y0, x1, y1, steps);

            let cur2 = self.ping_and_camera()?;
            let moved = angle_between_deg(cur.direction, cur2.direction)
                .max(angle_between_deg(cur.up, cur2.up));
            if it == 0 && moved < 0.05 {
                // MMB orbit did not move Plasticity (e.g. non-standard navigation preset); fall back safely
                let (named, label, angle_deg) = resolve_named_view(view_mode, cam);
                self.set_named_view(named, label)?;
                return Ok(format!(
                    "已同步至最近视角「{}」(偏差 {:.0}° · 未检测到中键轨道响应)",
                    label, angle_deg
                ));
            }

            let (c2_az, c2_el) = cam_to_az_el(cur2.direction, cur2.up);
            if dx.abs() >= 15.0 {
                let act_az = wrap_pi(c2_az - c_az);
                if act_az.abs() > 0.02 && (act_az * dx) < 0.0 {
                    az_gain = act_az / dx;
                }
            }
            if dy.abs() >= 15.0 {
                let act_el = c2_el - c_el;
                if act_el.abs() > 0.02 && (act_el * dy) > 0.0 {
                    el_gain = act_el / dy;
                }
            }
            cur = cur2;
        }

        // Frame model cleanly at the EXACT synced angle without altering direction/up (no view reset!)
        let _ = self.call_tool(
            "execute",
            json!({
                "code": "viewport({ fit: \"all\" }); return true;",
                "preview": false,
                "description": "Center model at synced 3D camera angle"
            }),
        );

        let final_dir_err = angle_between_deg(cur.direction, target_dir);
        let final_up_err = angle_between_deg(cur.up, target_up);
        if final_dir_err <= 2.0 {
            Ok(format!(
                "已直达同步 Plasticity 3D 视口（无归零 · 误差 {:.2}° / 滚转 {:.2}°）",
                final_dir_err, final_up_err
            ))
        } else {
            Ok(format!(
                "已同步 Plasticity 3D 视口（自由视角 · 误差 {:.1}°）",
                final_dir_err
            ))
        }
    }

    pub fn capture_lineart(
        &mut self,
        view_mode: &str,
        include_hidden: bool,
        include_smooth: bool,
        include_silhouette: bool,
        chord_tol_mm: f64,
        snapshot_index: usize,
    ) -> Result<LineArtSnapshot, String> {
        let (live_cam, aspect, _, active_cmd) = self.status_frame_info()?;
        if let Some(cmd) = active_cmd {
            return Err(format!(
                "Plasticity 当前正处于命令「{}」中，请先按 Esc 退出后再捕捉",
                cmd
            ));
        }

        // Compute effective camera stored with this snapshot
        let mut stored_cam = live_cam.clone();
        let mut view_label = "当前视角";
        for &(key, label, dir, up) in NAMED_VIEWS {
            if key == view_mode {
                stored_cam.direction = dir;
                stored_cam.up = up;
                view_label = label;
                break;
            }
        }

        let clip_enabled = view_mode == "current";
        let half_h = (live_cam.height * 0.5).max(1e-4);
        let half_w = half_h * aspect;
        let angle_deg = (2.5 + (chord_tol_mm - 0.01).max(0.0) * 14.0).clamp(2.5, 9.0);
        let cfg = json!({
            "views": [view_mode],
            "currentCamera": {
                "direction": stored_cam.direction,
                "up": stored_cam.up
            },
            "viewportClip": {
                "enabled": clip_enabled,
                "target": live_cam.target,
                "halfW": half_w,
                "halfH": half_h
            },
            "includeHidden": include_hidden,
            "includeSmooth": include_smooth,
            "includeSilhouette": include_silhouette,
            "chordTolerance": (chord_tol_mm / 1000.0).clamp(0.00001, 0.001),
            "chordAngle": angle_deg.to_radians(),
            "subdivStepRatio": 0.006
        });

        let code = format!(
            "const CONFIG = {};\n{}",
            cfg,
            EXTRACT_SCRIPT_BODY
        );

        let reply = self.call_tool(
            "execute",
            json!({
                "code": code,
                "preview": true,
                "description": format!("Extract 4-layer HLR line art ({})", view_mode)
            }),
        )?;

        let val = reply
            .get("value")
            .cloned()
            .ok_or_else(|| "Plasticity 未返回线稿数据".to_string())?;
        if let Some(err) = val.get("error").and_then(|e| e.as_str()) {
            let msg = val.get("message").and_then(|m| m.as_str()).unwrap_or(err);
            return Err(msg.to_string());
        }

        let raw: RawExtractionResult = serde_json::from_value(val)
            .map_err(|e| format!("解析线稿结构失败: {}", e))?;
        let first_view = raw
            .views
            .first()
            .ok_or_else(|| "未提取到任何视图线段".to_string())?;
        let layers = process_raw_view(first_view);

        let dur = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let secs = dur.as_secs();
        let day_secs = (secs + 8 * 3600) % 86400;
        let hh = day_secs / 3600;
        let mm = (day_secs % 3600) / 60;
        let ss = day_secs % 60;
        Ok(LineArtSnapshot {
            id: format!("snap_{}_{}", dur.as_millis(), snapshot_index),
            name: format!("线稿 #{} · {}", snapshot_index, view_label),
            view_mode: view_mode.to_string(),
            created_at: format!("{:02}:{:02}:{:02}", hh, mm, ss),
            camera: stored_cam,
            bbox_mm: raw.meta.bbox_mm,
            body_count: raw.meta.body_count,
            edge_count: raw.meta.edge_count,
            selection_mode: raw.meta.selection_mode,
            raw_native_svg: None,
            shaded_overlays: Vec::new(),
            sub_views: Vec::new(),
            color_style: None,
            px_per_mm: None,
            layers,
        })
    }

    /// 100% Silent Background Native Plasticity Parasolid HLR (`render.hiddenLines`)
    /// Produces lossless SVG (exact Lines, Elliptical Arcs, Cubic Béziers, Hatching)
    /// with ZERO Command Palette popup and ZERO focus steal.
    pub fn capture_native_hidden_lines(
        &mut self,
        opts: &HiddenLineOptions,
        snapshot_index: usize,
    ) -> Result<LineArtSnapshot, String> {
        self.ensure_plasticity_ready()?;
        let (live_cam, aspect, _, _, has_sel, vp_vis) = self.status_frame_info_full()?;
        let isolated_ids = self.detect_isolated_body_ids(&live_cam, has_sel, vp_vis);
        let frame_h = 1080.0_f64;
        let frame_w = (frame_h * aspect.clamp(0.5, 4.0)).round();
        let stored_cam = if opts.selected_views.is_empty() {
            live_cam.clone()
        } else if opts.selected_views.len() == 1 {
            standard_view_camera(&opts.selected_views[0], &live_cam)
        } else {
            live_cam.clone()
        };

        let view_label = if opts.selected_views.is_empty() {
            "当前视角".to_string()
        } else if opts.selected_views.len() == 1 {
            match opts.selected_views[0].as_str() {
                "top_left" => "左上等轴",
                "top" => "顶视",
                "top_right" => "右上等轴",
                "left" => "左视",
                "front" => "正视",
                "right" => "右视",
                "bottom_left" => "左下仰轴",
                "bottom" => "底视",
                "bottom_right" => "右下仰轴",
                _ => "多视图",
            }
            .to_string()
        } else {
            format!("{}视图组合", opts.selected_views.len())
        };

        let cfg = json!({
            "viewMode": if opts.selected_views.is_empty() { "current" } else { "multi" },
            "selectedViews": opts.selected_views,
            "forcedBodyIds": isolated_ids,
            "frameWidth": frame_w,
            "frameHeight": frame_h,
            "liveCamera": {
                "direction": live_cam.direction,
                "up": live_cam.up,
                "target": live_cam.target,
                "height": live_cam.height.max(1e-4)
            },
            "style": {
                "visibleStroke": opts.visible_stroke,
                "silhouetteStroke": opts.silhouette_stroke,
                "smoothStroke": opts.smooth_stroke,
                "useColors": opts.use_colors
            },
            "shaded": {
                "enabled": opts.shaded_enabled,
                "pixelScale": opts.pixel_scale.clamp(0.5, 4.0)
            },
            "hidden": {
                "enabled": opts.hidden_enabled,
                "strokeWidth": opts.hidden_stroke,
                "dashLength": opts.dash_length,
                "dashGap": opts.dash_gap
            },
            "planar": {
                "enabled": opts.planar_enabled,
                "spacing": opts.planar_spacing,
                "axis": opts.planar_axis
            },
            "radial": {
                "enabled": opts.radial_enabled,
                "aroundOn": opts.radial_around_on,
                "around": opts.radial_around,
                "alongOn": opts.radial_along_on,
                "along": opts.radial_along,
                "aboutOn": opts.radial_about_on,
                "about": opts.radial_about
            },
            "param": {
                "enabled": opts.param_enabled,
                "uOn": opts.param_u_on,
                "u": opts.param_u,
                "vOn": opts.param_v_on,
                "v": opts.param_v
            },
            "tolerance": {
                "chordTol": opts.curve_chord_tolerance.max(1e-6),
                "chordAngleDeg": opts.curve_chord_angle.clamp(0.5, 45.0)
            }
        });

        let code = format!("const CONFIG = {};\n{}", cfg, NATIVE_HLR_SCRIPT_BODY);

        let (reply, images) = self.call_tool_with_images(
            "execute",
            json!({
                "code": code,
                "preview": true,
                "description": format!("Native Parasolid render.hiddenLines ({})", opts.view_mode)
            }),
        )?;

        let val = reply
            .get("value")
            .cloned()
            .ok_or_else(|| "Plasticity 未返回原生消隐线稿数据".to_string())?;
        if let Some(err) = val.get("error").and_then(|e| e.as_str()) {
            let msg = val.get("message").and_then(|m| m.as_str()).unwrap_or(err);
            return Err(msg.to_string());
        }

        let mut svg = val
            .get("svg")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "原生消隐线稿未返回 SVG".to_string())?
            .to_string();

        let svg_h = val.pointer("/meta/svgH").and_then(|v| v.as_f64()).unwrap_or(1080.0);
        let mut shaded_overlays: Vec<ShadedOverlay> = Vec::new();
        if !images.is_empty() {
            if let Some(boxes) = val.get("shadedBoxes").and_then(|v| v.as_array()) {
                for (slot_idx, (b64, bval)) in images.iter().zip(boxes.iter()).enumerate() {
                    if let Some(arr) = bval.as_array() {
                        if arr.len() >= 4 {
                            let x0 = arr[0].as_f64().unwrap_or(0.0);
                            let x1 = arr[1].as_f64().unwrap_or(0.0);
                            let y0 = arr[2].as_f64().unwrap_or(0.0);
                            let y1 = arr[3].as_f64().unwrap_or(0.0);
                            if x1 > x0 && y1 > y0 {
                                let aligned_b64 = crop_transparent_png_b64(b64).unwrap_or_else(|| b64.clone());
                                shaded_overlays.push(ShadedOverlay {
                                    png_b64: aligned_b64.clone(),
                                    bounds: [x0, x1, y0, y1],
                                });
                                let svg_y = svg_h - y1;
                                let bg_group = format!(
                                    "<g id=\"00_Shaded_Background\">\n        <image href=\"data:image/png;base64,{}\" x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" preserveAspectRatio=\"none\"/>\n      </g>",
                                    aligned_b64, x0, svg_y, x1 - x0, y1 - y0
                                );
                                let slot_marker = format!("<!-- SHADED_SLOT_{} -->", slot_idx);
                                svg = svg.replacen(&slot_marker, &bg_group, 1);
                            }
                        }
                    }
                }
            }
        }

        let body_count = val.pointer("/meta/bodyCount").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let edge_count = val.pointer("/meta/edgeCount").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let selection_mode = val
            .pointer("/meta/selectionMode")
            .and_then(|v| v.as_str())
            .unwrap_or("all")
            .to_string();
        let bbox_mm = [
            val.pointer("/meta/bboxMm/0").and_then(|v| v.as_f64()).unwrap_or(0.0),
            val.pointer("/meta/bboxMm/1").and_then(|v| v.as_f64()).unwrap_or(0.0),
            val.pointer("/meta/bboxMm/2").and_then(|v| v.as_f64()).unwrap_or(0.0),
        ];

        let parse_pls_and_cols = |v_opt: Option<&Value>, c_opt: Option<&Value>| -> (Vec<Vec<Pt2>>, Vec<Option<[u8; 3]>>) {
            let mut pls = Vec::new();
            let mut cols = Vec::new();
            let col_arr = c_opt.and_then(|v| v.as_array());
            if let Some(arr) = v_opt.and_then(|v| v.as_array()) {
                for (i, pl) in arr.iter().enumerate() {
                    if let Some(pts_arr) = pl.as_array() {
                        let pts: Vec<Pt2> = pts_arr
                            .iter()
                            .filter_map(|p| {
                                let pa = p.as_array()?;
                                Some([pa.first()?.as_f64()?, pa.get(1)?.as_f64()?])
                            })
                            .collect();
                        if pts.len() >= 2 {
                            let rgb = col_arr
                                .and_then(|ca| ca.get(i))
                                .and_then(|cv| cv.as_str())
                                .and_then(crate::lineart::parse_hex_rgb);
                            pls.push(pts);
                            cols.push(rgb);
                        }
                    }
                }
            }
            (pls, cols)
        };

        let (sil_pls, sil_cols) = parse_pls_and_cols(val.pointer("/preview/silhouette"), val.pointer("/previewColors/silhouette"));
        let (sharp_pls, sharp_cols) = parse_pls_and_cols(val.pointer("/preview/sharp"), val.pointer("/previewColors/sharp"));
        let (smooth_pls, smooth_cols) = parse_pls_and_cols(val.pointer("/preview/smooth"), val.pointer("/previewColors/smooth"));
        let (hidden_pls, hidden_cols) = parse_pls_and_cols(val.pointer("/preview/hidden"), val.pointer("/previewColors/hidden"));

        let mut layers = LineLayers {
            silhouette: sil_pls,
            sharp: sharp_pls,
            smooth: smooth_pls,
            hidden: hidden_pls,
            silhouette_colors: sil_cols,
            sharp_colors: sharp_cols,
            smooth_colors: smooth_cols,
            hidden_colors: hidden_cols,
        };

        let mut sub_views: Vec<SubViewLayers> = val
            .get("subViews")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|sv| {
                        let name = sv.get("name")?.as_str()?.to_string();
                        let lyr = sv.get("layers")?;
                        let clyr = sv.get("colors");
                        let (s_p, s_c) = parse_pls_and_cols(lyr.get("silhouette"), clyr.and_then(|c| c.get("silhouette")));
                        let (sh_p, sh_c) = parse_pls_and_cols(lyr.get("sharp"), clyr.and_then(|c| c.get("sharp")));
                        let (sm_p, sm_c) = parse_pls_and_cols(lyr.get("smooth"), clyr.and_then(|c| c.get("smooth")));
                        let (h_p, h_c) = parse_pls_and_cols(lyr.get("hidden"), clyr.and_then(|c| c.get("hidden")));
                        Some(SubViewLayers {
                            name,
                            layers: LineLayers {
                                silhouette: s_p,
                                sharp: sh_p,
                                smooth: sm_p,
                                hidden: h_p,
                                silhouette_colors: s_c,
                                sharp_colors: sh_c,
                                smooth_colors: sm_c,
                                hidden_colors: h_c,
                            },
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        // Run V4 zero-break closed-loop whole-model outermost silhouette pass (per sub-view for multi-view)
        if !sub_views.is_empty() {
            let mut combined = LineLayers {
                silhouette: Vec::new(),
                sharp: Vec::new(),
                smooth: Vec::new(),
                hidden: layers.hidden.clone(),
                silhouette_colors: Vec::new(),
                sharp_colors: Vec::new(),
                smooth_colors: Vec::new(),
                hidden_colors: layers.hidden_colors.clone(),
            };
            for sv in &mut sub_views {
                crate::lineart::reclassify_whole_model_outer_silhouette(&mut sv.layers);
                combined.silhouette.extend(sv.layers.silhouette.iter().cloned());
                combined.sharp.extend(sv.layers.sharp.iter().cloned());
                combined.smooth.extend(sv.layers.smooth.iter().cloned());
                combined.silhouette_colors.extend(sv.layers.silhouette_colors.iter().copied());
                combined.sharp_colors.extend(sv.layers.sharp_colors.iter().copied());
                combined.smooth_colors.extend(sv.layers.smooth_colors.iter().copied());
            }
            layers = combined;
        } else {
            crate::lineart::reclassify_whole_model_outer_silhouette(&mut layers);
        }

        let has_hatching = opts.planar_enabled || opts.radial_enabled || opts.param_enabled;
        let raw_native_svg = if !shaded_overlays.is_empty() || has_hatching {
            Some(svg.replacen(
                "<!-- PLASTILINE_OUTER_V2 -->",
                "<!-- PLASTILINE_OUTER_V4 -->",
                1,
            ))
        } else {
            // Rebuild exact viewBox SVG directly from V4 single-closed-curve layers so SVG export
            // emits true closed `<path ... Z/>` loops matching viewport & Affinity export 100%
            let use_col = opts.use_colors;
            let col_sil = "#09090B";
            let col_inner = "#18181B";
            let col_hid = if use_col { "#9CA3AF" } else { "#888888" };
            let svg_w = if opts.selected_views.is_empty() { frame_w } else { 1920.0 };
            let mut out = String::with_capacity(svg.len());
            out.push_str("<!-- PLASTILINE_NATIVE_HLR --><!-- PLASTILINE_OUTER_V4 -->\n");
            out.push_str(&format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" width=\"{}\" height=\"{}\">\n",
                svg_w, svg_h, svg_w, svg_h
            ));
            out.push_str(&format!(
                "  <rect id=\"Canvas_Background\" x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"#FFFFFF\"/>\n",
                svg_w, svg_h
            ));
            let emit_view_svg = |out: &mut String, indent: &str, lyr: &LineLayers| {
                let dash_str = format!("{:.1} {:.1}", opts.dash_length, opts.dash_gap);
                let inner_w = opts.visible_stroke;
                // Bottom-to-top in SVG / Affinity: 01_Silhouette at the very bottom, then 04, 03, 02 on top
                let specs: [(&str, &Vec<Vec<Pt2>>, &[Option<[u8; 3]>], &str, f32, Option<&str>); 4] = [
                    ("01_Silhouette", &lyr.silhouette, &[], col_sil, opts.silhouette_stroke, None),
                    ("04_Hidden_Dashed", &lyr.hidden, &lyr.hidden_colors, col_hid, if opts.hidden_enabled { opts.hidden_stroke } else { 0.0 }, Some(dash_str.as_str())),
                    ("03_Smooth_Tangent", &lyr.smooth, &lyr.smooth_colors, col_inner, inner_w, None),
                    ("02_Sharp_Edges", &lyr.sharp, &lyr.sharp_colors, col_inner, inner_w, None),
                ];
                for (gid, pls, cols, stroke, w, dash) in specs {
                    if pls.is_empty() || w <= 0.0 {
                        continue;
                    }
                    let dash_attr = dash.map(|d| format!(" stroke-dasharray=\"{}\"", d)).unwrap_or_default();
                    out.push_str(&format!(
                        "{}<g id=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"{}>\n",
                        indent, gid, stroke, w, dash_attr
                    ));
                    for (idx, pl) in pls.iter().enumerate() {
                        if pl.len() < 2 {
                            continue;
                        }
                        let ydown: Vec<Pt2> = pl.iter().map(|p| [p[0], svg_h - p[1]]).collect();
                        let d = crate::lineart::polyline_to_smooth_svg_path(&ydown);
                        if !d.is_empty() {
                            let p_stroke = if use_col {
                                cols.get(idx).and_then(|c| *c).map(|[r, g, b]| {
                                    format!(" stroke=\"#{:02X}{:02X}{:02X}\"", r, g, b)
                                }).unwrap_or_default()
                            } else {
                                String::new()
                            };
                            out.push_str(&format!("{}  <path d=\"{}\"{}/>\n", indent, d, p_stroke));
                        }
                    }
                    out.push_str(&format!("{}</g>\n", indent));
                }
            };
            if sub_views.len() > 1 {
                out.push_str("  <g id=\"PLASTILINE_MultiView\">\n");
                for sv in &sub_views {
                    out.push_str(&format!("    <g id=\"{}\">\n", sv.name));
                    emit_view_svg(&mut out, "      ", &sv.layers);
                    out.push_str("    </g>\n");
                }
                out.push_str("  </g>\n");
            } else {
                out.push_str("  <g id=\"PLASTILINE_Drawing\">\n");
                emit_view_svg(&mut out, "    ", &layers);
                out.push_str("  </g>\n");
            }
            out.push_str("</svg>\n");
            Some(out)
        };

        let dur = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let secs = dur.as_secs();
        let day_secs = (secs + 8 * 3600) % 86400;
        let hh = day_secs / 3600;
        let mm = (day_secs % 3600) / 60;
        let ss = day_secs % 60;

        let px_per_mm = val.pointer("/meta/pxPerMm").and_then(|v| v.as_f64()).filter(|v| v.is_finite() && *v > 1e-9);

        Ok(LineArtSnapshot {
            id: format!("snap_{}_{}", dur.as_millis(), snapshot_index),
            name: format!("线稿 #{} · {}", snapshot_index, view_label),
            view_mode: opts.view_mode.clone(),
            created_at: format!("{:02}:{:02}:{:02}", hh, mm, ss),
            camera: stored_cam,
            bbox_mm,
            body_count,
            edge_count,
            selection_mode,
            raw_native_svg,
            shaded_overlays,
            sub_views,
            color_style: None,
            px_per_mm,
            layers,
        })
    }

    /// Generate a 4-view 2D Engineering Drawing on an ISO (First-Angle) or ANSI (Third-Angle)
    /// background sheet using native Parasolid `render.hiddenLines` silently in the background.
    pub fn capture_engineering_sheet(
        &mut self,
        opts: &HiddenLineOptions,
        sheet_standard: &str, // "ISO_A3", "ISO_A4", "ANSI_B", "ANSI_A"
        snapshot_index: usize,
    ) -> Result<LineArtSnapshot, String> {
        self.ensure_plasticity_ready()?;
        let (live_cam, _aspect, file_path, _active_cmd, has_sel, vp_vis) = self.status_frame_info_full()?;
        let isolated_ids = self.detect_isolated_body_ids(&live_cam, has_sel, vp_vis);
        let doc_title = file_path
            .as_deref()
            .and_then(|p| std::path::Path::new(p).file_stem())
            .and_then(|s| s.to_str())
            .unwrap_or("PLASTICITY MODEL")
            .to_string();

        let is_ansi = sheet_standard.starts_with("ANSI");
        let (sheet_w_mm, sheet_h_mm, sheet_label) = match sheet_standard {
            "ISO_A4" => (297.0_f64, 210.0_f64, "ISO A4"),
            "ANSI_A" => (279.4_f64, 215.9_f64, "ANSI A"),
            "ANSI_B" => (431.8_f64, 279.4_f64, "ANSI B"),
            _ => (420.0_f64, 297.0_f64, "ISO A3"),
        };

        let cfg = json!({
            "standard": sheet_standard,
            "sheetLabel": sheet_label,
            "isAnsi": is_ansi,
            "forcedBodyIds": isolated_ids,
            "sheetW": sheet_w_mm * 4.0, // 4 px/mm high-res SVG units
            "sheetH": sheet_h_mm * 4.0,
            "sheetWMm": sheet_w_mm,
            "sheetHMm": sheet_h_mm,
            "docTitle": doc_title,
            "style": {
                "visibleStroke": opts.visible_stroke.max(0.4),
                "silhouetteStroke": opts.silhouette_stroke.max(0.55),
                "smoothStroke": opts.smooth_stroke,
                "useColors": opts.use_colors
            },
            "hidden": {
                "enabled": opts.hidden_enabled,
                "strokeWidth": opts.hidden_stroke,
                "dashLength": opts.dash_length,
                "dashGap": opts.dash_gap
            },
            "tolerance": {
                "chordTol": opts.curve_chord_tolerance.max(1e-6),
                "chordAngleDeg": opts.curve_chord_angle.clamp(0.5, 45.0)
            }
        });

        let code = format!("const CONFIG = {};\n{}", cfg, ENGINEERING_SHEET_SCRIPT_BODY);

        let reply = self.call_tool(
            "execute",
            json!({
                "code": code,
                "preview": true,
                "description": format!("Generate 2D Engineering Drawing on {} sheet", sheet_label)
            }),
        )?;

        let val = reply
            .get("value")
            .cloned()
            .ok_or_else(|| "Plasticity 未返回 2D 工程图数据".to_string())?;
        if let Some(err) = val.get("error").and_then(|e| e.as_str()) {
            let msg = val.get("message").and_then(|m| m.as_str()).unwrap_or(err);
            return Err(msg.to_string());
        }

        let svg = val
            .get("svg")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "2D 工程图未返回 SVG".to_string())?
            .to_string();

        let body_count = val.pointer("/meta/bodyCount").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let edge_count = val.pointer("/meta/edgeCount").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let selection_mode = val
            .pointer("/meta/selectionMode")
            .and_then(|v| v.as_str())
            .unwrap_or("all")
            .to_string();
        let bbox_mm = [
            val.pointer("/meta/bboxMm/0").and_then(|v| v.as_f64()).unwrap_or(0.0),
            val.pointer("/meta/bboxMm/1").and_then(|v| v.as_f64()).unwrap_or(0.0),
            val.pointer("/meta/bboxMm/2").and_then(|v| v.as_f64()).unwrap_or(0.0),
        ];

        let parse_pls_and_cols = |v_opt: Option<&Value>, c_opt: Option<&Value>| -> (Vec<Vec<Pt2>>, Vec<Option<[u8; 3]>>) {
            let mut pls = Vec::new();
            let mut cols = Vec::new();
            let col_arr = c_opt.and_then(|v| v.as_array());
            if let Some(arr) = v_opt.and_then(|v| v.as_array()) {
                for (i, pl) in arr.iter().enumerate() {
                    if let Some(pts_arr) = pl.as_array() {
                        let pts: Vec<Pt2> = pts_arr
                            .iter()
                            .filter_map(|p| {
                                let pa = p.as_array()?;
                                Some([pa.first()?.as_f64()?, pa.get(1)?.as_f64()?])
                            })
                            .collect();
                        if pts.len() >= 2 {
                            let rgb = col_arr
                                .and_then(|ca| ca.get(i))
                                .and_then(|cv| cv.as_str())
                                .and_then(crate::lineart::parse_hex_rgb);
                            pls.push(pts);
                            cols.push(rgb);
                        }
                    }
                }
            }
            (pls, cols)
        };

        let mut sub_views: Vec<SubViewLayers> = val
            .get("subViews")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|sv| {
                        let name = sv.get("name")?.as_str()?.to_string();
                        let lyr = sv.get("layers")?;
                        let clyr = sv.get("colors");
                        let (s_p, s_c) = parse_pls_and_cols(lyr.get("silhouette"), clyr.and_then(|c| c.get("silhouette")));
                        let (sh_p, sh_c) = parse_pls_and_cols(lyr.get("sharp"), clyr.and_then(|c| c.get("sharp")));
                        let (sm_p, sm_c) = parse_pls_and_cols(lyr.get("smooth"), clyr.and_then(|c| c.get("smooth")));
                        let (h_p, h_c) = parse_pls_and_cols(lyr.get("hidden"), clyr.and_then(|c| c.get("hidden")));
                        Some(SubViewLayers {
                            name,
                            layers: LineLayers {
                                silhouette: s_p,
                                sharp: sh_p,
                                smooth: sm_p,
                                hidden: h_p,
                                silhouette_colors: s_c,
                                sharp_colors: sh_c,
                                smooth_colors: sm_c,
                                hidden_colors: h_c,
                            },
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        // Run V4 single-closed-curve whole-model outer silhouette extraction independently on EACH of the 4 sheet views!
        let sheet_w = sheet_w_mm * 4.0;
        let sheet_h = sheet_h_mm * 4.0;
        let mut layers = LineLayers::default();
        // Keep the simple sheet border polylines in `layers.smooth` for in-app preview canvas
        let (frame_pls, _) = parse_pls_and_cols(val.pointer("/preview/frame"), None);
        for fp in frame_pls {
            layers.smooth.push(fp);
            layers.smooth_colors.push(None);
        }
        for sv in &mut sub_views {
            crate::lineart::reclassify_whole_model_outer_silhouette(&mut sv.layers);
            layers.silhouette.extend(sv.layers.silhouette.iter().cloned());
            layers.silhouette_colors.extend(sv.layers.silhouette_colors.iter().copied());
            layers.sharp.extend(sv.layers.sharp.iter().cloned());
            layers.sharp_colors.extend(sv.layers.sharp_colors.iter().copied());
            layers.smooth.extend(sv.layers.smooth.iter().cloned());
            layers.smooth_colors.extend(sv.layers.smooth_colors.iter().copied());
            layers.hidden.extend(sv.layers.hidden.iter().cloned());
            layers.hidden_colors.extend(sv.layers.hidden_colors.iter().copied());
        }

        // Rebuild complete nested-group SVG:
        // 00_Sheet_Frame (borders, ticks, view labels, title block text)
        // + PLASTILINE_Sheet_Views -> View_Front / View_Left / View_Top / View_Isometric
        //   -> bottom-to-top: 01_Silhouette (1 single Z-closed curve!) -> 04_Hidden_Dashed -> 03_Smooth_Tangent -> 02_Sharp_Edges
        let rebuilt_svg = if let Some(frame_svg) = val.get("frameSvg").and_then(|v| v.as_str()) {
            let col_sil = "#09090B";
            let col_inner = "#18181B";
            let col_hid = "#9CA3AF";
            let inner_w = opts.visible_stroke.max(0.4);
            let sil_w = opts.silhouette_stroke.max(0.55);
            let dash_str = format!("{:.1} {:.1}", opts.dash_length, opts.dash_gap);

            let mut out = String::with_capacity(svg.len() + 2048);
            out.push_str("<!-- PLASTILINE_NATIVE_HLR --><!-- PLASTILINE_OUTER_V4 -->\n");
            out.push_str(&format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" width=\"{}\" height=\"{}\">\n",
                sheet_w, sheet_h, sheet_w, sheet_h
            ));
            out.push_str(&format!(
                "  <rect id=\"Canvas_Background\" x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"#FFFFFF\"/>\n",
                sheet_w, sheet_h
            ));
            out.push_str(frame_svg);
            if !frame_svg.ends_with('\n') {
                out.push('\n');
            }
            out.push_str("  <g id=\"PLASTILINE_Sheet_Views\">\n");
            for sv in &sub_views {
                out.push_str(&format!("    <g id=\"{}\">\n", sv.name));
                let specs: [(&str, &Vec<Vec<Pt2>>, &[Option<[u8; 3]>], &str, f32, Option<&str>, bool); 4] = [
                    ("01_Silhouette", &sv.layers.silhouette, &[], col_sil, sil_w, None, false),
                    ("04_Hidden_Dashed", &sv.layers.hidden, &sv.layers.hidden_colors, col_hid, if opts.hidden_enabled { opts.hidden_stroke } else { 0.0 }, Some(dash_str.as_str()), true),
                    ("03_Smooth_Tangent", &sv.layers.smooth, &sv.layers.smooth_colors, col_inner, inner_w, None, true),
                    ("02_Sharp_Edges", &sv.layers.sharp, &sv.layers.sharp_colors, col_inner, inner_w, None, true),
                ];
                for (gid, pls, cols, stroke, w, dash, allow_col) in specs {
                    if pls.is_empty() || w <= 0.0 {
                        continue;
                    }
                    let dash_attr = dash.map(|d| format!(" stroke-dasharray=\"{}\"", d)).unwrap_or_default();
                    out.push_str(&format!(
                        "      <g id=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"{}>\n",
                        gid, stroke, w, dash_attr
                    ));
                    for (idx, pl) in pls.iter().enumerate() {
                        if pl.len() < 2 {
                            continue;
                        }
                        let ydown: Vec<Pt2> = pl.iter().map(|p| [p[0], sheet_h - p[1]]).collect();
                        let d = crate::lineart::polyline_to_smooth_svg_path(&ydown);
                        if !d.is_empty() {
                            let pcol = if allow_col {
                                cols.get(idx)
                                    .copied()
                                    .flatten()
                                    .map(|[r, g, b]| format!(" data-pcol=\"#{:02X}{:02X}{:02X}\"", r, g, b))
                                    .unwrap_or_default()
                            } else {
                                String::new()
                            };
                            out.push_str(&format!("        <path d=\"{}\"{}/>\n", d, pcol));
                        }
                    }
                    out.push_str("      </g>\n");
                }
                out.push_str("    </g>\n");
            }
            out.push_str("  </g>\n");
            out.push_str("</svg>\n");
            out
        } else {
            svg
        };

        let dur = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let secs = dur.as_secs();
        let day_secs = (secs + 8 * 3600) % 86400;
        let hh = day_secs / 3600;
        let mm = (day_secs % 3600) / 60;
        let ss = day_secs % 60;

        Ok(LineArtSnapshot {
            id: format!("sheet_{}_{}", dur.as_millis(), snapshot_index),
            name: format!("工程图 #{} · {}", snapshot_index, sheet_label),
            view_mode: "iso".to_string(),
            created_at: format!("{:02}:{:02}:{:02}", hh, mm, ss),
            camera: live_cam,
            bbox_mm,
            body_count,
            edge_count,
            selection_mode,
            raw_native_svg: Some(rebuilt_svg),
            shaded_overlays: Vec::new(),
            sub_views,
            color_style: None,
            px_per_mm: None,
            layers,
        })
    }
}

fn decode_b64_bytes(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;
    for b in input.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\r' | b'\n' | b' ' | b'\t' => continue,
            _ => return None,
        };
        buf = (buf << 6) | (v as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Some(out)
}

fn encode_b64_bytes(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    let mut i = 0;
    while i < data.len() {
        let b0 = data[i] as u32;
        let b1 = if i + 1 < data.len() { data[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < data.len() { data[i + 2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if i + 1 < data.len() { TABLE[((triple >> 6) & 0x3F) as usize] as char } else { '=' });
        out.push(if i + 2 < data.len() { TABLE[(triple & 0x3F) as usize] as char } else { '=' });
        i += 3;
    }
    out
}

fn decode_png_rgba_b64(b64: &str) -> Option<(usize, usize, Vec<u8>)> {
    let bytes = decode_b64_bytes(b64)?;
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    if info.color_type != png::ColorType::Rgba {
        return None;
    }
    let w = info.width as usize;
    let h = info.height as usize;
    buf.truncate(info.buffer_size());
    Some((w, h, buf))
}

/// Crop a transparent shaded PNG to its exact non-transparent silhouette bounding box
/// so it aligns pixel-for-pixel with the tight vector line-art bounding box.
fn crop_transparent_png_b64(b64: &str) -> Option<String> {
    let bytes = decode_b64_bytes(b64)?;
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    if info.color_type != png::ColorType::Rgba {
        return None;
    }
    let raw = &buf[..info.buffer_size()];
    let w = info.width as usize;
    let h = info.height as usize;
    let mut min_x = w;
    let mut max_x = 0usize;
    let mut min_y = h;
    let mut max_y = 0usize;
    for y in 0..h {
        let row = y * w * 4;
        for x in 0..w {
            if raw[row + x * 4 + 3] > 8 {
                if x < min_x { min_x = x; }
                if x > max_x { max_x = x; }
                if y < min_y { min_y = y; }
                if y > max_y { max_y = y; }
            }
        }
    }
    if min_x > max_x || min_y > max_y {
        return None;
    }
    let cw = max_x - min_x + 1;
    let ch = max_y - min_y + 1;
    let mut cropped = Vec::with_capacity(cw * ch * 4);
    for y in min_y..=max_y {
        let start = (y * w + min_x) * 4;
        cropped.extend_from_slice(&raw[start..start + cw * 4]);
    }
    let mut out_png = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out_png, cw as u32, ch as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().ok()?;
        writer.write_image_data(&cropped).ok()?;
    }
    Some(encode_b64_bytes(&out_png))
}

fn standard_view_camera(mode: &str, live: &CameraState) -> CameraState {
    let d3 = 1.0_f64 / 3.0_f64.sqrt();
    let (dir, up) = match mode {
        "front" => ([0.0, -1.0, 0.0], [0.0, 0.0, 1.0]),
        "back" => ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
        "left" => ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        "right" => ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        "top" => ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        "bottom" => ([0.0, 0.0, -1.0], [0.0, -1.0, 0.0]),
        "top_left" => ([-d3, -d3, d3], [0.0, 0.0, 1.0]),
        "top_right" => ([d3, -d3, d3], [0.0, 0.0, 1.0]),
        "bottom_left" => ([-d3, -d3, -d3], [0.0, 0.0, 1.0]),
        "bottom_right" => ([d3, -d3, -d3], [0.0, 0.0, 1.0]),
        _ => (live.direction, live.up),
    };
    CameraState {
        direction: norm3(dir),
        up: norm3(up),
        target: live.target,
        height: live.height,
        projection: "orthographic".to_string(),
    }
}

const NATIVE_HLR_SCRIPT_BODY: &str = r##"
function isEffectivelyHidden(ref) {
  let cur = ref;
  while (cur !== undefined && cur !== null) {
    if (scene.isHidden(cur)) return true;
    if (typeof scene.isVisible === "function" && !scene.isVisible(cur)) return true;
    cur = scene.parent(cur);
  }
  return false;
}

function collectGroupBodies(groupKey, outSet) {
  const solidSheetSet = new Set([...scene.solids, ...scene.sheets]);
  const stack = [groupKey];
  while (stack.length > 0) {
    const gk = stack.pop();
    const kids = scene.children(gk) || [];
    for (const k of kids) {
      if (typeof k === "number") {
        if (solidSheetSet.has(k) && !isEffectivelyHidden(k)) outSet.add(k);
      } else if (typeof k === "string" && !isEffectivelyHidden(k)) {
        stack.push(k);
      }
    }
  }
}

const selectedSet = new Set();
for (const id of selection.solids) {
  if (!isEffectivelyHidden(id)) selectedSet.add(id);
}
for (const id of selection.sheets) {
  if (!isEffectivelyHidden(id)) selectedSet.add(id);
}
for (const gk of selection.groups) {
  if (!isEffectivelyHidden(gk)) collectGroupBodies(gk, selectedSet);
}
const subTopols = [...selection.faces, ...selection.edges, ...selection.vertices];
if (subTopols.length > 0) {
  const owners = find.bodies(subTopols);
  for (const b of (owners.bodies || [])) {
    if (!isEffectivelyHidden(b)) selectedSet.add(b);
  }
}

const hasForced = Array.isArray(CONFIG.forcedBodyIds) && CONFIG.forcedBodyIds.length > 0;
const selectionMode = selectedSet.size > 0 ? "selected" : (hasForced ? "isolated" : "all");
let candidateBodyIds = selectedSet.size > 0
  ? Array.from(selectedSet)
  : (hasForced
      ? CONFIG.forcedBodyIds.filter(id => !isEffectivelyHidden(id))
      : [...scene.solids, ...scene.sheets].filter(id => !isEffectivelyHidden(id)));

if (candidateBodyIds.length === 0) {
  return { error: "EMPTY_SCENE", message: "Plasticity 当前场景中没有可见实体。" };
}

function norm3(v) {
  const l = Math.hypot(v[0], v[1], v[2]) || 1;
  return [v[0] / l, v[1] / l, v[2] / l];
}
function cross3(a, b) {
  return [a[1]*b[2] - a[2]*b[1], a[2]*b[0] - a[0]*b[2], a[0]*b[1] - a[1]*b[0]];
}
function dot3(a, b) { return a[0]*b[0] + a[1]*b[1] + a[2]*b[2]; }

// Three.js camera.matrixWorld (column-major: columns are right, up, dir, eye)
function camWorldCol(eye, target, up) {
  const z = norm3([eye[0]-target[0], eye[1]-target[1], eye[2]-target[2]]);
  let x = cross3(up, z);
  if (Math.hypot(x[0], x[1], x[2]) < 1e-6) {
    x = cross3([0, 1, 0], z);
  }
  x = norm3(x);
  const y = cross3(z, x);
  return new Float64Array([
    x[0], x[1], x[2], 0,
    y[0], y[1], y[2], 0,
    z[0], z[1], z[2], 0,
    eye[0], eye[1], eye[2], 1
  ]);
}

// Three.js OrthographicCamera.projectionMatrix (column-major)
function orthoCol(l, r, t, b, n, f) {
  const w = 1 / (r - l), h = 1 / (t - b), p = 1 / (f - n);
  return new Float64Array([
    2*w, 0,   0,    0,
    0,   2*h, 0,    0,
    0,   0,  -2*p,  0,
    -(r+l)*w, -(t+b)*h, -(f+n)*p, 1
  ]);
}

// Fast per-body AABB via facetEdges (coarse tol) for off-screen culling & bbox_mm
const feBox = render.facetEdges(candidateBodyIds, { curveChordTolerance: 0.01 });
const totalBboxes = feBox.totalBboxes || [];
const bodyBboxes = [];
for (let i = 0; i < candidateBodyIds.length; i++) {
  const o = i * 6;
  if (o + 5 < totalBboxes.length && Number.isFinite(totalBboxes[o]) && Number.isFinite(totalBboxes[o+3]) && totalBboxes[o] <= totalBboxes[o+3]) {
    bodyBboxes.push([
      totalBboxes[o], totalBboxes[o+1], totalBboxes[o+2],
      totalBboxes[o+3], totalBboxes[o+4], totalBboxes[o+5]
    ]);
  } else {
    bodyBboxes.push(null);
  }
}

const selectedViews = Array.isArray(CONFIG.selectedViews) ? CONFIG.selectedViews : [];
const isCurrent = selectedViews.length === 0;
const W = isCurrent ? Math.round(CONFIG.frameWidth) : 1920;
const H = isCurrent ? Math.round(CONFIG.frameHeight) : 1080;

let bodyIds = candidateBodyIds;
let gMinX = Infinity, gMaxX = -Infinity, gMinY = Infinity, gMaxY = -Infinity, gMinZ = Infinity, gMaxZ = -Infinity;

if (isCurrent) {
  const dirC = norm3(CONFIG.liveCamera.direction);
  let rightC = cross3(CONFIG.liveCamera.up, dirC);
  if (Math.hypot(rightC[0], rightC[1], rightC[2]) < 1e-6) rightC = cross3([0, 1, 0], dirC);
  rightC = norm3(rightC);
  const upC = norm3(cross3(dirC, rightC));
  const tgtC = CONFIG.liveCamera.target;
  const halfHC = CONFIG.liveCamera.height * 0.5;
  const halfWC = halfHC * (W / H);

  const filtered = [];
  for (let i = 0; i < candidateBodyIds.length; i++) {
    const bb = bodyBboxes[i];
    if (!bb) { filtered.push(candidateBodyIds[i]); continue; }
    let uMin = Infinity, uMax = -Infinity, vMin = Infinity, vMax = -Infinity;
    for (const bx of [bb[0], bb[3]]) {
      for (const by of [bb[1], bb[4]]) {
        for (const bz of [bb[2], bb[5]]) {
          const rx = bx - tgtC[0], ry = by - tgtC[1], rz = bz - tgtC[2];
          const u = rx*rightC[0] + ry*rightC[1] + rz*rightC[2];
          const v = rx*upC[0] + ry*upC[1] + rz*upC[2];
          if (u < uMin) uMin = u; if (u > uMax) uMax = u;
          if (v < vMin) vMin = v; if (v > vMax) vMax = v;
        }
      }
    }
    const pad = Math.max(halfWC, halfHC) * 0.02;
    if (uMax >= -halfWC - pad && uMin <= halfWC + pad && vMax >= -halfHC - pad && vMin <= halfHC + pad) {
      filtered.push(candidateBodyIds[i]);
    }
  }
  if (filtered.length > 0) bodyIds = filtered;
}

const keptSet = new Set(bodyIds);
for (let i = 0; i < candidateBodyIds.length; i++) {
  if (!keptSet.has(candidateBodyIds[i])) continue;
  const bb = bodyBboxes[i];
  if (!bb) continue;
  if (bb[0] < gMinX) gMinX = bb[0]; if (bb[3] > gMaxX) gMaxX = bb[3];
  if (bb[1] < gMinY) gMinY = bb[1]; if (bb[4] > gMaxY) gMaxY = bb[4];
  if (bb[2] < gMinZ) gMinZ = bb[2]; if (bb[5] > gMaxZ) gMaxZ = bb[5];
}
if (!Number.isFinite(gMinX)) {
  const ffBox = render.facetFaces(bodyIds, { curveChordTolerance: 0.01 });
  const fp = ffBox.faces && ffBox.faces.positions ? ffBox.faces.positions : [];
  for (let i = 0; i < fp.length; i += 3) {
    const x = fp[i], y = fp[i+1], z = fp[i+2];
    if (x < gMinX) gMinX = x; if (x > gMaxX) gMaxX = x;
    if (y < gMinY) gMinY = y; if (y > gMaxY) gMaxY = y;
    if (z < gMinZ) gMinZ = z; if (z > gMaxZ) gMaxZ = z;
  }
}
if (!Number.isFinite(gMinX)) { gMinX = -0.05; gMaxX = 0.05; gMinY = -0.05; gMaxY = 0.05; gMinZ = -0.05; gMaxZ = 0.05; }

const diag = Math.hypot(gMaxX - gMinX, gMaxY - gMinY, gMaxZ - gMinZ) || 0.1;
const vpMat = new Float64Array([1,0,0,0, 0,1,0,0, 0,0,1,0, 0,0,0,1]);

// Build list of viewTasks (1 for Current View, or 1..9 for multi-select 3x3 Standard Views)
const viewTasks = [];
if (isCurrent) {
  const dir = norm3(CONFIG.liveCamera.direction);
  let right = cross3(CONFIG.liveCamera.up, dir);
  if (Math.hypot(right[0], right[1], right[2]) < 1e-6) right = cross3([0, 1, 0], dir);
  right = norm3(right);
  const up = norm3(cross3(dir, right));
  const target = CONFIG.liveCamera.target;
  const halfH = CONFIG.liveCamera.height * 0.5;
  const halfW = halfH * (W / H);
  const S = Math.max(halfW, halfH);
  const camDist = Math.max(diag * 6.0, halfH * 10.0, 2.0);
  viewTasks.push({
    groupId: "View_Current",
    dir, up, target, S, camDist,
    cx: W * 0.5, cy: H * 0.5,
    pxScale: (H * 0.5) * (S / halfH),
    clipToVp: true,
  });
} else {
  const d3 = 1 / Math.sqrt(3);
  const gridMeta = {
    top_left:     { id: "View_TopLeft",     r: 0, c: 0, dir: [-d3, -d3,  d3], up: [0, 0, 1] },
    top:          { id: "View_Top",         r: 0, c: 1, dir: [  0,   0,   1], up: [0, 1, 0] },
    top_right:    { id: "View_TopRight",    r: 0, c: 2, dir: [ d3, -d3,  d3], up: [0, 0, 1] },
    left:         { id: "View_Left",        r: 1, c: 0, dir: [ -1,   0,   0], up: [0, 0, 1] },
    front:        { id: "View_Front",       r: 1, c: 1, dir: [  0,  -1,   0], up: [0, 0, 1] },
    right:        { id: "View_Right",       r: 1, c: 2, dir: [  1,   0,   0], up: [0, 0, 1] },
    bottom_left:  { id: "View_BottomLeft",  r: 2, c: 0, dir: [-d3, -d3, -d3], up: [0, 0, 1] },
    bottom:       { id: "View_Bottom",      r: 2, c: 1, dir: [  0,   0,  -1], up: [0,-1, 0] },
    bottom_right: { id: "View_BottomRight", r: 2, c: 2, dir: [ d3, -d3, -d3], up: [0, 0, 1] },
  };
  const chosen = selectedViews.filter(k => gridMeta[k]);
  let minR = 2, maxR = 0, minC = 2, maxC = 0;
  for (const k of chosen) {
    const m = gridMeta[k];
    if (m.r < minR) minR = m.r; if (m.r > maxR) maxR = m.r;
    if (m.c < minC) minC = m.c; if (m.c > maxC) maxC = m.c;
  }
  const nRowsG = Math.max(1, maxR - minR + 1);
  const nColsG = Math.max(1, maxC - minC + 1);
  const padX = 72, padY = 64;
  const cellW = (W - padX * 2) / nColsG;
  const cellH = (H - padY * 2) / nRowsG;
  const target = [(gMinX + gMaxX) * 0.5, (gMinY + gMaxY) * 0.5, (gMinZ + gMaxZ) * 0.5];
  const S = diag * 0.65;
  const camDist = Math.max(diag * 6.0, 2.0);
  // Unified scale across all selected standard views
  const pxScale = Math.min(cellW, cellH) * 0.42;
  for (const k of chosen) {
    const m = gridMeta[k];
    const cx = padX + (m.c - minC + 0.5) * cellW;
    // In Y-up preview space, row 0 is at the TOP (large Y), row 2 is at the BOTTOM (small Y)
    const cy = H - (padY + (m.r - minR + 0.5) * cellH);
    viewTasks.push({
      groupId: m.id,
      dir: norm3(m.dir),
      up: m.up,
      target,
      S,
      camDist,
      cx,
      cy,
      pxScale,
      clipToVp: false,
    });
  }
}

const baseDrawOpts = {
  includeEdges: CONFIG.style.visibleStroke > 0,
  includeSilhouette: CONFIG.style.silhouetteStroke > 0,
  includeSmooth: CONFIG.style.smoothStroke > 0,
  includeInvisible: CONFIG.hidden.enabled && CONFIG.hidden.strokeWidth > 0,
  curveChordTolerance: CONFIG.tolerance.chordTol,
  curveChordAngle: CONFIG.tolerance.chordAngleDeg * Math.PI / 180,
};
if (!baseDrawOpts.includeEdges && !baseDrawOpts.includeSilhouette) {
  baseDrawOpts.includeEdges = true;
}
if (CONFIG.planar.enabled && CONFIG.planar.spacing > 0) {
  baseDrawOpts.planarSpacing = CONFIG.planar.spacing;
  baseDrawOpts.planarAxis = new Float64Array(CONFIG.planar.axis);
}
if (CONFIG.radial.enabled) {
  if (CONFIG.radial.aroundOn && CONFIG.radial.around > 0) baseDrawOpts.radialAround = CONFIG.radial.around;
  if (CONFIG.radial.alongOn && CONFIG.radial.along > 0) baseDrawOpts.radialAlong = CONFIG.radial.along;
  if (CONFIG.radial.aboutOn && CONFIG.radial.about > 0) baseDrawOpts.radialAbout = CONFIG.radial.about;
}
if (CONFIG.param.enabled) {
  if (CONFIG.param.uOn && CONFIG.param.u > 0) baseDrawOpts.paramU = CONFIG.param.u;
  if (CONFIG.param.vOn && CONFIG.param.v > 0) baseDrawOpts.paramV = CONFIG.param.v;
}

const svgPaths = { silhouette: [], sharp: [], smooth: [], hatching: [], hidden: [] };
const preview = { silhouette: [], sharp: [], smooth: [], hidden: [] };
const previewColors = { silhouette: [], sharp: [], smooth: [], hidden: [] };

// Extract Plasticity per-body (or ancestor group) material color once for all target bodies
const bodyColorMap = new Map();
for (const bid of bodyIds) {
  let col = null;
  try {
    let cur = bid;
    while (cur !== undefined && cur !== null) {
      let m = null;
      try { m = scene.material(cur); } catch (_e) {}
      if (m && typeof m.color === "string" && /^#[0-9a-fA-F]{6}$/.test(m.color)) {
        col = m.color;
        break;
      }
      try { cur = scene.parent(cur); } catch (_e) { break; }
    }
  } catch (_e) {}
  if (col) bodyColorMap.set(bid, col);
}

const f2 = (v) => (Math.round(v * 100) / 100);
const inViewport = (x0, y0, x1, y1) => {
  const pad = 2.0;
  return !(Math.max(x0, x1) < -pad || Math.min(x0, x1) > W + pad || Math.max(y0, y1) < -pad || Math.min(y0, y1) > H + pad);
};

function sampleEllipseArc(cx, cy, rx, ry, rot, sx, sy, ex, ey, largeArc, sweep) {
  if (rx < 1e-4 || ry < 1e-4) return [[f2(sx), f2(sy)], [f2(ex), f2(ey)]];
  const cosR = Math.cos(rot), sinR = Math.sin(rot);
  const toAngle = (px, py) => {
    const dx = px - cx, dy = py - cy;
    const lx = (dx * cosR + dy * sinR) / rx;
    const ly = (-dx * sinR + dy * cosR) / ry;
    return Math.atan2(ly, lx);
  };
  const a0 = toAngle(sx, sy);
  const a1 = toAngle(ex, ey);
  let da = a1 - a0;
  if (sweep) {
    while (da < 0) da += Math.PI * 2;
    if (!largeArc && da > Math.PI) da -= Math.PI * 2;
    if (largeArc && da < Math.PI) da = -(Math.PI * 2 - da);
  } else {
    while (da > 0) da -= Math.PI * 2;
    if (!largeArc && da < -Math.PI) da += Math.PI * 2;
    if (largeArc && da > -Math.PI) da = (Math.PI * 2 + da);
  }
  const arcPx = Math.abs(da) * Math.max(rx, ry);
  const steps = Math.max(6, Math.min(128, Math.ceil(Math.max(Math.abs(da) / (Math.PI / 20), arcPx / 5.0))));
  const pts = [];
  for (let s = 0; s <= steps; s++) {
    const a = a0 + da * (s / steps);
    const ca = Math.cos(a) * rx, sa = Math.sin(a) * ry;
    const px = cx + ca * cosR - sa * sinR;
    const py = cy + ca * sinR + sa * cosR;
    pts.push([f2(px), f2(py)]);
  }
  return pts;
}

function sampleCubic(p0x, p0y, c1x, c1y, c2x, c2y, p3x, p3y, out) {
  const chord = Math.hypot(p3x - p0x, p3y - p0y);
  const steps = Math.max(6, Math.min(28, Math.ceil(chord / 6.0)));
  for (let s = 1; s <= steps; s++) {
    const t = s / steps, mt = 1 - t;
    const x = mt*mt*mt*p0x + 3*mt*mt*t*c1x + 3*mt*t*t*c2x + t*t*t*p3x;
    const y = mt*mt*mt*p0y + 3*mt*mt*t*c1y + 3*mt*t*t*c2y + t*t*t*p3y;
    out.push([f2(x), f2(y)]);
  }
}

let edgeCount = 0;
const maxPreviewHidden = 12000;
const shadedBoxes = [];

// Precompute per-face average normals, EXACT local edge dihedral angles (via co-located
// vertices on shared edges), Parasolid blend/fillet faces, and properly rebased global mesh
// triangles across ALL bodies for the whole-model 2D outermost silhouette mask.
const faceNorm = new Map();
const pairLocalDeg = new Map();
const blendFaces = new Set();
let meshPos = null;
let meshIdx = null;
try {
  const facetTol = Math.max(0.00003, Math.min(0.004, diag * 0.00045));
  const ff = render.facetFaces(bodyIds, {
    curveChordTolerance: facetTol,
    curveChordAngle: 5.0 * Math.PI / 180,
  });
  const fIds = (ff && ff.faces && ff.faces.ids) || [];
  const fNorms = (ff && ff.faces && ff.faces.normals) || [];
  const rawIdx = (ff && ff.faces && ff.faces.indices) || [];
  const fGroups = (ff && ff.faces && ff.faces.groups) || [];
  meshPos = (ff && ff.faces && ff.faces.positions) || null;

  // Rebase per-body 0-based vertex & face-group indices into global indices across all bodies!
  const idxOffsets = (ff && ff.faces && ff.faces.indexOffsets) || [0, rawIdx.length];
  const posOffsets = (ff && ff.faces && ff.faces.positionOffsets) || [0, meshPos ? meshPos.length : 0];
  const faceOffsets = (ff && ff.faces && ff.faces.offsets) || [0, fIds.length];
  const numBodiesF = Math.max(1, idxOffsets.length - 1);
  const globalIdx = new Uint32Array(rawIdx.length);
  for (let b = 0; b < numBodiesF; b++) {
    const iStart = idxOffsets[b] || 0;
    const iEnd = idxOffsets[b + 1] !== undefined ? idxOffsets[b + 1] : rawIdx.length;
    const vBase = Math.floor((posOffsets[b] || 0) / 3);
    for (let k = iStart; k < iEnd; k++) {
      globalIdx[k] = rawIdx[k] + vBase;
    }
  }
  meshIdx = globalIdx.length ? globalIdx : null;

  // 1) Detect true CAD fillet/blend faces via Parasolid ev.facesBlends & ev.geometryClasses
  if (fIds.length > 0) {
    try {
      const fb = ev.facesBlends(fIds);
      const pst = (fb && fb.primarySizeTypes) || [];
      for (let i = 0; i < fIds.length && i < pst.length; i++) {
        if (pst[i] !== 0) blendFaces.add(fIds[i]);
      }
    } catch (_e) {}
    try {
      const gc = ev.geometryClasses(fIds);
      const cls = (gc && gc.classes) || [];
      for (let i = 0; i < fIds.length && i < cls.length; i++) {
        if (cls[i] === 4008) blendFaces.add(fIds[i]);
      }
    } catch (_e) {}
  }

  // 2) Build per-face average normals AND spatial vertex map for exact local dihedral angles
  const vMap = new Map();
  const Q = Math.max(200, Math.min(200000, Math.round(80000 / Math.max(diag, 0.01))));
  const doVertexHash = meshPos && (meshPos.length / 3 <= 350000);
  for (let b = 0; b < numBodiesF; b++) {
    const iStart = idxOffsets[b] || 0;
    const fStart = faceOffsets[b] || 0;
    const fEnd = faceOffsets[b + 1] !== undefined ? faceOffsets[b + 1] : fIds.length;
    for (let fi = fStart; fi < fEnd; fi++) {
      const fid = fIds[fi];
      const start = iStart + (fGroups[fi * 2] || 0);
      const count = fGroups[fi * 2 + 1] || 0;
      if (!count) continue;
      let nx = 0, ny = 0, nz = 0;
      const visitedV = new Set();
      const end = Math.min(globalIdx.length, start + count);
      for (let k = start; k < end; k++) {
        const vi = globalIdx[k];
        if (visitedV.has(vi)) continue;
        visitedV.add(vi);
        const o = vi * 3;
        const vnx = fNorms[o], vny = fNorms[o + 1], vnz = fNorms[o + 2];
        nx += vnx; ny += vny; nz += vnz;
        if (doVertexHash) {
          const key = `${Math.round(meshPos[o] * Q)},${Math.round(meshPos[o + 1] * Q)},${Math.round(meshPos[o + 2] * Q)}`;
          let list = vMap.get(key);
          if (!list) { list = []; vMap.set(key, list); }
          list.push(fid, vnx, vny, vnz);
        }
      }
      const len = Math.hypot(nx, ny, nz);
      if (len > 1e-6) faceNorm.set(fid, [nx / len, ny / len, nz / len]);
    }
  }

  // 3) Accumulate exact local surface-normal dihedral angle at shared vertices of every adjacent face pair
  const pairSum = new Map();
  const pairCnt = new Map();
  for (const list of vMap.values()) {
    const n = list.length;
    if (n < 8) continue;
    for (let i = 0; i < n; i += 4) {
      const f1 = list[i], n1x = list[i + 1], n1y = list[i + 2], n1z = list[i + 3];
      for (let j = i + 4; j < n; j += 4) {
        const f2 = list[j];
        if (f1 === f2) continue;
        const dot = Math.max(-1, Math.min(1, n1x * list[j + 1] + n1y * list[j + 2] + n1z * list[j + 3]));
        const deg = Math.acos(dot) * 180.0 / Math.PI;
        const pk = f1 < f2 ? (f1 * 4294967296 + f2) : (f2 * 4294967296 + f1);
        pairSum.set(pk, (pairSum.get(pk) || 0) + deg);
        pairCnt.set(pk, (pairCnt.get(pk) || 0) + 1);
      }
    }
  }
  for (const [pk, sum] of pairSum.entries()) {
    pairLocalDeg.set(pk, sum / pairCnt.get(pk));
  }
} catch (_e) {}

function getLocalDihedralDeg(fA, fB) {
  if (fA > 0 && fB > 0 && fA !== fB) {
    const pk = fA < fB ? (fA * 4294967296 + fB) : (fB * 4294967296 + fA);
    const local = pairLocalDeg.get(pk);
    if (local !== undefined) return local;
  }
  const nA = faceNorm.get(fA);
  const nB = faceNorm.get(fB);
  if (nA && nB) {
    const cosD = Math.max(-1, Math.min(1, nA[0] * nB[0] + nA[1] * nB[1] + nA[2] * nB[2]));
    return Math.acos(cosD) * 180.0 / Math.PI;
  }
  return 90.0;
}

// 2-pass bounded integer Chamfer (3,4) distance transform (`3 == 1.0` grid cell).
function chamferDist34(mask, gw, gh) {
  const INF = 1000000;
  const dist = new Int32Array(gw * gh);
  for (let y = 0; y < gh; y++) {
    const row = y * gw;
    for (let x = 0; x < gw; x++) {
      const idx = row + x;
      if (mask[idx]) { dist[idx] = 0; continue; }
      let d = INF;
      if (y > 0) {
        const prow = idx - gw;
        if (dist[prow] + 3 < d) d = dist[prow] + 3;
        if (x > 0 && dist[prow - 1] + 4 < d) d = dist[prow - 1] + 4;
        if (x + 1 < gw && dist[prow + 1] + 4 < d) d = dist[prow + 1] + 4;
      }
      if (x > 0 && dist[idx - 1] + 3 < d) d = dist[idx - 1] + 3;
      dist[idx] = d;
    }
  }
  for (let y = gh - 1; y >= 0; y--) {
    const row = y * gw;
    for (let x = gw - 1; x >= 0; x--) {
      const idx = row + x;
      let d = dist[idx];
      if (d === 0) continue;
      if (y + 1 < gh) {
        const nrow = idx + gw;
        if (dist[nrow] + 3 < d) d = dist[nrow] + 3;
        if (x + 1 < gw && dist[nrow + 1] + 4 < d) d = dist[nrow + 1] + 4;
        if (x > 0 && dist[nrow - 1] + 4 < d) d = dist[nrow - 1] + 4;
      }
      if (x + 1 < gw && dist[idx + 1] + 3 < d) d = dist[idx + 1] + 3;
      dist[idx] = d;
    }
  }
  return dist;
}

function collapseCollinearPts(pts) {
  if (!pts || pts.length <= 2) return pts;
  const out = [pts[0]];
  for (let i = 1; i < pts.length - 1; i++) {
    const a = out[out.length - 1], b = pts[i], c = pts[i + 1];
    const dx = c[0] - a[0], dy = c[1] - a[1];
    const len = Math.hypot(dx, dy);
    if (len > 1e-5) {
      const cross = Math.abs((b[0] - a[0]) * dy - (b[1] - a[1]) * dx) / len;
      const dot = (b[0] - a[0]) * dx + (b[1] - a[1]) * dy;
      if (cross < 1e-3 && dot >= 0 && dot <= len * len) continue;
    }
    out.push(b);
  }
  out.push(pts[pts.length - 1]);
  return out;
}

// Build a high-res 2D whole-model exterior mask combining rebased 3D triangles + visible 2D curve walls,
// morphological narrow-slit closing, 4-border global exterior flood-fill, and geodesic outer-wall recovery.
function buildExteriorMask(viewMat, invS, cx, cy, pxScale, visPolylines, clipW, clipH) {
  let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity;
  for (const pl of visPolylines) {
    for (const p of pl) {
      if (p[0] < minX) minX = p[0]; if (p[0] > maxX) maxX = p[0];
      if (p[1] < minY) minY = p[1]; if (p[1] > maxY) maxY = p[1];
    }
  }
  if (clipW > 0 && clipH > 0) {
    const mPad = Math.max(clipW, clipH) * 0.08;
    minX = Math.max(minX, -mPad);
    maxX = Math.min(maxX, clipW + mPad);
    minY = Math.max(minY, -mPad);
    maxY = Math.min(maxY, clipH + mPad);
  }
  const spanX = maxX - minX, spanY = maxY - minY;
  if (!Number.isFinite(spanX) || !Number.isFinite(spanY) || spanX < 1e-4 || spanY < 1e-4) return null;

  const PAD = 36;
  const MAX_G = 1440;
  const scale = (MAX_G - PAD * 2) / Math.max(spanX, spanY);
  const gw = Math.max(72, Math.min(MAX_G, Math.ceil(spanX * scale) + PAD * 2 + 1));
  const gh = Math.max(72, Math.min(MAX_G, Math.ceil(spanY * scale) + PAD * 2 + 1));
  const totalCells = gw * gh;
  const occ = new Uint8Array(totalCells);
  const wall = new Uint8Array(totalCells);

  // 1) Rasterize all rebased 3D triangles with size-independent Euclidean edge tolerance (-0.35 px)
  if (meshPos && meshIdx && meshPos.length >= 9 && meshIdx.length >= 3) {
    const rx = viewMat[0], ry = viewMat[1], rz = viewMat[2];
    const ux = viewMat[4], uy = viewMat[5], uz = viewMat[6];
    const ex = viewMat[12], ey = viewMat[13], ez = viewMat[14];
    const nVerts = Math.floor(meshPos.length / 3);
    const px = new Float32Array(nVerts);
    const py = new Float32Array(nVerts);
    const kScale = invS * pxScale;
    for (let i = 0; i < nVerts; i++) {
      const o = i * 3;
      const dx = meshPos[o] - ex, dy = meshPos[o + 1] - ey, dz = meshPos[o + 2] - ez;
      px[i] = (cx + (dx * rx + dy * ry + dz * rz) * kScale - minX) * scale + PAD;
      py[i] = (cy + (dx * ux + dy * uy + dz * uz) * kScale - minY) * scale + PAD;
    }
    for (let t = 0; t + 2 < meshIdx.length; t += 3) {
      const i0 = meshIdx[t], i1 = meshIdx[t + 1], i2 = meshIdx[t + 2];
      const x0 = px[i0], y0 = py[i0];
      const x1 = px[i1], y1 = py[i1];
      const x2 = px[i2], y2 = py[i2];
      if (Math.max(x0, x1, x2) < 1 || Math.min(x0, x1, x2) >= gw - 1 ||
          Math.max(y0, y1, y2) < 1 || Math.min(y0, y1, y2) >= gh - 1) continue;
      const bx0 = Math.max(1, Math.floor(Math.min(x0, x1, x2)));
      const bx1 = Math.min(gw - 2, Math.ceil(Math.max(x0, x1, x2)));
      const by0 = Math.max(1, Math.floor(Math.min(y0, y1, y2)));
      const by1 = Math.min(gh - 2, Math.ceil(Math.max(y0, y1, y2)));
      const area = (x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0);
      if (Math.abs(area) < 1e-4) continue;
      const sgn = area > 0 ? 1.0 : -1.0;
      const e0x = (y1 - y0) * sgn, e0y = -(x1 - x0) * sgn, tol0 = -0.35 * Math.hypot(e0x, e0y);
      const e1x = (y2 - y1) * sgn, e1y = -(x2 - x1) * sgn, tol1 = -0.35 * Math.hypot(e1x, e1y);
      const e2x = (y0 - y2) * sgn, e2y = -(x0 - x2) * sgn, tol2 = -0.35 * Math.hypot(e2x, e2y);
      for (let gy = by0; gy <= by1; gy++) {
        const pyc = gy + 0.5;
        const row = gy * gw;
        for (let gx = bx0; gx <= bx1; gx++) {
          if (occ[row + gx]) continue;
          const pxc = gx + 0.5;
          if ((pxc - x0) * e0x + (pyc - y0) * e0y >= tol0 &&
              (pxc - x1) * e1x + (pyc - y1) * e1y >= tol1 &&
              (pxc - x2) * e2x + (pyc - y2) * e2y >= tol2) {
            occ[row + gx] = 1;
          }
        }
      }
    }
  }

  // 2) Paint all visible HLR curves onto watertight 3x3 wall grid
  for (const pl of visPolylines) {
    for (let k = 0; k + 1 < pl.length; k++) {
      const x0 = (pl[k][0] - minX) * scale + PAD, y0 = (pl[k][1] - minY) * scale + PAD;
      const x1 = (pl[k + 1][0] - minX) * scale + PAD, y1 = (pl[k + 1][1] - minY) * scale + PAD;
      const dx = x1 - x0, dy = y1 - y0;
      const steps = Math.max(1, Math.ceil(Math.hypot(dx, dy) * 2.2));
      for (let s = 0; s <= steps; s++) {
        const t = s / steps;
        const gx0 = Math.round(x0 + dx * t), gy0 = Math.round(y0 + dy * t);
        for (let oy = -1; oy <= 1; oy++) {
          const yy = gy0 + oy;
          if (yy < 1 || yy >= gh - 1) continue;
          const row = yy * gw;
          for (let ox = -1; ox <= 1; ox++) {
            const xx = gx0 + ox;
            if (xx >= 1 && xx < gw - 1) wall[row + xx] = 1;
          }
        }
      }
    }
  }

  // 3) Combine 3D solid interior + 2D curve walls & seal narrow inter-part open slits (< ~0.9% of model span)
  const solid = new Uint8Array(totalCells);
  for (let i = 0; i < totalCells; i++) solid[i] = (occ[i] | wall[i]);
  const modelSpanCells = Math.max(spanX, spanY) * scale;
  const rClose = Math.max(5, Math.round(modelSpanCells * 0.0045));
  const distSolid = chamferDist34(solid, gw, gh);
  const rCloseC34 = rClose * 3;
  const solidDil = new Uint8Array(totalCells);
  for (let i = 0; i < totalCells; i++) if (distSolid[i] <= rCloseC34) solidDil[i] = 1;

  // 4) Multi-border 4-connected BFS flood-fill of true global exterior (`extDil`)
  const ext = new Uint8Array(totalCells);
  const queue = new Int32Array(totalCells);
  let qh = 0, qt = 0;
  for (let x = 0; x < gw; x++) {
    const top = x, bot = (gh - 1) * gw + x;
    if (!solidDil[top] && !ext[top]) { ext[top] = 1; queue[qt++] = top; }
    if (!solidDil[bot] && !ext[bot]) { ext[bot] = 1; queue[qt++] = bot; }
  }
  for (let y = 1; y < gh - 1; y++) {
    const left = y * gw, right = y * gw + (gw - 1);
    if (!solidDil[left] && !ext[left]) { ext[left] = 1; queue[qt++] = left; }
    if (!solidDil[right] && !ext[right]) { ext[right] = 1; queue[qt++] = right; }
  }
  while (qh < qt) {
    const idx = queue[qh++];
    const gx = idx % gw, gy = (idx - gx) / gw;
    if (gx > 0 && !solidDil[idx - 1] && !ext[idx - 1]) { ext[idx - 1] = 1; queue[qt++] = idx - 1; }
    if (gx + 1 < gw && !solidDil[idx + 1] && !ext[idx + 1]) { ext[idx + 1] = 1; queue[qt++] = idx + 1; }
    if (gy > 0 && !solidDil[idx - gw] && !ext[idx - gw]) { ext[idx - gw] = 1; queue[qt++] = idx - gw; }
    if (gy + 1 < gh && !solidDil[idx + gw] && !ext[idx + gw]) { ext[idx + gw] = 1; queue[qt++] = idx + gw; }
  }

  // 5) Geodesic 4-connected BFS recovery from `extDil` right up against `wall` / interior `occ`
  const maxSteps = Math.ceil(rClose * 2.8);
  const stepBuf = new Uint16Array(totalCells);
  qh = 0; qt = 0;
  for (let i = 0; i < totalCells; i++) if (ext[i]) queue[qt++] = i;
  while (qh < qt) {
    const idx = queue[qh++];
    const ns = stepBuf[idx] + 1;
    if (ns > maxSteps) continue;
    const gx = idx % gw, gy = (idx - gx) / gw;
    if (gx > 0 && !wall[idx - 1] && !occ[idx - 1] && !ext[idx - 1]) { ext[idx - 1] = 1; stepBuf[idx - 1] = ns; queue[qt++] = idx - 1; }
    if (gx + 1 < gw && !wall[idx + 1] && !occ[idx + 1] && !ext[idx + 1]) { ext[idx + 1] = 1; stepBuf[idx + 1] = ns; queue[qt++] = idx + 1; }
    if (gy > 0 && !wall[idx - gw] && !occ[idx - gw] && !ext[idx - gw]) { ext[idx - gw] = 1; stepBuf[idx - gw] = ns; queue[qt++] = idx - gw; }
    if (gy + 1 < gh && !wall[idx + gw] && !occ[idx + gw] && !ext[idx + gw]) { ext[idx + gw] = 1; stepBuf[idx + gw] = ns; queue[qt++] = idx + gw; }
  }

  const distExt = chamferDist34(ext, gw, gh);
  const isExtAt = (gx, gy) => {
    const ix = Math.round(gx), iy = Math.round(gy);
    if (ix < 0 || ix >= gw || iy < 0 || iy >= gh) return 1;
    return ext[iy * gw + ix];
  };
  const distExtAt = (gx, gy) => {
    const ix = Math.round(gx), iy = Math.round(gy);
    if (ix < 0 || ix >= gw || iy < 0 || iy >= gh) return 0;
    return distExt[iy * gw + ix];
  };

  return {
    gw, gh, minX, minY, scale, PAD, ext,
    isSegExterior(ax, ay, bx, by) {
      const tx = bx - ax, ty = by - ay;
      const tl = Math.hypot(tx, ty);
      if (tl < 1e-5) return false;
      const nx = -ty / tl, ny = tx / tl;
      const d1 = 2.6, d2 = 4.6;
      const fracs = (tl * scale > 4.0) ? [0.25, 0.5, 0.75] : [0.5];
      let hits = 0;
      for (const f of fracs) {
        const mx = (ax + tx * f - minX) * scale + PAD;
        const my = (ay + ty * f - minY) * scale + PAD;
        if (distExtAt(mx, my) > 9) continue;
        const pAir = isExtAt(mx + nx * d1, my + ny * d1) && isExtAt(mx + nx * d2, my + ny * d2);
        const mAir = isExtAt(mx - nx * d1, my - ny * d1) && isExtAt(mx - nx * d2, my - ny * d2);
        if (pAir || mAir) hits++;
      }
      return hits * 2 >= fracs.length;
    }
  };
}

function classifyAndEmitCurve(extMask, svgHeight, rawLayer, isSmoothCand, pts, origSvgD, pushOne) {
  if (!extMask || rawLayer === "hidden" || rawLayer === "hatching" || !pts || pts.length < 2) {
    pushOne(rawLayer, origSvgD, pts);
    return;
  }
  const scale = extMask.scale;
  // Subdivide long segments (> 7.5 grid cells) so single straight lines crossing from exterior into interior split cleanly
  const dense = [pts[0]];
  for (let k = 0; k + 1 < pts.length; k++) {
    const a = pts[k], b = pts[k + 1];
    const dx = b[0] - a[0], dy = b[1] - a[1];
    const segCells = Math.hypot(dx, dy) * scale;
    const nSub = segCells > 7.5 ? Math.min(256, Math.ceil(segCells / 5.0)) : 1;
    for (let s = 1; s <= nSub; s++) {
      const t = s / nSub;
      dense.push([f2(a[0] + dx * t), f2(a[1] + dy * t)]);
    }
  }
  const nSeg = dense.length - 1;
  const flags = new Uint8Array(nSeg);
  const segLenCells = new Float32Array(nSeg);
  let extCount = 0;
  for (let k = 0; k < nSeg; k++) {
    const a = dense[k], b = dense[k + 1];
    segLenCells[k] = Math.hypot(b[0] - a[0], b[1] - a[1]) * scale;
    if (extMask.isSegExterior(a[0], a[1], b[0], b[1])) {
      flags[k] = 1;
      extCount++;
    }
  }
  const innerLayer = isSmoothCand ? "smooth" : "sharp";
  if (extCount === nSeg) {
    pushOne("silhouette", origSvgD, pts);
    return;
  }
  if (extCount === 0) {
    pushOne(innerLayer, origSvgD, pts);
    return;
  }
  // Mixed curve denoising: bridge short (< 7.0 cells) interior dropouts & suppress short (< 5.5 cells) grazing stubs
  let i = 0;
  while (i < nSeg) {
    if (flags[i] === 0) {
      let j = i + 1, runCells = segLenCells[i];
      while (j < nSeg && flags[j] === 0) { runCells += segLenCells[j]; j++; }
      if (i > 0 && j < nSeg && flags[i - 1] === 1 && flags[j] === 1 && runCells < 7.0) {
        for (let m = i; m < j; m++) flags[m] = 1;
      }
      i = j;
    } else i++;
  }
  i = 0;
  while (i < nSeg) {
    if (flags[i] === 1) {
      let j = i + 1, runCells = segLenCells[i];
      while (j < nSeg && flags[j] === 1) { runCells += segLenCells[j]; j++; }
      if ((i > 0 || j < nSeg) && runCells < 5.5) {
        for (let m = i; m < j; m++) flags[m] = 0;
      }
      i = j;
    } else i++;
  }
  let runStart = 0;
  while (runStart < nSeg) {
    const fVal = flags[runStart];
    let runEnd = runStart + 1;
    while (runEnd < nSeg && flags[runEnd] === fVal) runEnd++;
    const subPts = collapseCollinearPts(dense.slice(runStart, runEnd + 1));
    if (subPts.length >= 2) {
      let subD = `M${f2(subPts[0][0])} ${f2(svgHeight - subPts[0][1])}`;
      for (let j = 1; j < subPts.length; j++) {
        subD += ` L${f2(subPts[j][0])} ${f2(svgHeight - subPts[j][1])}`;
      }
      pushOne(fVal ? "silhouette" : innerLayer, subD, subPts);
    }
    runStart = runEnd;
  }
}

const convCache = new Map();
function ensureConvexities(meta, nRows) {
  const missing = [];
  const seen = new Set();
  for (let i = 0; i < nRows; i++) {
    const o = i * 13;
    if (meta[o + 8] !== 1007 && meta[o + 5] === 2006) {
      const eId = meta[o + 2];
      if (!convCache.has(eId) && !seen.has(eId)) {
        seen.add(eId);
        missing.push(eId);
      }
    }
  }
  if (missing.length > 0) {
    try {
      const res = ev.edgesConvexities(missing);
      const arr = (res && res.convexities) || [];
      for (let i = 0; i < missing.length && i < arr.length; i++) {
        convCache.set(missing[i], arr[i]);
      }
    } catch (_e) {}
  }
}

const viewResults = [];
for (const vt of viewTasks) {
  const vSvgPaths = { silhouette: [], sharp: [], smooth: [], hatching: [], hidden: [] };
  const vPreview = { silhouette: [], sharp: [], smooth: [], hidden: [] };
  const vPreviewColors = { silhouette: [], sharp: [], smooth: [], hidden: [] };
  const prevSilLen = preview.silhouette.length;
  const prevSharpLen = preview.sharp.length;
  const prevSmoothLen = preview.smooth.length;
  const eye = [vt.target[0] + vt.dir[0]*vt.camDist, vt.target[1] + vt.dir[1]*vt.camDist, vt.target[2] + vt.dir[2]*vt.camDist];
  const viewMat = camWorldCol(eye, vt.target, vt.up);
  const projMat = orthoCol(-vt.S, vt.S, vt.S, -vt.S, 0.001, vt.camDist * 4.0);
  const pxScale = vt.pxScale;
  const toPxX = (nx) => vt.cx + nx * pxScale;
  const toPxY = (ny) => vt.cy + ny * pxScale;
  const hlr = render.hiddenLines(bodyIds, {
    ...baseDrawOpts,
    camera: { projection: projMat, view: viewMat, viewport: vpMat },
  });
  const geo = hlr.geo;
  const meta = hlr.meta;
  const nRows = Math.floor(meta.length / 13);
  ensureConvexities(meta, nRows);
  const vdx = vt.dir[0], vdy = vt.dir[1], vdz = vt.dir[2];
  const rawItems = [];
  const visPolylines = [];
  const queueCurve = (rawLayer, isSmoothCand, pts, origSvgD, curveColor) => {
    rawItems.push({ rawLayer, isSmoothCand, pts, origSvgD, curveColor });
    if (rawLayer !== "hidden" && rawLayer !== "hatching" && pts && pts.length >= 2) {
      visPolylines.push(pts);
    }
  };

  for (let i = 0; i < nRows; i++) {
    const o = i * 13;
    const bIdx = meta[o + 0];
    const bId = meta[o + 1];
    const curveColor = bodyColorMap.get(bId) || bodyColorMap.get(bodyIds[bIdx]) || null;
    const eId = meta[o + 2];
    const fA = meta[o + 3];
    const fB = meta[o + 4];
    const c5 = meta[o + 5];
    const c7 = meta[o + 7];
    const c8 = meta[o + 8];
    const c9 = meta[o + 9];
    const off = meta[o + 11];
    const len = meta[o + 12];
    if (len <= 0) continue;

    let layer;
    let isSmoothCand = false;
    if (c8 === 1007) {
      layer = "hidden";
    } else if (c5 >= 2008) {
      layer = "hatching";
    } else if (c5 === 2007) {
      layer = "silhouette";
    } else {
      const nA = faceNorm.get(fA);
      const nB = faceNorm.get(fB);
      let isSil = (fA === 0 || fB === 0);
      if (nA && nB) {
        const dA = nA[0] * vdx + nA[1] * vdy + nA[2] * vdz;
        const dB = nB[0] * vdx + nB[1] * vdy + nB[2] * vdz;
        if ((dA > 0.015 && dB < -0.015) || (dA < -0.015 && dB > 0.015)) {
          isSil = true;
        }
      }
      const localDeg = getLocalDihedralDeg(fA, fB);
      const isBlend = blendFaces.has(fA) || blendFaces.has(fB);
      const conv = convCache.get(eId);
      isSmoothCand = (
        c9 === 1014 ||
        (conv !== undefined && conv <= 23594) ||
        localDeg < 28.0 ||
        (isBlend && localDeg < 45.0)
      );
      if (isSil) {
        layer = "silhouette";
      } else {
        layer = isSmoothCand ? "smooth" : "sharp";
      }
    }

    if (c7 === 3005 && len === 5) {
      const cx = toPxX(geo[off]), cy = toPxY(geo[off+1]);
      const rx = geo[off+2] * pxScale, ry = geo[off+3] * pxScale, rot = geo[off+4];
      if (vt.clipToVp && !inViewport(cx - rx, cy - ry, cx + rx, cy + ry)) continue;
      const cosR = Math.cos(rot), sinR = Math.sin(rot);
      const p0x = cx + rx * cosR, p0y = cy + rx * sinR;
      const p1x = cx - rx * cosR, p1y = cy - rx * sinR;
      const rotDegSvg = f2(-rot * 180 / Math.PI);
      const pts = [];
      const steps = Math.max(32, Math.min(160, Math.ceil(2 * Math.PI * Math.max(rx, ry) / 5.0)));
      for (let s = 0; s <= steps; s++) {
        const a = (s / steps) * Math.PI * 2;
        const ca = Math.cos(a) * rx, sa = Math.sin(a) * ry;
        pts.push([f2(cx + ca * cosR - sa * sinR), f2(cy + ca * sinR + sa * cosR)]);
      }
      const d = `M${f2(p0x)} ${f2(H - p0y)} A${f2(rx)} ${f2(ry)} ${rotDegSvg} 1 0 ${f2(p1x)} ${f2(H - p1y)} A${f2(rx)} ${f2(ry)} ${rotDegSvg} 1 0 ${f2(p0x)} ${f2(H - p0y)} Z`;
      queueCurve(layer, isSmoothCand, pts, d, curveColor);
    } else if (c7 === 3004 && len === 11) {
      const cx = toPxX(geo[off]), cy = toPxY(geo[off+1]);
      const rx = geo[off+2] * pxScale, ry = geo[off+3] * pxScale, rot = geo[off+4];
      const sx = toPxX(geo[off+5]), sy = toPxY(geo[off+6]);
      const ex = toPxX(geo[off+7]), ey = toPxY(geo[off+8]);
      const swYup = geo[off+9] ? 1 : 0;
      const la = geo[off+10] ? 1 : 0;
      if (vt.clipToVp && !inViewport(sx, sy, ex, ey)) continue;
      const rotDegSvg = f2(-rot * 180 / Math.PI);
      const swSvg = 1 - swYup;
      const pts = sampleEllipseArc(cx, cy, rx, ry, rot, sx, sy, ex, ey, la === 1, swYup === 1);
      const d = `M${f2(sx)} ${f2(H - sy)} A${f2(rx)} ${f2(ry)} ${rotDegSvg} ${la} ${swSvg} ${f2(ex)} ${f2(H - ey)}`;
      queueCurve(layer, isSmoothCand, pts, d, curveColor);
    } else if (c7 === 3009 && len >= 4) {
      let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity;
      for (let k = 0; k < len; k++) {
        const x = toPxX(geo[off + k*2]), y = toPxY(geo[off + k*2 + 1]);
        if (x < minX) minX = x; if (x > maxX) maxX = x;
        if (y < minY) minY = y; if (y > maxY) maxY = y;
      }
      if (vt.clipToVp && !inViewport(minX, minY, maxX, maxY)) continue;
      const x0 = toPxX(geo[off]), y0 = toPxY(geo[off+1]);
      let d = `M${f2(x0)} ${f2(H - y0)}`;
      const pl = [[f2(x0), f2(y0)]];
      let k = 1;
      while (k + 2 < len) {
        const p0x = toPxX(geo[off + (k-1)*2]), p0y = toPxY(geo[off + (k-1)*2 + 1]);
        const c1x = toPxX(geo[off + k*2]), c1y = toPxY(geo[off + k*2 + 1]);
        const c2x = toPxX(geo[off + (k+1)*2]), c2y = toPxY(geo[off + (k+1)*2 + 1]);
        const p3x = toPxX(geo[off + (k+2)*2]), p3y = toPxY(geo[off + (k+2)*2 + 1]);
        d += ` C${f2(c1x)} ${f2(H - c1y)} ${f2(c2x)} ${f2(H - c2y)} ${f2(p3x)} ${f2(H - p3y)}`;
        sampleCubic(p0x, p0y, c1x, c1y, c2x, c2y, p3x, p3y, pl);
        k += 3;
      }
      queueCurve(layer, isSmoothCand, pl, d, curveColor);
    } else if (len >= 2) {
      let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity;
      for (let k = 0; k < len; k++) {
        const x = toPxX(geo[off + k*2]), y = toPxY(geo[off + k*2 + 1]);
        if (x < minX) minX = x; if (x > maxX) maxX = x;
        if (y < minY) minY = y; if (y > maxY) maxY = y;
      }
      if (vt.clipToVp && !inViewport(minX, minY, maxX, maxY)) continue;
      const x0 = toPxX(geo[off]), y0 = toPxY(geo[off+1]);
      let d = `M${f2(x0)} ${f2(H - y0)}`;
      const pl = [[f2(x0), f2(y0)]];
      for (let k = 1; k < len; k++) {
        const x = toPxX(geo[off + k*2]), y = toPxY(geo[off + k*2 + 1]);
        d += ` L${f2(x)} ${f2(H - y)}`;
        pl.push([f2(x), f2(y)]);
      }
      queueCurve(layer, isSmoothCand, pl, d, curveColor);
    }
  }

  const extMask = buildExteriorMask(
    viewMat, 1.0 / vt.S, vt.cx, vt.cy, pxScale,
    visPolylines, vt.clipToVp ? W : 0, vt.clipToVp ? H : 0
  );
  let activeCurveColor = null;
  const pushOne = (lyr, dStr, plPts) => {
    const col = activeCurveColor;
    svgPaths[lyr].push({ d: dStr, col });
    vSvgPaths[lyr].push({ d: dStr, col });
    edgeCount++;
    if (lyr !== "hidden" || preview.hidden.length < maxPreviewHidden) {
      const targetKey = lyr === "hatching" ? "smooth" : lyr;
      if (plPts && plPts.length >= 2) {
        preview[targetKey].push(plPts);
        previewColors[targetKey].push(col);
        vPreview[targetKey].push(plPts);
        vPreviewColors[targetKey].push(col);
      }
    }
  };
  for (const item of rawItems) {
    activeCurveColor = item.curveColor || null;
    classifyAndEmitCurve(extMask, H, item.rawLayer, item.isSmoothCand, item.pts, item.origSvgD, pushOne);
  }

  if (CONFIG.shaded && CONFIG.shaded.enabled) {
    let vMinX = Infinity, vMaxX = -Infinity, vMinY = Infinity, vMaxY = -Infinity;
    const scan = (arr, startIdx) => {
      for (let i = startIdx; i < arr.length; i++) {
        for (const p of arr[i]) {
          if (p[0] < vMinX) vMinX = p[0]; if (p[0] > vMaxX) vMaxX = p[0];
          if (p[1] < vMinY) vMinY = p[1]; if (p[1] > vMaxY) vMaxY = p[1];
        }
      }
    };
    scan(preview.silhouette, prevSilLen);
    scan(preview.sharp, prevSharpLen);
    scan(preview.smooth, prevSmoothLen);
    if (Number.isFinite(vMinX) && vMaxX > vMinX && vMaxY > vMinY) {
      const bw = vMaxX - vMinX, bh = vMaxY - vMinY;
      const scale = Math.max(0.5, Math.min(4.0, CONFIG.shaded.pixelScale || 1.5));
      const baseMax = viewTasks.length > 1 ? 560 : 1024;
      const targetMax = Math.min(2048, Math.round(baseMax * (scale * 0.5)));
      const aspectV = bw / bh;
      const capW = Math.max(64, Math.round(aspectV >= 1 ? targetMax : targetMax * aspectV));
      const capH = Math.max(64, Math.round(aspectV >= 1 ? targetMax / aspectV : targetMax));
      const modelCenter = [(gMinX + gMaxX) * 0.5, (gMinY + gMaxY) * 0.5, (gMinZ + gMaxZ) * 0.5];
      try {
        capture({
          bodies: bodyIds,
          camera: { direction: vt.dir, up: vt.up, target: modelCenter },
          projection: "orthographic",
          margin: 0.06,
          width: capW,
          height: capH,
          background: "transparent",
          shading: "viewport",
          mask: { edges: false, curves: false }
        });
        shadedBoxes.push([f2(vMinX), f2(vMaxX), f2(vMinY), f2(vMaxY)]);
        vt._shadedSlot = shadedBoxes.length - 1;
      } catch (_e) {}
    }
  }
  viewResults.push({
    groupId: vt.groupId || "View_Current",
    svgPaths: vSvgPaths,
    preview: vPreview,
    previewColors: vPreviewColors,
    shadedSlot: vt._shadedSlot !== undefined ? vt._shadedSlot : -1,
  });
}

const useCol = CONFIG.style.useColors;
const colSil    = "#09090B";
const colInner  = "#18181B";
const colHatch  = useCol ? "#3B82F6" : "#555555";
const colHid    = useCol ? "#9CA3AF" : "#888888";

const lines = [];
lines.push(`<!-- PLASTILINE_NATIVE_HLR --><!-- PLASTILINE_OUTER_V2 -->`);
lines.push(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}" width="${W}" height="${H}">`);
lines.push(`  <defs><clipPath id="vp_clip"><rect x="0" y="0" width="${W}" height="${H}"/></clipPath></defs>`);
lines.push(`  <rect id="Canvas_Background" x="0" y="0" width="${W}" height="${H}" fill="#FFFFFF"/>`);

const emitGroup = (indent, id, arr, stroke, width, dash, allowPerPathCol) => {
  if (!arr.length || width <= 0) return;
  const dashAttr = dash ? ` stroke-dasharray="${dash}"` : "";
  lines.push(`${indent}<g id="${id}" fill="none" stroke="${stroke}" stroke-width="${width.toFixed(2)}" stroke-linecap="round" stroke-linejoin="round"${dashAttr}>`);
  for (const entry of arr) {
    const dStr = typeof entry === "string" ? entry : entry.d;
    const pCol = allowPerPathCol && useCol && entry && entry.col ? ` stroke="${entry.col}"` : "";
    lines.push(`${indent}  <path d="${dStr}"${pCol}/>`);
  }
  lines.push(`${indent}</g>`);
};

const emitViewLayers = (indent, sp, shadedSlot) => {
  if (shadedSlot >= 0) lines.push(`${indent}<!-- SHADED_SLOT_${shadedSlot} -->`);
  // Bottom-to-top: 01_Silhouette at bottom, 02 & 03 share identical stroke width
  emitGroup(indent, "01_Silhouette", sp.silhouette, colSil, CONFIG.style.silhouetteStroke, null, false);
  emitGroup(indent, "04_Hidden_Dashed", sp.hidden, colHid, CONFIG.hidden.strokeWidth, `${CONFIG.hidden.dashLength.toFixed(1)} ${CONFIG.hidden.dashGap.toFixed(1)}`, true);
  emitGroup(indent, "05_Hatching", sp.hatching, colHatch, Math.max(0.2, CONFIG.style.visibleStroke), null, true);
  emitGroup(indent, "03_Smooth_Tangent", sp.smooth, colInner, CONFIG.style.visibleStroke, null, true);
  emitGroup(indent, "02_Sharp_Edges", sp.sharp, colInner, CONFIG.style.visibleStroke, null, true);
};

if (viewResults.length > 1) {
  // Multi-view hierarchy: Overall Group -> Per-View Group (e.g. View_Front, View_Right) -> Per-Layer Groups
  lines.push(`  <g id="PLASTILINE_MultiView" clip-path="url(#vp_clip)">`);
  for (const vr of viewResults) {
    lines.push(`    <g id="${vr.groupId}">`);
    emitViewLayers("      ", vr.svgPaths, vr.shadedSlot);
    lines.push(`    </g>`);
  }
  lines.push(`  </g>`);
} else if (viewResults.length === 1) {
  lines.push(`  <g id="PLASTILINE_Drawing" clip-path="url(#vp_clip)">`);
  emitViewLayers("    ", viewResults[0].svgPaths, viewResults[0].shadedSlot);
  lines.push(`  </g>`);
}
lines.push(`</svg>`);

return {
  meta: {
    bodyCount: bodyIds.length,
    edgeCount,
    selectionMode,
    svgH: H,
    pxPerMm: viewTasks.length > 0 ? (viewTasks[0].pxScale / viewTasks[0].S) / 1000.0 : null,
    bboxMm: [
      +((gMaxX - gMinX) * 1000).toFixed(2),
      +((gMaxY - gMinY) * 1000).toFixed(2),
      +((gMaxZ - gMinZ) * 1000).toFixed(2),
    ],
  },
  svg: lines.join("\n"),
  shadedBoxes,
  preview,
  previewColors,
  subViews: viewResults.length > 1
    ? viewResults.map(vr => ({ name: vr.groupId, layers: vr.preview, colors: vr.previewColors }))
    : [],
};
"##;

const ENGINEERING_SHEET_SCRIPT_BODY: &str = r##"
function isEffectivelyHidden(ref) {
  let cur = ref;
  while (cur !== undefined && cur !== null) {
    if (scene.isHidden(cur)) return true;
    if (typeof scene.isVisible === "function" && !scene.isVisible(cur)) return true;
    cur = scene.parent(cur);
  }
  return false;
}

function collectGroupBodies(groupKey, outSet) {
  const solidSheetSet = new Set([...scene.solids, ...scene.sheets]);
  const stack = [groupKey];
  while (stack.length > 0) {
    const gk = stack.pop();
    const kids = scene.children(gk) || [];
    for (const k of kids) {
      if (typeof k === "number") {
        if (solidSheetSet.has(k) && !isEffectivelyHidden(k)) outSet.add(k);
      } else if (typeof k === "string" && !isEffectivelyHidden(k)) {
        stack.push(k);
      }
    }
  }
}

const selectedSet = new Set();
for (const id of selection.solids) { if (!isEffectivelyHidden(id)) selectedSet.add(id); }
for (const id of selection.sheets) { if (!isEffectivelyHidden(id)) selectedSet.add(id); }
for (const gk of selection.groups) { if (!isEffectivelyHidden(gk)) collectGroupBodies(gk, selectedSet); }
const subTopols = [...selection.faces, ...selection.edges, ...selection.vertices];
if (subTopols.length > 0) {
  const owners = find.bodies(subTopols);
  for (const b of (owners.bodies || [])) {
    if (!isEffectivelyHidden(b)) selectedSet.add(b);
  }
}

const solidSet = new Set(scene.solids);
const hasForced = Array.isArray(CONFIG.forcedBodyIds) && CONFIG.forcedBodyIds.length > 0;
const selectionMode = selectedSet.size > 0 ? "selected" : (hasForced ? "isolated" : "all");
let bodyIds = selectedSet.size > 0
  ? Array.from(selectedSet).filter(id => solidSet.has(id))
  : (hasForced
      ? CONFIG.forcedBodyIds.filter(id => !isEffectivelyHidden(id))
      : scene.solids.filter(id => !isEffectivelyHidden(id)));
if (bodyIds.length === 0) {
  bodyIds = selectedSet.size > 0
    ? Array.from(selectedSet)
    : [...scene.solids, ...scene.sheets].filter(id => !isEffectivelyHidden(id));
}

if (bodyIds.length === 0) {
  return { error: "EMPTY_SCENE", message: "Plasticity 当前场景中没有可见实体。" };
}

function norm3(v) { const l = Math.hypot(v[0],v[1],v[2])||1; return [v[0]/l,v[1]/l,v[2]/l]; }
function cross3(a,b) { return [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]]; }

function camWorldCol(eye, target, up) {
  const z = norm3([eye[0]-target[0], eye[1]-target[1], eye[2]-target[2]]);
  let x = cross3(up, z);
  if (Math.hypot(x[0],x[1],x[2]) < 1e-6) x = cross3([0,1,0], z);
  x = norm3(x);
  const y = cross3(z, x);
  return new Float64Array([
    x[0], x[1], x[2], 0,
    y[0], y[1], y[2], 0,
    z[0], z[1], z[2], 0,
    eye[0], eye[1], eye[2], 1
  ]);
}
function orthoCol(l, r, t, b, n, f) {
  const w = 1/(r-l), h = 1/(t-b), p = 1/(f-n);
  return new Float64Array([
    2*w, 0, 0, 0,
    0, 2*h, 0, 0,
    0, 0, -2*p, 0,
    -(r+l)*w, -(t+b)*h, -(f+n)*p, 1
  ]);
}
const I = new Float64Array([1,0,0,0, 0,1,0,0, 0,0,1,0, 0,0,0,1]);

const feBox = render.facetEdges(bodyIds, { curveChordTolerance: 0.01 });
const tb = feBox.totalBboxes || [];
let gMinX = Infinity, gMaxX = -Infinity, gMinY = Infinity, gMaxY = -Infinity, gMinZ = Infinity, gMaxZ = -Infinity;
for (let i = 0; i < bodyIds.length; i++) {
  const o = i * 6;
  if (o + 5 >= tb.length) continue;
  const x0 = tb[o], y0 = tb[o+1], z0 = tb[o+2], x1 = tb[o+3], y1 = tb[o+4], z1 = tb[o+5];
  if (!Number.isFinite(x0) || !Number.isFinite(x1) || x0 > x1) continue;
  if (x0 < gMinX) gMinX = x0; if (x1 > gMaxX) gMaxX = x1;
  if (y0 < gMinY) gMinY = y0; if (y1 > gMaxY) gMaxY = y1;
  if (z0 < gMinZ) gMinZ = z0; if (z1 > gMaxZ) gMaxZ = z1;
}
if (!Number.isFinite(gMinX)) {
  const ffBox = render.facetFaces(bodyIds, { curveChordTolerance: 0.01 });
  const fp = ffBox.faces && ffBox.faces.positions ? ffBox.faces.positions : [];
  for (let i = 0; i < fp.length; i += 3) {
    const x = fp[i], y = fp[i+1], z = fp[i+2];
    if (x < gMinX) gMinX = x; if (x > gMaxX) gMaxX = x;
    if (y < gMinY) gMinY = y; if (y > gMaxY) gMaxY = y;
    if (z < gMinZ) gMinZ = z; if (z > gMaxZ) gMaxZ = z;
  }
}
if (!Number.isFinite(gMinX)) { gMinX = -0.05; gMaxX = 0.05; gMinY = -0.05; gMaxY = 0.05; gMinZ = -0.05; gMaxZ = 0.05; }
const target = [(gMinX+gMaxX)*0.5, (gMinY+gMaxY)*0.5, (gMinZ+gMaxZ)*0.5];
const sizeX = Math.max(gMaxX - gMinX, 1e-4);
const sizeY = Math.max(gMaxY - gMinY, 1e-4);
const sizeZ = Math.max(gMaxZ - gMinZ, 1e-4);
const diag = Math.hypot(sizeX, sizeY, sizeZ) || 0.1;

const W = CONFIG.sheetW;
const H = CONFIG.sheetH;
const pxPerMm = W / CONFIG.sheetWMm; // 4.0 px/mm
const padOuter = 8.0 * pxPerMm;
const padLeft = CONFIG.isAnsi ? 10.0 * pxPerMm : 18.0 * pxPerMm;
const innerL = padLeft, innerT = padOuter, innerR = W - padOuter, innerB = H - padOuter;
const innerW = innerR - innerL, innerH = innerB - innerT;
const tbW = 140.0 * pxPerMm, tbH = 38.0 * pxPerMm;

// 4-view quadrant layout (ISO = First-Angle, ANSI = Third-Angle)
const d3 = 1 / Math.sqrt(3);
const drawAreaW = innerW;
const drawAreaH = innerH - tbH - 6.0 * pxPerMm;
const qW = drawAreaW * 0.5;
const qH = drawAreaH * 0.5;

const viewDefs = CONFIG.isAnsi
  ? [
      { key: "top",   groupId: "View_Top",       label: "TOP VIEW",   dir: [0,0,1],    up: [0,1,0], cx: innerL + qW*0.5, cy: innerT + qH*0.5 },
      { key: "iso",   groupId: "View_Isometric", label: "ISOMETRIC",  dir: [d3,-d3,d3],up: [0,0,1], cx: innerL + qW*1.5, cy: innerT + qH*0.5 },
      { key: "front", groupId: "View_Front",     label: "FRONT VIEW", dir: [0,-1,0],   up: [0,0,1], cx: innerL + qW*0.5, cy: innerT + qH*1.5 },
      { key: "right", groupId: "View_Right",     label: "RIGHT VIEW", dir: [1,0,0],    up: [0,0,1], cx: innerL + qW*1.5, cy: innerT + qH*1.5 },
    ]
  : [
      { key: "front", groupId: "View_Front",     label: "FRONT VIEW", dir: [0,-1,0],   up: [0,0,1], cx: innerL + qW*0.5, cy: innerT + qH*0.5 },
      { key: "left",  groupId: "View_Left",      label: "LEFT VIEW",  dir: [-1,0,0],   up: [0,0,1], cx: innerL + qW*1.5, cy: innerT + qH*0.5 },
      { key: "top",   groupId: "View_Top",       label: "TOP VIEW",   dir: [0,0,1],    up: [0,1,0], cx: innerL + qW*0.5, cy: innerT + qH*1.5 },
      { key: "iso",   groupId: "View_Isometric", label: "ISOMETRIC",  dir: [d3,-d3,d3],up: [0,0,1], cx: innerL + qW*1.5, cy: innerT + qH*1.5 },
    ];

// Unified standard engineering scale across all 4 views
const maxWorldSpan = Math.max(sizeX, sizeY, sizeZ, diag * 0.85);
const availCellMm = Math.min(qW, qH) * 0.72 / pxPerMm;
const rawScale = availCellMm / (maxWorldSpan * 1000.0);
const stdScales = [
  [5, "5:1"], [2, "2:1"], [1, "1:1"], [0.5, "1:2"], [0.25, "1:4"],
  [0.2, "1:5"], [0.1, "1:10"], [0.05, "1:20"], [0.02, "1:50"], [0.01, "1:100"]
];
let chosenScale = rawScale, scaleText = `1:${Math.max(1, Math.round(1 / Math.max(rawScale, 1e-4)))}`;
for (const [val, txt] of stdScales) {
  if (val <= rawScale * 1.05) { chosenScale = val; scaleText = txt; break; }
}
// px per meter on the sheet:
const pxPerMeter = chosenScale * 1000.0 * pxPerMm;
const S = diag * 1.2;
const ndcToPx = S * pxPerMeter;
const f2 = (v) => (Math.round(v * 100) / 100);

const svgPaths = { silhouette: [], sharp: [], smooth: [], hidden: [] };
const preview = { silhouette: [], sharp: [], smooth: [], hidden: [], frame: [] };
const viewResults = [];

// Extract Plasticity per-body (or ancestor group) material color once for all target bodies
const bodyColorMap = new Map();
for (const bid of bodyIds) {
  let col = null;
  try {
    let cur = bid;
    while (cur !== undefined && cur !== null) {
      let m = null;
      try { m = scene.material(cur); } catch (_e) {}
      if (m && typeof m.color === "string" && /^#[0-9a-fA-F]{6}$/.test(m.color)) {
        col = m.color;
        break;
      }
      try { cur = scene.parent(cur); } catch (_e) { break; }
    }
  } catch (_e) {}
  if (col) bodyColorMap.set(bid, col);
}

// Add outer + inner sheet frame to preview.frame so preview canvas shows the ISO/ANSI border without contaminating view outer-silhouette extraction!
preview.frame.push([
  [f2(innerL), f2(H - innerT)], [f2(innerR), f2(H - innerT)],
  [f2(innerR), f2(H - innerB)], [f2(innerL), f2(H - innerB)], [f2(innerL), f2(H - innerT)]
]);
preview.frame.push([
  [f2(innerR - tbW), f2(H - innerB)], [f2(innerR - tbW), f2(H - (innerB - tbH))],
  [f2(innerR), f2(H - (innerB - tbH))]
]);

function sampleEllipseArc(cx, cy, rx, ry, rot, sx, sy, ex, ey, largeArc, sweep) {
  if (rx < 1e-4 || ry < 1e-4) return [[f2(sx), f2(sy)], [f2(ex), f2(ey)]];
  const cosR = Math.cos(rot), sinR = Math.sin(rot);
  const toAngle = (px, py) => {
    const dx = px - cx, dy = py - cy;
    return Math.atan2((-dx*sinR + dy*cosR)/ry, (dx*cosR + dy*sinR)/rx);
  };
  const a0 = toAngle(sx, sy), a1 = toAngle(ex, ey);
  let da = a1 - a0;
  if (sweep) {
    while (da < 0) da += Math.PI * 2;
    if (!largeArc && da > Math.PI) da -= Math.PI * 2;
    if (largeArc && da < Math.PI) da = -(Math.PI * 2 - da);
  } else {
    while (da > 0) da -= Math.PI * 2;
    if (!largeArc && da < -Math.PI) da += Math.PI * 2;
    if (largeArc && da > -Math.PI) da = (Math.PI * 2 + da);
  }
  const steps = Math.max(4, Math.min(20, Math.ceil(Math.abs(da) / (Math.PI / 10))));
  const pts = [];
  for (let s = 0; s <= steps; s++) {
    const a = a0 + da * (s / steps);
    const ca = Math.cos(a)*rx, sa = Math.sin(a)*ry;
    pts.push([f2(cx + ca*cosR - sa*sinR), f2(cy + ca*sinR + sa*cosR)]);
  }
  return pts;
}

let edgeCount = 0;
const camDist = Math.max(diag * 6.0, 2.0);
const projMat = orthoCol(-S, S, S, -S, 0.001, camDist * 4.0);

const faceNorm = new Map();
let meshPos = null;
let meshIdx = null;
try {
  const facetTol = Math.max(0.00003, Math.min(0.004, diag * 0.00045));
  const ff = render.facetFaces(bodyIds, {
    curveChordTolerance: facetTol,
    curveChordAngle: 5.0 * Math.PI / 180,
  });
  const fIds = (ff && ff.faces && ff.faces.ids) || [];
  const fNorms = (ff && ff.faces && ff.faces.normals) || [];
  const rawIdx = (ff && ff.faces && ff.faces.indices) || [];
  const fGroups = (ff && ff.faces && ff.faces.groups) || [];
  meshPos = (ff && ff.faces && ff.faces.positions) || null;
  const idxOffsets = (ff && ff.faces && ff.faces.indexOffsets) || [0, rawIdx.length];
  const posOffsets = (ff && ff.faces && ff.faces.positionOffsets) || [0, meshPos ? meshPos.length : 0];
  const faceOffsets = (ff && ff.faces && ff.faces.offsets) || [0, fIds.length];
  const numBodiesF = Math.max(1, idxOffsets.length - 1);
  const globalIdx = new Uint32Array(rawIdx.length);
  for (let b = 0; b < numBodiesF; b++) {
    const iStart = idxOffsets[b] || 0;
    const iEnd = idxOffsets[b + 1] !== undefined ? idxOffsets[b + 1] : rawIdx.length;
    const vBase = Math.floor((posOffsets[b] || 0) / 3);
    for (let k = iStart; k < iEnd; k++) globalIdx[k] = rawIdx[k] + vBase;
  }
  meshIdx = globalIdx.length ? globalIdx : null;
  for (let b = 0; b < numBodiesF; b++) {
    const iStart = idxOffsets[b] || 0;
    const fStart = faceOffsets[b] || 0;
    const fEnd = faceOffsets[b + 1] !== undefined ? faceOffsets[b + 1] : fIds.length;
    for (let fi = fStart; fi < fEnd; fi++) {
      const start = iStart + (fGroups[fi * 2] || 0);
      const count = fGroups[fi * 2 + 1] || 0;
      if (!count) continue;
      let nx = 0, ny = 0, nz = 0;
      const step = Math.max(1, Math.floor(count / 12));
      const end = Math.min(globalIdx.length, start + count);
      for (let k = start; k < end; k += step) {
        const vi = globalIdx[k] * 3;
        nx += fNorms[vi]; ny += fNorms[vi + 1]; nz += fNorms[vi + 2];
      }
      const len = Math.hypot(nx, ny, nz);
      if (len > 1e-6) faceNorm.set(fIds[fi], [nx / len, ny / len, nz / len]);
    }
  }
} catch (_e) {}

function chamferDist34(mask, gw, gh) {
  const INF = 1000000;
  const dist = new Int32Array(gw * gh);
  for (let y = 0; y < gh; y++) {
    const row = y * gw;
    for (let x = 0; x < gw; x++) {
      const idx = row + x;
      if (mask[idx]) { dist[idx] = 0; continue; }
      let d = INF;
      if (y > 0) {
        const prow = idx - gw;
        if (dist[prow] + 3 < d) d = dist[prow] + 3;
        if (x > 0 && dist[prow - 1] + 4 < d) d = dist[prow - 1] + 4;
        if (x + 1 < gw && dist[prow + 1] + 4 < d) d = dist[prow + 1] + 4;
      }
      if (x > 0 && dist[idx - 1] + 3 < d) d = dist[idx - 1] + 3;
      dist[idx] = d;
    }
  }
  for (let y = gh - 1; y >= 0; y--) {
    const row = y * gw;
    for (let x = gw - 1; x >= 0; x--) {
      const idx = row + x;
      let d = dist[idx];
      if (d === 0) continue;
      if (y + 1 < gh) {
        const nrow = idx + gw;
        if (dist[nrow] + 3 < d) d = dist[nrow] + 3;
        if (x + 1 < gw && dist[nrow + 1] + 4 < d) d = dist[nrow + 1] + 4;
        if (x > 0 && dist[nrow - 1] + 4 < d) d = dist[nrow - 1] + 4;
      }
      if (x + 1 < gw && dist[idx + 1] + 3 < d) d = dist[idx + 1] + 3;
      dist[idx] = d;
    }
  }
  return dist;
}

function collapseCollinearPts(pts) {
  if (!pts || pts.length <= 2) return pts;
  const out = [pts[0]];
  for (let i = 1; i < pts.length - 1; i++) {
    const a = out[out.length - 1], b = pts[i], c = pts[i + 1];
    const dx = c[0] - a[0], dy = c[1] - a[1];
    const len = Math.hypot(dx, dy);
    if (len > 1e-5) {
      const cross = Math.abs((b[0] - a[0]) * dy - (b[1] - a[1]) * dx) / len;
      const dot = (b[0] - a[0]) * dx + (b[1] - a[1]) * dy;
      if (cross < 1e-3 && dot >= 0 && dot <= len * len) continue;
    }
    out.push(b);
  }
  out.push(pts[pts.length - 1]);
  return out;
}

function buildViewExteriorMask(viewMat, invS, cx, cy, pxScale, visPolylines) {
  let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity;
  for (const pl of visPolylines) {
    for (const p of pl) {
      if (p[0] < minX) minX = p[0]; if (p[0] > maxX) maxX = p[0];
      if (p[1] < minY) minY = p[1]; if (p[1] > maxY) maxY = p[1];
    }
  }
  const spanX = maxX - minX, spanY = maxY - minY;
  if (!Number.isFinite(spanX) || !Number.isFinite(spanY) || spanX < 1e-4 || spanY < 1e-4) return null;
  const PAD = 32, MAX_G = 1100;
  const scale = (MAX_G - PAD * 2) / Math.max(spanX, spanY);
  const gw = Math.max(72, Math.min(MAX_G, Math.ceil(spanX * scale) + PAD * 2 + 1));
  const gh = Math.max(72, Math.min(MAX_G, Math.ceil(spanY * scale) + PAD * 2 + 1));
  const totalCells = gw * gh;
  const occ = new Uint8Array(totalCells);
  const wall = new Uint8Array(totalCells);
  if (meshPos && meshIdx && meshPos.length >= 9 && meshIdx.length >= 3) {
    const rx = viewMat[0], ry = viewMat[1], rz = viewMat[2];
    const ux = viewMat[4], uy = viewMat[5], uz = viewMat[6];
    const ex = viewMat[12], ey = viewMat[13], ez = viewMat[14];
    const nVerts = Math.floor(meshPos.length / 3);
    const px = new Float32Array(nVerts), py = new Float32Array(nVerts);
    const kScale = invS * pxScale;
    for (let i = 0; i < nVerts; i++) {
      const o = i * 3;
      const dx = meshPos[o] - ex, dy = meshPos[o + 1] - ey, dz = meshPos[o + 2] - ez;
      px[i] = (cx + (dx * rx + dy * ry + dz * rz) * kScale - minX) * scale + PAD;
      py[i] = (cy + (dx * ux + dy * uy + dz * uz) * kScale - minY) * scale + PAD;
    }
    for (let t = 0; t + 2 < meshIdx.length; t += 3) {
      const i0 = meshIdx[t], i1 = meshIdx[t + 1], i2 = meshIdx[t + 2];
      const x0 = px[i0], y0 = py[i0], x1 = px[i1], y1 = py[i1], x2 = px[i2], y2 = py[i2];
      if (Math.max(x0, x1, x2) < 1 || Math.min(x0, x1, x2) >= gw - 1 ||
          Math.max(y0, y1, y2) < 1 || Math.min(y0, y1, y2) >= gh - 1) continue;
      const bx0 = Math.max(1, Math.floor(Math.min(x0, x1, x2)));
      const bx1 = Math.min(gw - 2, Math.ceil(Math.max(x0, x1, x2)));
      const by0 = Math.max(1, Math.floor(Math.min(y0, y1, y2)));
      const by1 = Math.min(gh - 2, Math.ceil(Math.max(y0, y1, y2)));
      const area = (x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0);
      if (Math.abs(area) < 1e-4) continue;
      const sgn = area > 0 ? 1.0 : -1.0;
      const e0x = (y1 - y0) * sgn, e0y = -(x1 - x0) * sgn, tol0 = -0.35 * Math.hypot(e0x, e0y);
      const e1x = (y2 - y1) * sgn, e1y = -(x2 - x1) * sgn, tol1 = -0.35 * Math.hypot(e1x, e1y);
      const e2x = (y0 - y2) * sgn, e2y = -(x0 - x2) * sgn, tol2 = -0.35 * Math.hypot(e2x, e2y);
      for (let gy = by0; gy <= by1; gy++) {
        const pyc = gy + 0.5, row = gy * gw;
        for (let gx = bx0; gx <= bx1; gx++) {
          if (occ[row + gx]) continue;
          const pxc = gx + 0.5;
          if ((pxc - x0) * e0x + (pyc - y0) * e0y >= tol0 &&
              (pxc - x1) * e1x + (pyc - y1) * e1y >= tol1 &&
              (pxc - x2) * e2x + (pyc - y2) * e2y >= tol2) occ[row + gx] = 1;
        }
      }
    }
  }
  for (const pl of visPolylines) {
    for (let k = 0; k + 1 < pl.length; k++) {
      const x0 = (pl[k][0] - minX) * scale + PAD, y0 = (pl[k][1] - minY) * scale + PAD;
      const x1 = (pl[k + 1][0] - minX) * scale + PAD, y1 = (pl[k + 1][1] - minY) * scale + PAD;
      const dx = x1 - x0, dy = y1 - y0;
      const steps = Math.max(1, Math.ceil(Math.hypot(dx, dy) * 2.2));
      for (let s = 0; s <= steps; s++) {
        const t = s / steps;
        const gx0 = Math.round(x0 + dx * t), gy0 = Math.round(y0 + dy * t);
        for (let oy = -1; oy <= 1; oy++) {
          const yy = gy0 + oy;
          if (yy < 1 || yy >= gh - 1) continue;
          const row = yy * gw;
          for (let ox = -1; ox <= 1; ox++) {
            const xx = gx0 + ox;
            if (xx >= 1 && xx < gw - 1) wall[row + xx] = 1;
          }
        }
      }
    }
  }
  const solid = new Uint8Array(totalCells);
  for (let i = 0; i < totalCells; i++) solid[i] = (occ[i] | wall[i]);
  const rClose = Math.max(5, Math.round(Math.max(spanX, spanY) * scale * 0.0045));
  const distSolid = chamferDist34(solid, gw, gh);
  const rCloseC34 = rClose * 3;
  const solidDil = new Uint8Array(totalCells);
  for (let i = 0; i < totalCells; i++) if (distSolid[i] <= rCloseC34) solidDil[i] = 1;
  const ext = new Uint8Array(totalCells);
  const queue = new Int32Array(totalCells);
  let qh = 0, qt = 0;
  for (let x = 0; x < gw; x++) {
    const top = x, bot = (gh - 1) * gw + x;
    if (!solidDil[top] && !ext[top]) { ext[top] = 1; queue[qt++] = top; }
    if (!solidDil[bot] && !ext[bot]) { ext[bot] = 1; queue[qt++] = bot; }
  }
  for (let y = 1; y < gh - 1; y++) {
    const left = y * gw, right = y * gw + (gw - 1);
    if (!solidDil[left] && !ext[left]) { ext[left] = 1; queue[qt++] = left; }
    if (!solidDil[right] && !ext[right]) { ext[right] = 1; queue[qt++] = right; }
  }
  while (qh < qt) {
    const idx = queue[qh++];
    const gx = idx % gw, gy = (idx - gx) / gw;
    if (gx > 0 && !solidDil[idx - 1] && !ext[idx - 1]) { ext[idx - 1] = 1; queue[qt++] = idx - 1; }
    if (gx + 1 < gw && !solidDil[idx + 1] && !ext[idx + 1]) { ext[idx + 1] = 1; queue[qt++] = idx + 1; }
    if (gy > 0 && !solidDil[idx - gw] && !ext[idx - gw]) { ext[idx - gw] = 1; queue[qt++] = idx - gw; }
    if (gy + 1 < gh && !solidDil[idx + gw] && !ext[idx + gw]) { ext[idx + gw] = 1; queue[qt++] = idx + gw; }
  }
  const maxSteps = Math.ceil(rClose * 2.8);
  const stepBuf = new Uint16Array(totalCells);
  qh = 0; qt = 0;
  for (let i = 0; i < totalCells; i++) if (ext[i]) queue[qt++] = i;
  while (qh < qt) {
    const idx = queue[qh++];
    const ns = stepBuf[idx] + 1;
    if (ns > maxSteps) continue;
    const gx = idx % gw, gy = (idx - gx) / gw;
    if (gx > 0 && !wall[idx - 1] && !occ[idx - 1] && !ext[idx - 1]) { ext[idx - 1] = 1; stepBuf[idx - 1] = ns; queue[qt++] = idx - 1; }
    if (gx + 1 < gw && !wall[idx + 1] && !occ[idx + 1] && !ext[idx + 1]) { ext[idx + 1] = 1; stepBuf[idx + 1] = ns; queue[qt++] = idx + 1; }
    if (gy > 0 && !wall[idx - gw] && !occ[idx - gw] && !ext[idx - gw]) { ext[idx - gw] = 1; stepBuf[idx - gw] = ns; queue[qt++] = idx - gw; }
    if (gy + 1 < gh && !wall[idx + gw] && !occ[idx + gw] && !ext[idx + gw]) { ext[idx + gw] = 1; stepBuf[idx + gw] = ns; queue[qt++] = idx + gw; }
  }
  const distExt = chamferDist34(ext, gw, gh);
  const isExtAt = (gx, gy) => {
    const ix = Math.round(gx), iy = Math.round(gy);
    if (ix < 0 || ix >= gw || iy < 0 || iy >= gh) return 1;
    return ext[iy * gw + ix];
  };
  const distExtAt = (gx, gy) => {
    const ix = Math.round(gx), iy = Math.round(gy);
    if (ix < 0 || ix >= gw || iy < 0 || iy >= gh) return 0;
    return distExt[iy * gw + ix];
  };
  return {
    scale,
    isSegExterior(ax, ay, bx, by) {
      const tx = bx - ax, ty = by - ay;
      const tl = Math.hypot(tx, ty);
      if (tl < 1e-5) return false;
      const nx = -ty / tl, ny = tx / tl;
      const d1 = 2.6, d2 = 4.6;
      const fracs = (tl * scale > 4.0) ? [0.25, 0.5, 0.75] : [0.5];
      let hits = 0;
      for (const f of fracs) {
        const mx = (ax + tx * f - minX) * scale + PAD;
        const my = (ay + ty * f - minY) * scale + PAD;
        if (distExtAt(mx, my) > 9) continue;
        const pAir = isExtAt(mx + nx * d1, my + ny * d1) && isExtAt(mx + nx * d2, my + ny * d2);
        const mAir = isExtAt(mx - nx * d1, my - ny * d1) && isExtAt(mx - nx * d2, my - ny * d2);
        if (pAir || mAir) hits++;
      }
      return hits * 2 >= fracs.length;
    }
  };
}

const convCache = new Map();
for (const vd of viewDefs) {
  const vPreview = { silhouette: [], sharp: [], smooth: [], hidden: [] };
  const vColors = { silhouette: [], sharp: [], smooth: [], hidden: [] };
  const dir = norm3(vd.dir);
  const eye = [target[0] + dir[0]*camDist, target[1] + dir[1]*camDist, target[2] + dir[2]*camDist];
  const viewMat = camWorldCol(eye, target, vd.up);
  const hlr = render.hiddenLines(bodyIds, {
    camera: { projection: projMat, view: viewMat, viewport: I },
    includeEdges: CONFIG.style.visibleStroke > 0,
    includeSilhouette: CONFIG.style.silhouetteStroke > 0,
    includeSmooth: CONFIG.style.smoothStroke > 0,
    includeInvisible: CONFIG.hidden.enabled && CONFIG.hidden.strokeWidth > 0,
    curveChordTolerance: CONFIG.tolerance.chordTol,
    curveChordAngle: CONFIG.tolerance.chordAngleDeg * Math.PI / 180,
  });
  const geo = hlr.geo, meta = hlr.meta;
  const nRows = Math.floor(meta.length / 13);
  const missing = [];
  const seen = new Set();
  for (let i = 0; i < nRows; i++) {
    const o = i * 13;
    if (meta[o + 8] !== 1007 && meta[o + 5] === 2006) {
      const eId = meta[o + 2];
      if (!convCache.has(eId) && !seen.has(eId)) { seen.add(eId); missing.push(eId); }
    }
  }
  if (missing.length > 0) {
    try {
      const res = ev.edgesConvexities(missing);
      const arr = (res && res.convexities) || [];
      for (let i = 0; i < missing.length && i < arr.length; i++) convCache.set(missing[i], arr[i]);
    } catch (_e) {}
  }
  const toX = (nx) => vd.cx + nx * ndcToPx;
  const toY = (ny) => (H - vd.cy) + ny * ndcToPx; // Y-up for preview, SVG uses H - y
  const vdx = dir[0], vdy = dir[1], vdz = dir[2];
  const rawItems = [];
  const visPolylines = [];
  const queueItem = (rawLayer, isSmoothCand, pts, dStr, curveColor) => {
    rawItems.push({ rawLayer, isSmoothCand, pts, dStr, curveColor });
    if (rawLayer !== "hidden" && pts && pts.length >= 2) visPolylines.push(pts);
  };

  for (let i = 0; i < nRows; i++) {
    const o = i * 13;
    const bIdx = meta[o + 0];
    const bId = meta[o + 1];
    const curveColor = bodyColorMap.get(bId) || bodyColorMap.get(bodyIds[bIdx]) || null;
    const eId = meta[o+2], fA = meta[o+3], fB = meta[o+4];
    const c5 = meta[o+5], c7 = meta[o+7], c8 = meta[o+8], c9 = meta[o+9];
    const off = meta[o+11], len = meta[o+12];
    if (len <= 0) continue;
    let layer;
    let isSmoothCand = false;
    if (c8 === 1007) {
      layer = "hidden";
    } else if (c5 === 2007) {
      layer = "silhouette";
    } else {
      const nA = faceNorm.get(fA), nB = faceNorm.get(fB);
      let isSil = (fA === 0 || fB === 0);
      let dihedralDeg = 90.0;
      if (nA && nB) {
        const dA = nA[0]*vdx + nA[1]*vdy + nA[2]*vdz;
        const dB = nB[0]*vdx + nB[1]*vdy + nB[2]*vdz;
        if ((dA > 0.015 && dB < -0.015) || (dA < -0.015 && dB > 0.015)) isSil = true;
        const cosD = Math.max(-1, Math.min(1, nA[0]*nB[0] + nA[1]*nB[1] + nA[2]*nB[2]));
        dihedralDeg = Math.acos(cosD) * 180.0 / Math.PI;
      }
      const conv = convCache.get(eId);
      isSmoothCand = (c9 === 1014 || (conv !== undefined && conv <= 23594) || dihedralDeg < 18.0);
      layer = isSil ? "silhouette" : (isSmoothCand ? "smooth" : "sharp");
    }

    if (c7 === 3005 && len === 5) {
      const cx = toX(geo[off]), cy = toY(geo[off+1]);
      const rx = geo[off+2]*ndcToPx, ry = geo[off+3]*ndcToPx, rot = geo[off+4];
      const cosR = Math.cos(rot), sinR = Math.sin(rot);
      const p0x = cx + rx*cosR, p0y = cy + rx*sinR;
      const p1x = cx - rx*cosR, p1y = cy - rx*sinR;
      const rotDegSvg = f2(-rot * 180 / Math.PI);
      const d = `M${f2(p0x)} ${f2(H - p0y)} A${f2(rx)} ${f2(ry)} ${rotDegSvg} 1 0 ${f2(p1x)} ${f2(H - p1y)} A${f2(rx)} ${f2(ry)} ${rotDegSvg} 1 0 ${f2(p0x)} ${f2(H - p0y)} Z`;
      const pts = [];
      const steps = Math.max(28, Math.min(128, Math.ceil(2 * Math.PI * Math.max(rx, ry) / 5.0)));
      for (let s = 0; s <= steps; s++) {
        const a = (s/steps)*Math.PI*2;
        const ca = Math.cos(a)*rx, sa = Math.sin(a)*ry;
        pts.push([f2(cx + ca*cosR - sa*sinR), f2(cy + ca*sinR + sa*cosR)]);
      }
      queueItem(layer, isSmoothCand, pts, d, curveColor);
    } else if (c7 === 3004 && len === 11) {
      const cx = toX(geo[off]), cy = toY(geo[off+1]);
      const rx = geo[off+2]*ndcToPx, ry = geo[off+3]*ndcToPx, rot = geo[off+4];
      const sx = toX(geo[off+5]), sy = toY(geo[off+6]);
      const ex = toX(geo[off+7]), ey = toY(geo[off+8]);
      const swYup = geo[off+9] ? 1 : 0, la = geo[off+10] ? 1 : 0;
      const rotDegSvg = f2(-rot * 180 / Math.PI);
      const d = `M${f2(sx)} ${f2(H - sy)} A${f2(rx)} ${f2(ry)} ${rotDegSvg} ${la} ${1 - swYup} ${f2(ex)} ${f2(H - ey)}`;
      queueItem(layer, isSmoothCand, sampleEllipseArc(cx, cy, rx, ry, rot, sx, sy, ex, ey, la === 1, swYup === 1), d, curveColor);
    } else if (c7 === 3009 && len >= 4) {
      const x0 = toX(geo[off]), y0 = toY(geo[off+1]);
      let d = `M${f2(x0)} ${f2(H - y0)}`;
      const pl = [[f2(x0), f2(y0)]];
      let k = 1;
      while (k + 2 < len) {
        const p0x = toX(geo[off+(k-1)*2]), p0y = toY(geo[off+(k-1)*2+1]);
        const c1x = toX(geo[off+k*2]), c1y = toY(geo[off+k*2+1]);
        const c2x = toX(geo[off+(k+1)*2]), c2y = toY(geo[off+(k+1)*2+1]);
        const p3x = toX(geo[off+(k+2)*2]), p3y = toY(geo[off+(k+2)*2+1]);
        d += ` C${f2(c1x)} ${f2(H - c1y)} ${f2(c2x)} ${f2(H - c2y)} ${f2(p3x)} ${f2(H - p3y)}`;
        const stepsC = Math.max(4, Math.min(20, Math.ceil(Math.hypot(p3x - p0x, p3y - p0y) / 6.0)));
        for (let s = 1; s <= stepsC; s++) {
          const t = s / stepsC, mt = 1 - t;
          pl.push([
            f2(mt*mt*mt*p0x + 3*mt*mt*t*c1x + 3*mt*t*t*c2x + t*t*t*p3x),
            f2(mt*mt*mt*p0y + 3*mt*mt*t*c1y + 3*mt*t*t*c2y + t*t*t*p3y)
          ]);
        }
        k += 3;
      }
      queueItem(layer, isSmoothCand, pl, d, curveColor);
    } else if (len >= 2) {
      const x0 = toX(geo[off]), y0 = toY(geo[off+1]);
      let d = `M${f2(x0)} ${f2(H - y0)}`;
      const pl = [[f2(x0), f2(y0)]];
      for (let k = 1; k < len; k++) {
        const x = toX(geo[off+k*2]), y = toY(geo[off+k*2+1]);
        d += ` L${f2(x)} ${f2(H - y)}`;
        pl.push([f2(x), f2(y)]);
      }
      queueItem(layer, isSmoothCand, pl, d, curveColor);
    }
  }

  const extMask = buildViewExteriorMask(viewMat, 1.0 / S, vd.cx, H - vd.cy, ndcToPx, visPolylines);
  const pushView = (lyr, dStr, pts, colVal) => {
    svgPaths[lyr].push({ d: dStr, col: colVal });
    edgeCount++;
    if (pts && pts.length >= 2) {
      preview[lyr].push(pts);
      vPreview[lyr].push(pts);
      vColors[lyr].push(colVal);
    }
  };
  for (const it of rawItems) {
    const col = it.curveColor || null;
    if (!extMask || it.rawLayer === "hidden" || !it.pts || it.pts.length < 2) {
      pushView(it.rawLayer, it.dStr, it.pts, col);
      continue;
    }
    const scale = extMask.scale;
    const dense = [it.pts[0]];
    for (let k = 0; k + 1 < it.pts.length; k++) {
      const a = it.pts[k], b = it.pts[k + 1];
      const dx = b[0] - a[0], dy = b[1] - a[1];
      const segCells = Math.hypot(dx, dy) * scale;
      const nSub = segCells > 7.5 ? Math.min(256, Math.ceil(segCells / 5.0)) : 1;
      for (let s = 1; s <= nSub; s++) {
        const t = s / nSub;
        dense.push([f2(a[0] + dx * t), f2(a[1] + dy * t)]);
      }
    }
    const nSeg = dense.length - 1;
    const flags = new Uint8Array(nSeg);
    let extCount = 0;
    for (let k = 0; k < nSeg; k++) {
      if (extMask.isSegExterior(dense[k][0], dense[k][1], dense[k + 1][0], dense[k + 1][1])) {
        flags[k] = 1;
        extCount++;
      }
    }
    const innerLayer = it.isSmoothCand ? "smooth" : "sharp";
    if (extCount === nSeg) {
      pushView("silhouette", it.dStr, it.pts, null);
    } else if (extCount === 0) {
      pushView(innerLayer, it.dStr, it.pts, col);
    } else {
      let runStart = 0;
      while (runStart < nSeg) {
        const fv = flags[runStart];
        let runEnd = runStart + 1;
        while (runEnd < nSeg && flags[runEnd] === fv) runEnd++;
        const subPts = collapseCollinearPts(dense.slice(runStart, runEnd + 1));
        if (subPts.length >= 2) {
          let subD = `M${f2(subPts[0][0])} ${f2(H - subPts[0][1])}`;
          for (let j = 1; j < subPts.length; j++) subD += ` L${f2(subPts[j][0])} ${f2(H - subPts[j][1])}`;
          const lyr = fv ? "silhouette" : innerLayer;
          pushView(lyr, subD, subPts, fv ? null : col);
        }
        runStart = runEnd;
      }
    }
  }
  viewResults.push({ name: vd.groupId, layers: vPreview, colors: vColors });
}

const esc = (s) => String(s).replace(/&/g,"&amp;").replace(/</g,"&lt;").replace(/>/g,"&gt;");
const dimStr = `${(sizeX*1000).toFixed(1)} x ${(sizeY*1000).toFixed(1)} x ${(sizeZ*1000).toFixed(1)} MM`;
const projLabel = CONFIG.isAnsi ? "THIRD ANGLE (ANSI)" : "FIRST ANGLE (ISO)";

const frameLines = [];
// 00_Sheet_Frame: ISO / ANSI Background Sheet Border, Zone Ticks, Title Block, Projection Symbol & View Labels
frameLines.push(`  <g id="00_Sheet_Frame" font-family="Segoe UI, Arial, sans-serif">`);
frameLines.push(`    <rect x="2" y="2" width="${W-4}" height="${H-4}" fill="none" stroke="#CBD5E1" stroke-width="1"/>`);
frameLines.push(`    <rect x="${f2(innerL)}" y="${f2(innerT)}" width="${f2(innerW)}" height="${f2(innerH)}" fill="none" stroke="#0F172A" stroke-width="2.2"/>`);

// Zone reference grid ticks (1-6 horizontal, A-D vertical)
const cols = 6, rows = 4;
for (let c = 1; c < cols; c++) {
  const x = innerL + innerW * (c / cols);
  frameLines.push(`    <line x1="${f2(x)}" y1="${f2(innerT)}" x2="${f2(x)}" y2="${f2(innerT - 12)}" stroke="#64748B" stroke-width="1"/>`);
  frameLines.push(`    <line x1="${f2(x)}" y1="${f2(innerB)}" x2="${f2(x)}" y2="${f2(innerB + 12)}" stroke="#64748B" stroke-width="1"/>`);
}
for (let c = 0; c < cols; c++) {
  const x = innerL + innerW * ((c + 0.5) / cols);
  frameLines.push(`    <text x="${f2(x)}" y="${f2(innerT - 10)}" font-size="11" fill="#475569" text-anchor="middle">${c+1}</text>`);
  frameLines.push(`    <text x="${f2(x)}" y="${f2(innerB + 18)}" font-size="11" fill="#475569" text-anchor="middle">${c+1}</text>`);
}
const rowChars = ["A", "B", "C", "D"];
for (let r = 1; r < rows; r++) {
  const y = innerT + innerH * (r / rows);
  frameLines.push(`    <line x1="${f2(innerL)}" y1="${f2(y)}" x2="${f2(innerL - 12)}" y2="${f2(y)}" stroke="#64748B" stroke-width="1"/>`);
  frameLines.push(`    <line x1="${f2(innerR)}" y1="${f2(y)}" x2="${f2(innerR + 12)}" y2="${f2(y)}" stroke="#64748B" stroke-width="1"/>`);
}
for (let r = 0; r < rows; r++) {
  const y = innerT + innerH * ((r + 0.5) / rows) + 4;
  frameLines.push(`    <text x="${f2(innerL - 18)}" y="${f2(y)}" font-size="11" fill="#475569" text-anchor="middle">${rowChars[r]}</text>`);
  frameLines.push(`    <text x="${f2(innerR + 16)}" y="${f2(y)}" font-size="11" fill="#475569" text-anchor="middle">${rowChars[r]}</text>`);
}

// Subtle view quadrant crosshairs & view labels
for (const vd of viewDefs) {
  frameLines.push(`    <text x="${f2(vd.cx)}" y="${f2(vd.cy + qH*0.44)}" font-size="13" font-weight="600" fill="#334155" text-anchor="middle" letter-spacing="1">${vd.label} (${scaleText})</text>`);
}

// ISO / ANSI Title Block (bottom-right)
const tbX = innerR - tbW, tbY = innerB - tbH;
frameLines.push(`    <rect x="${f2(tbX)}" y="${f2(tbY)}" width="${f2(tbW)}" height="${f2(tbH)}" fill="#F8FAFC" stroke="#0F172A" stroke-width="2"/>`);
frameLines.push(`    <line x1="${f2(tbX)}" y1="${f2(tbY + tbH*0.45)}" x2="${f2(innerR)}" y2="${f2(tbY + tbH*0.45)}" stroke="#0F172A" stroke-width="1.2"/>`);
frameLines.push(`    <line x1="${f2(tbX)}" y1="${f2(tbY + tbH*0.74)}" x2="${f2(innerR)}" y2="${f2(tbY + tbH*0.74)}" stroke="#0F172A" stroke-width="1"/>`);
frameLines.push(`    <line x1="${f2(tbX + tbW*0.36)}" y1="${f2(tbY + tbH*0.45)}" x2="${f2(tbX + tbW*0.36)}" y2="${f2(tbY + tbH*0.74)}" stroke="#0F172A" stroke-width="1"/>`);
frameLines.push(`    <line x1="${f2(tbX + tbW*0.68)}" y1="${f2(tbY + tbH*0.45)}" x2="${f2(tbX + tbW*0.68)}" y2="${f2(innerB)}" stroke="#0F172A" stroke-width="1"/>`);

frameLines.push(`    <text x="${f2(tbX + 14)}" y="${f2(tbY + 20)}" font-size="10" fill="#64748B">TITLE / PART</text>`);
frameLines.push(`    <text x="${f2(tbX + 14)}" y="${f2(tbY + 46)}" font-size="18" font-weight="700" fill="#0F172A">${esc(CONFIG.docTitle)}</text>`);
frameLines.push(`    <text x="${f2(innerR - 14)}" y="${f2(tbY + 44)}" font-size="12" font-weight="600" fill="#334155" text-anchor="end">${CONFIG.sheetLabel}</text>`);

frameLines.push(`    <text x="${f2(tbX + 14)}" y="${f2(tbY + tbH*0.45 + 16)}" font-size="9" fill="#64748B">PROJECTION</text>`);
frameLines.push(`    <text x="${f2(tbX + 14)}" y="${f2(tbY + tbH*0.45 + 34)}" font-size="11" font-weight="600" fill="#0F172A">${projLabel}</text>`);

frameLines.push(`    <text x="${f2(tbX + tbW*0.36 + 12)}" y="${f2(tbY + tbH*0.45 + 16)}" font-size="9" fill="#64748B">SCALE</text>`);
frameLines.push(`    <text x="${f2(tbX + tbW*0.36 + 12)}" y="${f2(tbY + tbH*0.45 + 34)}" font-size="13" font-weight="700" fill="#0F172A">${scaleText}</text>`);

frameLines.push(`    <text x="${f2(tbX + tbW*0.68 + 12)}" y="${f2(tbY + tbH*0.45 + 16)}" font-size="9" fill="#64748B">UNITS / BODIES</text>`);
frameLines.push(`    <text x="${f2(tbX + tbW*0.68 + 12)}" y="${f2(tbY + tbH*0.45 + 34)}" font-size="11" font-weight="600" fill="#0F172A">MM · ${bodyIds.length} BODIES</text>`);

frameLines.push(`    <text x="${f2(tbX + 14)}" y="${f2(tbY + tbH*0.74 + 26)}" font-size="11" fill="#334155">BBOX: ${dimStr}</text>`);
frameLines.push(`    <text x="${f2(tbX + tbW*0.68 + 12)}" y="${f2(tbY + tbH*0.74 + 26)}" font-size="10" fill="#64748B">PLASTILINE · PARASOLID</text>`);
frameLines.push(`  </g>`);
const frameSvg = frameLines.join("\n");

const lines = [];
lines.push(`<!-- PLASTILINE_NATIVE_HLR --><!-- PLASTILINE_OUTER_V2 -->`);
lines.push(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}" width="${W}" height="${H}">`);
lines.push(`  <rect id="Canvas_Background" x="0" y="0" width="${W}" height="${H}" fill="#FFFFFF"/>`);
lines.push(frameSvg);

const colSil    = "#09090B";
const colInner  = "#18181B";
const colHid    = "#9CA3AF";
const innerStrokeW = CONFIG.style.visibleStroke;

const emitGroup = (id, arr, stroke, width, dash, allowCol) => {
  if (!arr.length || width <= 0) return;
  const dashAttr = dash ? ` stroke-dasharray="${dash}"` : "";
  lines.push(`  <g id="${id}" fill="none" stroke="${stroke}" stroke-width="${width.toFixed(2)}" stroke-linecap="round" stroke-linejoin="round"${dashAttr}>`);
  for (const entry of arr) {
    const d = typeof entry === "string" ? entry : entry.d;
    const pcol = allowCol && entry && entry.col ? ` data-pcol="${entry.col}"` : "";
    lines.push(`    <path d="${d}"${pcol}/>`);
  }
  lines.push(`  </g>`);
};

emitGroup("01_Silhouette", svgPaths.silhouette, colSil, CONFIG.style.silhouetteStroke, null, false);
emitGroup("04_Hidden_Dashed", svgPaths.hidden, colHid, CONFIG.hidden.strokeWidth, `${CONFIG.hidden.dashLength.toFixed(1)} ${CONFIG.hidden.dashGap.toFixed(1)}`, true);
emitGroup("03_Smooth_Tangent", svgPaths.smooth, colInner, innerStrokeW, null, true);
emitGroup("02_Sharp_Edges", svgPaths.sharp, colInner, innerStrokeW, null, true);

lines.push(`</svg>`);

return {
  meta: {
    bodyCount: bodyIds.length,
    edgeCount,
    selectionMode,
    bboxMm: [+(sizeX*1000).toFixed(2), +(sizeY*1000).toFixed(2), +(sizeZ*1000).toFixed(2)],
  },
  svg: lines.join("\n"),
  frameSvg,
  subViews: viewResults,
  preview,
};
"##;

const EXTRACT_SCRIPT_BODY: &str = r#"
// Helper: check effective visibility including BOTH isHidden & isVisible flags up the ancestor group chain
function isEffectivelyHidden(ref) {
  let cur = ref;
  while (cur !== undefined && cur !== null) {
    if (scene.isHidden(cur)) return true;
    if (typeof scene.isVisible === "function" && !scene.isVisible(cur)) return true;
    cur = scene.parent(cur);
  }
  return false;
}

// Helper: collect all visible solid/sheet bodies inside a group recursively
function collectGroupBodies(groupKey, outSet) {
  const solidSheetSet = new Set([...scene.solids, ...scene.sheets]);
  const stack = [groupKey];
  while (stack.length > 0) {
    const gk = stack.pop();
    const kids = scene.children(gk) || [];
    for (const k of kids) {
      if (typeof k === "number") {
        if (solidSheetSet.has(k) && !isEffectivelyHidden(k)) outSet.add(k);
      } else if (typeof k === "string" && scene.groups.includes(k)) {
        if (!isEffectivelyHidden(k)) stack.push(k);
      }
    }
  }
}

function getCameraBasis(viewName) {
  let dir, upHint;
  if (CONFIG.currentCamera && CONFIG.currentCamera.direction) {
    const d = CONFIG.currentCamera.direction;
    const u = CONFIG.currentCamera.up || [0, 0, 1];
    dir = vec3(d[0], d[1], d[2]).normalize();
    upHint = vec3(u[0], u[1], u[2]).normalize();
  } else {
    dir = vec3(1, -1, 0.85).normalize(); upHint = vec3(0, 0, 1);
  }
  const right = vec3().crossVectors(upHint, dir).normalize();
  const up = vec3().crossVectors(dir, right).normalize();
  return { dir, right, up };
}

// 1. Resolve target bodies: if anything is selected, extract ONLY visible selected; else ALL visible bodies
const selectedSet = new Set();
for (const id of [...selection.solids, ...selection.sheets]) {
  if (!isEffectivelyHidden(id)) selectedSet.add(id);
}
for (const gk of (selection.groups || [])) collectGroupBodies(gk, selectedSet);
const subSel = [...(selection.faces || []), ...(selection.edges || []), ...(selection.vertices || [])];
if (subSel.length > 0) {
  try {
    const owners = find.bodies(subSel).bodies || [];
    for (const b of owners) {
      if (!isEffectivelyHidden(b)) selectedSet.add(b);
    }
  } catch (_) {}
}

let bodyIds = Array.from(selectedSet);
const selectionMode = bodyIds.length > 0 ? "selected" : "all";
if (bodyIds.length === 0) {
  bodyIds = [...scene.solids, ...scene.sheets].filter(id => !isEffectivelyHidden(id));
}
if (bodyIds.length === 0) {
  return { error: "NO_BODIES", message: "当前 Plasticity 场景中没有可见的实体或曲面。" };
}

// 2. Viewport frustum culling (following Plasticity Export Hidden Line: do NOT render bodies outside viewport!)
const vpClip = CONFIG.viewportClip && CONFIG.viewportClip.enabled ? CONFIG.viewportClip : null;
const rawBoxes = ev.boxes(bodyIds).bboxes;
if (vpClip) {
  const { right, up } = getCameraBasis("current");
  const tx = vpClip.target[0], ty = vpClip.target[1], tz = vpClip.target[2];
  const halfW = vpClip.halfW, halfH = vpClip.halfH;
  const inView = [];
  for (let i = 0; i < bodyIds.length; i++) {
    const x0 = rawBoxes[i * 6], y0 = rawBoxes[i * 6 + 1], z0 = rawBoxes[i * 6 + 2];
    const x1 = rawBoxes[i * 6 + 3], y1 = rawBoxes[i * 6 + 4], z1 = rawBoxes[i * 6 + 5];
    let bMinX = Infinity, bMaxX = -Infinity, bMinY = Infinity, bMaxY = -Infinity;
    for (let xi = 0; xi < 2; xi++) {
      const px3 = xi === 0 ? x0 : x1;
      for (let yi = 0; yi < 2; yi++) {
        const py3 = yi === 0 ? y0 : y1;
        for (let zi = 0; zi < 2; zi++) {
          const pz3 = zi === 0 ? z0 : z1;
          const dx = px3 - tx, dy = py3 - ty, dz = pz3 - tz;
          const u = dx * right.x + dy * right.y + dz * right.z;
          const v = dx * up.x + dy * up.y + dz * up.z;
          if (u < bMinX) bMinX = u; if (u > bMaxX) bMaxX = u;
          if (v < bMinY) bMinY = v; if (v > bMaxY) bMaxY = v;
        }
      }
    }
    if (bMaxX >= -halfW && bMinX <= halfW && bMaxY >= -halfH && bMinY <= halfH) {
      inView.push(bodyIds[i]);
    }
  }
  bodyIds = inView;
  if (bodyIds.length === 0) {
    return { error: "NO_BODIES_IN_VIEW", message: "当前 Plasticity 视窗范围内没有可见物体。" };
  }
}

const bb = ev.boxes(bodyIds).bboxes;
let minX = Infinity, minY = Infinity, minZ = Infinity;
let maxX = -Infinity, maxY = -Infinity, maxZ = -Infinity;
for (let i = 0; i < bb.length; i += 6) {
  if (bb[i] < minX) minX = bb[i];
  if (bb[i + 1] < minY) minY = bb[i + 1];
  if (bb[i + 2] < minZ) minZ = bb[i + 2];
  if (bb[i + 3] > maxX) maxX = bb[i + 3];
  if (bb[i + 4] > maxY) maxY = bb[i + 4];
  if (bb[i + 5] > maxZ) maxZ = bb[i + 5];
}
const cx = vpClip ? vpClip.target[0] : (minX + maxX) * 0.5;
const cy = vpClip ? vpClip.target[1] : (minY + maxY) * 0.5;
const cz = vpClip ? vpClip.target[2] : (minZ + maxZ) * 0.5;
const sizeX = maxX - minX, sizeY = maxY - minY, sizeZ = maxZ - minZ;
const diag = Math.hypot(sizeX, sizeY, sizeZ) || 0.1;

let chordTol = Math.max(0.00001, Math.min(0.001, CONFIG.chordTolerance ?? 0.00005));
let chordAngle = Math.max(0.035, Math.min(0.18, CONFIG.chordAngle ?? (4.0 * Math.PI / 180)));
if (bodyIds.length > 15) {
  const vpScaleTol = vpClip ? Math.max(0.00006, vpClip.halfH * 0.0012) : 0.00008;
  chordTol = Math.max(chordTol, vpScaleTol);
  chordAngle = Math.max(chordAngle, 6.0 * Math.PI / 180);
}

const ff = render.facetFaces(bodyIds, {
  curveChordTolerance: chordTol,
  curveChordAngle: chordAngle,
  surfacePlaneTolerance: chordTol,
  surfacePlaneAngle: chordAngle,
});

const fPos = ff.faces.positions;
const fNorm = ff.faces.normals;
const rawIdx = ff.faces.indices;
const ffIdxOffsets = ff.faces.indexOffsets || [0, rawIdx.length];
const ffPosOffsets = ff.faces.positionOffsets || [0, fPos.length];
const ffFaceOffsets = ff.faces.offsets || [0, ff.faces.ids.length];
const ffGroups = ff.faces.groups;
const ffIds = ff.faces.ids;
const numBodiesF = Math.max(1, ffIdxOffsets.length - 1);

// Rebase per-body triangle indices into global indices & map each triangle -> owning B-Rep faceId
const fIdx = new Uint32Array(rawIdx.length);
const triCount = (rawIdx.length / 3) | 0;
const triFaceId = new Int32Array(triCount);
for (let b = 0; b < numBodiesF; b++) {
  const iStart = ffIdxOffsets[b];
  const iEnd = ffIdxOffsets[b + 1];
  const vBase = (ffPosOffsets[b] || 0) / 3;
  for (let k = iStart; k < iEnd; k++) fIdx[k] = rawIdx[k] + vBase;

  const fStart = ffFaceOffsets[b];
  const fEnd = ffFaceOffsets[b + 1];
  for (let f = fStart; f < fEnd; f++) {
    const faceId = ffIds[f];
    const gStart = iStart + ffGroups[f * 2];
    const gCount = ffGroups[f * 2 + 1];
    const t0 = (gStart / 3) | 0;
    const t1 = ((gStart + gCount) / 3) | 0;
    for (let t = t0; t < t1; t++) triFaceId[t] = faceId;
  }
}
const bvh = makeBvh(fIdx, fPos);

// Spatial lookup: (faceId, quantized 3D position) -> exact Parasolid analytic normal
const qPosScale = 2e4;
const posKey = (x, y, z) =>
  `${Math.round(x * qPosScale)},${Math.round(y * qPosScale)},${Math.round(z * qPosScale)}`;
const vertNormByFace = new Map();
if (fNorm && fNorm.length === fPos.length) {
  for (let b = 0; b < numBodiesF; b++) {
    const iStart = ffIdxOffsets[b];
    const fStart = ffFaceOffsets[b];
    const fEnd = ffFaceOffsets[b + 1];
    for (let f = fStart; f < fEnd; f++) {
      const faceId = ffIds[f];
      const gStart = iStart + ffGroups[f * 2];
      const gEnd = gStart + ffGroups[f * 2 + 1];
      for (let k = gStart; k < gEnd; k++) {
        const vi = fIdx[k];
        const p3 = vi * 3;
        const pk = `${faceId}|${posKey(fPos[p3], fPos[p3 + 1], fPos[p3 + 2])}`;
        if (!vertNormByFace.has(pk)) {
          vertNormByFace.set(pk, [fNorm[p3], fNorm[p3 + 1], fNorm[p3 + 2]]);
        }
      }
    }
  }
}

// Extract B-Rep edges from ff.edges (guaranteed exact vertex alignment with ff.faces!)
const ffe = ff.edges;
const edgeIds = Array.from(ffe.ids || []);
const convRes = edgeIds.length > 0 ? ev.edgesConvexities(edgeIds) : { convexities: [] };
const convArr = convRes.convexities || [];
const SMOOTH_SET = new Set([
  enums.EdgeConvexity.SmoothFlat,
  enums.EdgeConvexity.SmoothConvex,
  enums.EdgeConvexity.SmoothConcave,
  enums.EdgeConvexity.SmoothInflection,
  enums.EdgeConvexity.SmoothVariable,
]);

const edgeFacesRes = edgeIds.length > 0 ? find.faces(edgeIds) : { faces: [], offsets: [0] };
const efFaces = edgeFacesRes.faces || [];
const efOffsets = edgeFacesRes.offsets || [0];

const brepEdges = [];
const eGroups = ffe.groups;
const ePos = ffe.positions;
const eEdgeOffsets = ffe.offsets || [0, edgeIds.length];
const ePosOffsets = ffe.positionOffsets || [0, ePos.length];
const numBodiesE = Math.max(1, eEdgeOffsets.length - 1);
for (let b = 0; b < numBodiesE; b++) {
  const eStart = eEdgeOffsets[b];
  const eEnd = eEdgeOffsets[b + 1];
  const pBase = ePosOffsets[b] || 0;
  for (let i = eStart; i < eEnd; i++) {
    const start = pBase + eGroups[i * 2];
    const count = eGroups[i * 2 + 1];
    if (!count || count < 6) continue;
    const pts = [];
    for (let k = start; k < start + count; k += 3) {
      pts.push([ePos[k], ePos[k + 1], ePos[k + 2]]);
    }
    const f0 = efOffsets[i] ?? 0;
    const f1 = efOffsets[i + 1] ?? f0;
    const ownFaces = [];
    for (let fi = f0; fi < f1; fi++) ownFaces.push(efFaces[fi]);
    brepEdges.push({ id: edgeIds[i], isSmooth: SMOOTH_SET.has(convArr[i]), ownFaces, pts });
  }
}

// Liang-Barsky exact 2D viewport clipping against [-halfW, halfW] x [-halfH, halfH]
function clipSeg2D(u0, v0, u1, v1, halfW, halfH) {
  let t0 = 0.0, t1 = 1.0;
  const du = u1 - u0, dv = v1 - v0;
  const p = [-du, du, -dv, dv];
  const q = [u0 + halfW, halfW - u0, v0 + halfH, halfH - v0];
  for (let i = 0; i < 4; i++) {
    if (Math.abs(p[i]) < 1e-12) {
      if (q[i] < 0) return null;
    } else {
      const r = q[i] / p[i];
      if (p[i] < 0) {
        if (r > t1) return null;
        if (r > t0) t0 = r;
      } else {
        if (r < t0) return null;
        if (r < t1) t1 = r;
      }
    }
  }
  if (t1 - t0 < 1e-7) return null;
  return [t0, t1];
}

const normalPush = Math.max(chordTol * 3.0, diag * 0.0005);
const dirPush = Math.max(chordTol * 2.0, diag * 0.0004);
const localSelfTol = Math.max(chordTol * 24.0, diag * 0.006);
const otherMinDist = Math.max(chordTol * 1.5, diag * 0.00025);
const stepLen = Math.max(diag * (CONFIG.subdivStepRatio ?? 0.006), 0.0004);
const maxSub = bodyIds.length > 15 ? 24 : 48;

function extractView(viewName) {
  const { dir, right, up } = getCameraBasis(viewName);
  const dxV = dir.x, dyV = dir.y, dzV = dir.z;
  const proj = (x, y, z) => {
    const dx = x - cx, dy = y - cy, dz = z - cz;
    return [dx * right.x + dy * right.y + dz * right.z, dx * up.x + dy * up.y + dz * up.z];
  };

  const cands = [];
  const pushClipped = (kind, x0, y0, z0, x1, y1, z1, fA, fB, nx, ny, nz, backFacing) => {
    let p0 = proj(x0, y0, z0);
    let p1 = proj(x1, y1, z1);
    let cx0 = x0, cy0 = y0, cz0 = z0, cx1 = x1, cy1 = y1, cz1 = z1;
    if (vpClip) {
      const cl = clipSeg2D(p0[0], p0[1], p1[0], p1[1], vpClip.halfW, vpClip.halfH);
      if (!cl) return; // Completely outside viewport -> DO NOT raycast or render!
      const [ta, tb] = cl;
      if (ta > 1e-6 || tb < 1.0 - 1e-6) {
        cx0 = x0 + (x1 - x0) * ta; cy0 = y0 + (y1 - y0) * ta; cz0 = z0 + (z1 - z0) * ta;
        cx1 = x0 + (x1 - x0) * tb; cy1 = y0 + (y1 - y0) * tb; cz1 = z0 + (z1 - z0) * tb;
        p0 = [p0[0] + (p1[0] - p0[0]) * ta, p0[1] + (p1[1] - p0[1]) * ta];
        p1 = [p0[0] + (p1[0] - p0[0]) * (tb - ta) / Math.max(1e-9, 1.0 - ta), p0[1] + (p1[1] - p0[1]) * (tb - ta) / Math.max(1e-9, 1.0 - ta)];
        // Exact recompute of p1 from clipped 3D endpoints for zero drift
        p1 = proj(cx1, cy1, cz1);
      }
    }
    if (Math.hypot(p1[0] - p0[0], p1[1] - p0[1]) < 1e-6) return;
    cands.push({
      kind,
      x0: cx0, y0: cy0, z0: cz0,
      x1: cx1, y1: cy1, z1: cz1,
      u0: +p0[0].toFixed(6), v0: +p0[1].toFixed(6),
      u1: +p1[0].toFixed(6), v1: +p1[1].toFixed(6),
      fA, fB, nx, ny, nz, backFacing
    });
  };
  const wantSil = CONFIG.includeSilhouette !== false;
  const wantSmooth = CONFIG.includeSmooth !== false;
  const wantHidden = CONFIG.includeHidden !== false;

  // A. Exact Analytic-Normal Marching-Triangles Silhouettes (dot(vNormal, dir) == 0 inside curved faces)
  if (wantSil && fNorm && fNorm.length === fPos.length) {
    for (let t = 0; t < triCount; t++) {
      const k = t * 3;
      const i0 = fIdx[k], i1 = fIdx[k + 1], i2 = fIdx[k + 2];
      const n0 = i0 * 3, n1 = i1 * 3, n2 = i2 * 3;
      let s0 = fNorm[n0] * dxV + fNorm[n0 + 1] * dyV + fNorm[n0 + 2] * dzV;
      let s1 = fNorm[n1] * dxV + fNorm[n1 + 1] * dyV + fNorm[n1 + 2] * dzV;
      let s2 = fNorm[n2] * dxV + fNorm[n2 + 1] * dyV + fNorm[n2 + 2] * dzV;
      if (Math.abs(s0) < 1e-7) s0 = 1e-7;
      if (Math.abs(s1) < 1e-7) s1 = 1e-7;
      if (Math.abs(s2) < 1e-7) s2 = 1e-7;
      const p0 = s0 > 0, p1 = s1 > 0, p2 = s2 > 0;
      if (p0 === p1 && p1 === p2) continue;

      let ia, ib, ic, sa, sb, sc;
      if (p0 !== p1 && p0 !== p2) { ia = i0; ib = i1; ic = i2; sa = s0; sb = s1; sc = s2; }
      else if (p1 !== p0 && p1 !== p2) { ia = i1; ib = i0; ic = i2; sa = s1; sb = s0; sc = s2; }
      else { ia = i2; ib = i0; ic = i1; sa = s2; sb = s0; sc = s1; }

      const tab = sa / (sa - sb);
      const tac = sa / (sa - sc);
      const pa = ia * 3, pb = ib * 3, pc = ic * 3;
      const x0 = fPos[pa] + (fPos[pb] - fPos[pa]) * tab;
      const y0 = fPos[pa + 1] + (fPos[pb + 1] - fPos[pa + 1]) * tab;
      const z0 = fPos[pa + 2] + (fPos[pb + 2] - fPos[pa + 2]) * tab;
      const x1 = fPos[pa] + (fPos[pc] - fPos[pa]) * tac;
      const y1 = fPos[pa + 1] + (fPos[pc + 1] - fPos[pa + 1]) * tac;
      const z1 = fPos[pa + 2] + (fPos[pc + 2] - fPos[pa + 2]) * tac;
      if (Math.hypot(x1 - x0, y1 - y0, z1 - z0) < 1e-7) continue;

      let nx = (fNorm[pa] + (fNorm[pb] - fNorm[pa]) * tab) + (fNorm[pa] + (fNorm[pc] - fNorm[pa]) * tac);
      let ny = (fNorm[pa + 1] + (fNorm[pb + 1] - fNorm[pa + 1]) * tab) + (fNorm[pa + 1] + (fNorm[pc + 1] - fNorm[pa + 1]) * tac);
      let nz = (fNorm[pa + 2] + (fNorm[pb + 2] - fNorm[pa + 2]) * tab) + (fNorm[pa + 2] + (fNorm[pc + 2] - fNorm[pa + 2]) * tac);
      const nl = Math.hypot(nx, ny, nz) || 1.0;
      nx /= nl; ny /= nl; nz /= nl;

      pushClipped(0, x0, y0, z0, x1, y1, z1, triFaceId[t], -1, nx, ny, nz, false);
    }
  }

  // B. B-Rep Edges (exact per-segment silhouette/sharp/smooth classification + outward normal push)
  for (const edge of brepEdges) {
    if (edge.isSmooth && !wantSmooth) continue;
    const pts = edge.pts;
    const fA = edge.ownFaces[0] ?? -1;
    const fB = edge.ownFaces[1] ?? -1;

    for (let i = 0; i < pts.length - 1; i++) {
      const a = pts[i], b = pts[i + 1];
      const segLen = Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
      if (segLen < 1e-7) continue;

      const nA0 = fA >= 0 ? vertNormByFace.get(`${fA}|${posKey(a[0], a[1], a[2])}`) : null;
      const nA1 = fA >= 0 ? vertNormByFace.get(`${fA}|${posKey(b[0], b[1], b[2])}`) : null;
      const nB0 = fB >= 0 ? vertNormByFace.get(`${fB}|${posKey(a[0], a[1], a[2])}`) : null;
      const nB1 = fB >= 0 ? vertNormByFace.get(`${fB}|${posKey(b[0], b[1], b[2])}`) : null;

      let nAx = 0, nAy = 0, nAz = 0, hasA = false;
      if (nA0 && nA1) { nAx = (nA0[0]+nA1[0])*0.5; nAy = (nA0[1]+nA1[1])*0.5; nAz = (nA0[2]+nA1[2])*0.5; hasA = true; }
      else if (nA0) { nAx = nA0[0]; nAy = nA0[1]; nAz = nA0[2]; hasA = true; }
      else if (nA1) { nAx = nA1[0]; nAy = nA1[1]; nAz = nA1[2]; hasA = true; }

      let nBx = 0, nBy = 0, nBz = 0, hasB = false;
      if (nB0 && nB1) { nBx = (nB0[0]+nB1[0])*0.5; nBy = (nB0[1]+nB1[1])*0.5; nBz = (nB0[2]+nB1[2])*0.5; hasB = true; }
      else if (nB0) { nBx = nB0[0]; nBy = nB0[1]; nBz = nB0[2]; hasB = true; }
      else if (nB1) { nBx = nB1[0]; nBy = nB1[1]; nBz = nB1[2]; hasB = true; }

      let kind = edge.isSmooth ? 2 : 1;
      let backFacing = false;
      let nx = 0, ny = 0, nz = 0;

      if (hasA && hasB) {
        const dA = nAx * dxV + nAy * dyV + nAz * dzV;
        const dB = nBx * dxV + nBy * dyV + nBz * dzV;
        if (dA < -1e-4 && dB < -1e-4) {
          backFacing = true;
        } else if (!edge.isSmooth && wantSil && ((dA > 1e-4 && dB < -1e-4) || (dA < -1e-4 && dB > 1e-4))) {
          kind = 0;
        }
        nx = nAx + nBx; ny = nAy + nBy; nz = nAz + nBz;
        const nl = Math.hypot(nx, ny, nz);
        if (nl > 1e-5) { nx /= nl; ny /= nl; nz /= nl; }
        else { nx = 0; ny = 0; nz = 0; }
      } else if (hasA) {
        if (!edge.isSmooth && wantSil) kind = 0;
        const nl = Math.hypot(nAx, nAy, nAz) || 1;
        nx = nAx / nl; ny = nAy / nl; nz = nAz / nl;
      }

      if (backFacing && (edge.isSmooth || !wantHidden)) continue;

      const nSub = Math.max(1, Math.min(maxSub, Math.ceil(segLen / stepLen)));
      for (let s = 0; s < nSub; s++) {
        const t0 = s / nSub, t1 = (s + 1) / nSub;
        pushClipped(
          kind,
          a[0] + (b[0] - a[0]) * t0,
          a[1] + (b[1] - a[1]) * t0,
          a[2] + (b[2] - a[2]) * t0,
          a[0] + (b[0] - a[0]) * t1,
          a[1] + (b[1] - a[1]) * t1,
          a[2] + (b[2] - a[2]) * t1,
          fA, fB, nx, ny, nz, backFacing
        );
      }
    }
  }

  // Batch-raycast all non-backfacing candidates in ONE C++ BVH call
  const rayIndices = [];
  for (let i = 0; i < cands.length; i++) {
    if (!cands[i].backFacing) rayIndices.push(i);
  }
  const origins = new Float64Array(rayIndices.length * 3);
  for (let r = 0; r < rayIndices.length; r++) {
    const c = cands[rayIndices[r]];
    const mx = (c.x0 + c.x1) * 0.5;
    const my = (c.y0 + c.y1) * 0.5;
    const mz = (c.z0 + c.z1) * 0.5;
    origins[r * 3]     = mx + c.nx * normalPush + dxV * dirPush;
    origins[r * 3 + 1] = my + c.ny * normalPush + dyV * dirPush;
    origins[r * 3 + 2] = mz + c.nz * normalPush + dzV * dirPush;
  }
  const rayDir = new Float64Array([dxV, dyV, dzV]);
  const hits = rayIndices.length > 0 ? bvh.rayIntersections(origins, rayDir) : { offsets: [0], distances: [], triangleIndices: [] };
  const hOff = hits.offsets;
  const hDist = hits.distances;
  const hTri = hits.triangleIndices;

  const isOccluded = new Uint8Array(cands.length);
  for (let i = 0; i < cands.length; i++) {
    if (cands[i].backFacing) isOccluded[i] = 1;
  }
  for (let r = 0; r < rayIndices.length; r++) {
    const ci = rayIndices[r];
    const c = cands[ci];
    const hs = hOff[r];
    const he = hOff[r + 1];
    let occ = 0;
    for (let h = hs; h < he; h++) {
      const d = hDist[h];
      const hitFace = triFaceId[hTri[h]];
      if (hitFace === c.fA || hitFace === c.fB) {
        if (d > localSelfTol) { occ = 1; break; }
      } else {
        if (d > otherMinDist) { occ = 1; break; }
      }
    }
    isOccluded[ci] = occ;
  }

  // Merge consecutive collinear segments right in JS to shrink JSON payload 5x-8x on large assemblies
  const colTol = Math.max((vpClip ? vpClip.halfH * 2.0 : diag) * 1.5e-5, 1e-6);
  const pushMerged = (arr, u0, v0, u1, v1) => {
    const n = arr.length;
    if (n > 0) {
      const prev = arr[n - 1];
      if (Math.hypot(prev[2] - u0, prev[3] - v0) <= colTol) {
        const ax = prev[2] - prev[0], ay = prev[3] - prev[1];
        const bx = u1 - prev[0], by = v1 - prev[1];
        const bl = Math.hypot(bx, by);
        if (bl > 1e-9 && Math.abs(ax * by - ay * bx) / bl <= colTol) {
          prev[2] = u1;
          prev[3] = v1;
          return;
        }
      }
    }
    arr.push([u0, v0, u1, v1]);
  };

  const silhouette = [], sharp = [], smooth = [], hidden = [];
  for (let i = 0; i < cands.length; i++) {
    const c = cands[i];
    const occ = isOccluded[i] !== 0;
    if (occ && (c.kind === 2 || !wantHidden || (c.kind === 0 && c.fB < 0))) continue;
    if (occ) pushMerged(hidden, c.u0, c.v0, c.u1, c.v1);
    else if (c.kind === 0) pushMerged(silhouette, c.u0, c.v0, c.u1, c.v1);
    else if (c.kind === 1) pushMerged(sharp, c.u0, c.v0, c.u1, c.v1);
    else pushMerged(smooth, c.u0, c.v0, c.u1, c.v1);
  }
  return { view: viewName, silhouette, sharp, smooth, hidden };
}

return {
  meta: {
    bodyCount: bodyIds.length,
    edgeCount: edgeIds.length,
    selectionMode,
    bboxMm: [+(sizeX * 1000).toFixed(2), +(sizeY * 1000).toFixed(2), +(sizeZ * 1000).toFixed(2)]
  },
  views: CONFIG.views.map(extractView)
};
"#;
