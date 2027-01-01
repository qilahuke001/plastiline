use crate::lineart::{LayerVisibility, LineLayers, Pt2};
use std::collections::HashSet;
use std::f64::consts::PI;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum LayerKind {
    Silhouette,
    Sharp,
    Smooth,
    Hidden,
}

fn classify_group_id(id: &str, has_dash: bool) -> Option<LayerKind> {
    let low = id.to_lowercase();
    if low.contains("hidden") || has_dash {
        return Some(LayerKind::Hidden);
    }
    if low.contains("silhouette") {
        return Some(LayerKind::Silhouette);
    }
    if low.contains("smooth") && !low.contains("notsmooth") {
        return Some(LayerKind::Smooth);
    }
    if low.contains("edge-visible") || low.contains("notsmooth") {
        return Some(LayerKind::Sharp);
    }
    None
}

fn extract_attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("{}=", name);
    let idx = tag.find(&needle)?;
    let rest = &tag[idx + needle.len()..];
    let quote = rest.as_bytes().first().copied()?;
    if quote != b'"' && quote != b'\'' {
        return None;
    }
    let inner = &rest[1..];
    let end = inner.find(quote as char)?;
    Some(&inner[..end])
}

fn parse_translate(attr: &str) -> (f64, f64) {
    let Some(pos) = attr.find("translate(") else {
        return (0.0, 0.0);
    };
    let rest = &attr[pos + 10..];
    let Some(end) = rest.find(')') else {
        return (0.0, 0.0);
    };
    let nums: Vec<f64> = rest[..end]
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f64>().ok())
        .collect();
    match nums.as_slice() {
        [x, y, ..] => (*x, *y),
        [x] => (*x, 0.0),
        _ => (0.0, 0.0),
    }
}

/// W3C SVG 1.1 F.6.5/F.6.6 elliptical arc endpoint-to-center parameterization -> smooth polyline points.
fn tessellate_svg_arc(
    x1: f64,
    y1: f64,
    mut rx: f64,
    mut ry: f64,
    phi_deg: f64,
    large_arc: bool,
    sweep: bool,
    x2: f64,
    y2: f64,
    out: &mut Vec<Pt2>,
) {
    if (x1 - x2).hypot(y1 - y2) < 1e-9 {
        return;
    }
    rx = rx.abs();
    ry = ry.abs();
    if rx < 1e-9 || ry < 1e-9 {
        out.push([x2, y2]);
        return;
    }

    let phi = phi_deg.to_radians();
    let cos_p = phi.cos();
    let sin_p = phi.sin();

    let dx2 = (x1 - x2) * 0.5;
    let dy2 = (y1 - y2) * 0.5;
    let x1p = cos_p * dx2 + sin_p * dy2;
    let y1p = -sin_p * dx2 + cos_p * dy2;

    let mut rx_sq = rx * rx;
    let mut ry_sq = ry * ry;
    let x1p_sq = x1p * x1p;
    let y1p_sq = y1p * y1p;

    let lam = x1p_sq / rx_sq + y1p_sq / ry_sq;
    if lam > 1.0 {
        let s = lam.sqrt();
        rx *= s;
        ry *= s;
        rx_sq = rx * rx;
        ry_sq = ry * ry;
    }

    let num = (rx_sq * ry_sq - rx_sq * y1p_sq - ry_sq * x1p_sq).max(0.0);
    let den = (rx_sq * y1p_sq + ry_sq * x1p_sq).max(1e-18);
    let sign = if large_arc == sweep { -1.0 } else { 1.0 };
    let coef = sign * (num / den).sqrt();
    let cxp = coef * (rx * y1p / ry);
    let cyp = coef * (-ry * x1p / rx);

    let cx = cos_p * cxp - sin_p * cyp + (x1 + x2) * 0.5;
    let cy = sin_p * cxp + cos_p * cyp + (y1 + y2) * 0.5;

    let vec_ang = |ux: f64, uy: f64, vx: f64, vy: f64| -> f64 {
        let dot = ux * vx + uy * vy;
        let len = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt().max(1e-18);
        let a = (dot / len).clamp(-1.0, 1.0).acos();
        if ux * vy - uy * vx < 0.0 { -a } else { a }
    };

    let ux = (x1p - cxp) / rx;
    let uy = (y1p - cyp) / ry;
    let vx = (-x1p - cxp) / rx;
    let vy = (-y1p - cyp) / ry;

    let theta1 = vec_ang(1.0, 0.0, ux, uy);
    let mut dtheta = vec_ang(ux, uy, vx, vy);
    if !sweep && dtheta > 0.0 {
        dtheta -= 2.0 * PI;
    } else if sweep && dtheta < 0.0 {
        dtheta += 2.0 * PI;
    }

    let steps = ((dtheta.abs() / (4.0_f64.to_radians())).ceil() as usize).clamp(4, 96);
    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        let ang = theta1 + dtheta * t;
        let ca = ang.cos();
        let sa = ang.sin();
        let x = cos_p * rx * ca - sin_p * ry * sa + cx;
        let y = sin_p * rx * ca + cos_p * ry * sa + cy;
        out.push([x, y]);
    }
}

fn tessellate_cubic(p0: Pt2, p1: Pt2, p2: Pt2, p3: Pt2, out: &mut Vec<Pt2>) {
    let steps = 12usize;
    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        let mt = 1.0 - t;
        let x = mt * mt * mt * p0[0]
            + 3.0 * mt * mt * t * p1[0]
            + 3.0 * mt * t * t * p2[0]
            + t * t * t * p3[0];
        let y = mt * mt * mt * p0[1]
            + 3.0 * mt * mt * t * p1[1]
            + 3.0 * mt * t * t * p2[1]
            + t * t * t * p3[1];
        out.push([x, y]);
    }
}

fn tessellate_quad(p0: Pt2, p1: Pt2, p2: Pt2, out: &mut Vec<Pt2>) {
    let steps = 10usize;
    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        let mt = 1.0 - t;
        let x = mt * mt * p0[0] + 2.0 * mt * t * p1[0] + t * t * p2[0];
        let y = mt * mt * p0[1] + 2.0 * mt * t * p1[1] + t * t * p2[1];
        out.push([x, y]);
    }
}

struct PathLexer<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> PathLexer<'a> {
    fn new(s: &'a str) -> Self {
        Self {
            bytes: s.as_bytes(),
            pos: 0,
        }
    }

    fn skip_sep(&mut self) {
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b.is_ascii_whitespace() || b == b',' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek_cmd(&mut self) -> Option<char> {
        self.skip_sep();
        if self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_alphabetic() {
            Some(self.bytes[self.pos] as char)
        } else {
            None
        }
    }

    fn next_cmd(&mut self) -> Option<char> {
        let c = self.peek_cmd()?;
        self.pos += 1;
        Some(c)
    }

    fn next_num(&mut self) -> Option<f64> {
        self.skip_sep();
        if self.pos >= self.bytes.len() {
            return None;
        }
        let start = self.pos;
        if self.bytes[self.pos] == b'+' || self.bytes[self.pos] == b'-' {
            self.pos += 1;
        }
        let mut has_digit = false;
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            has_digit = true;
            self.pos += 1;
        }
        if self.pos < self.bytes.len() && self.bytes[self.pos] == b'.' {
            self.pos += 1;
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                has_digit = true;
                self.pos += 1;
            }
        }
        if !has_digit {
            self.pos = start;
            return None;
        }
        if self.pos < self.bytes.len() && (self.bytes[self.pos] == b'e' || self.bytes[self.pos] == b'E') {
            let exp_start = self.pos;
            self.pos += 1;
            if self.pos < self.bytes.len() && (self.bytes[self.pos] == b'+' || self.bytes[self.pos] == b'-') {
                self.pos += 1;
            }
            let mut exp_digits = false;
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                exp_digits = true;
                self.pos += 1;
            }
            if !exp_digits {
                self.pos = exp_start;
            }
        }
        std::str::from_utf8(&self.bytes[start..self.pos]).ok()?.parse::<f64>().ok()
    }

    fn next_flag(&mut self) -> Option<bool> {
        self.skip_sep();
        if self.pos >= self.bytes.len() {
            return None;
        }
        match self.bytes[self.pos] {
            b'0' => {
                self.pos += 1;
                Some(false)
            }
            b'1' => {
                self.pos += 1;
                Some(true)
            }
            _ => None,
        }
    }
}

fn parse_svg_path_d(d: &str, tx: f64, ty: f64) -> Vec<Vec<Pt2>> {
    let mut lex = PathLexer::new(d);
    let mut polylines: Vec<Vec<Pt2>> = Vec::new();
    let mut cur_pl: Vec<Pt2> = Vec::new();
    let mut cur = [0.0_f64, 0.0_f64];
    let mut start = [0.0_f64, 0.0_f64];
    let mut last_ctrl: Option<Pt2> = None;
    let mut last_cmd = ' ';
    let mut cmd = ' ';

    loop {
        if let Some(c) = lex.next_cmd() {
            cmd = c;
        } else {
            // Implicit repeat command if more numbers remain
            if cmd == ' ' || cmd == 'Z' || cmd == 'z' {
                break;
            }
            if cmd == 'M' {
                cmd = 'L';
            } else if cmd == 'm' {
                cmd = 'l';
            }
        }

        match cmd {
            'M' | 'm' => {
                let (Some(x), Some(y)) = (lex.next_num(), lex.next_num()) else { break };
                if cur_pl.len() >= 2 {
                    polylines.push(std::mem::take(&mut cur_pl));
                } else {
                    cur_pl.clear();
                }
                cur = if cmd == 'm' { [cur[0] + x, cur[1] + y] } else { [x, y] };
                start = cur;
                cur_pl.push(cur);
                last_ctrl = None;
            }
            'L' | 'l' => {
                let (Some(x), Some(y)) = (lex.next_num(), lex.next_num()) else { break };
                cur = if cmd == 'l' { [cur[0] + x, cur[1] + y] } else { [x, y] };
                cur_pl.push(cur);
                last_ctrl = None;
            }
            'H' | 'h' => {
                let Some(x) = lex.next_num() else { break };
                cur[0] = if cmd == 'h' { cur[0] + x } else { x };
                cur_pl.push(cur);
                last_ctrl = None;
            }
            'V' | 'v' => {
                let Some(y) = lex.next_num() else { break };
                cur[1] = if cmd == 'v' { cur[1] + y } else { y };
                cur_pl.push(cur);
                last_ctrl = None;
            }
            'C' | 'c' => {
                let (Some(x1), Some(y1), Some(x2), Some(y2), Some(x), Some(y)) = (
                    lex.next_num(),
                    lex.next_num(),
                    lex.next_num(),
                    lex.next_num(),
                    lex.next_num(),
                    lex.next_num(),
                ) else {
                    break;
                };
                let (p1, p2, p3) = if cmd == 'c' {
                    ([cur[0] + x1, cur[1] + y1], [cur[0] + x2, cur[1] + y2], [cur[0] + x, cur[1] + y])
                } else {
                    ([x1, y1], [x2, y2], [x, y])
                };
                tessellate_cubic(cur, p1, p2, p3, &mut cur_pl);
                last_ctrl = Some(p2);
                cur = p3;
            }
            'S' | 's' => {
                let (Some(x2), Some(y2), Some(x), Some(y)) =
                    (lex.next_num(), lex.next_num(), lex.next_num(), lex.next_num())
                else {
                    break;
                };
                let p1 = if matches!(last_cmd, 'C' | 'c' | 'S' | 's') {
                    if let Some(lc) = last_ctrl {
                        [2.0 * cur[0] - lc[0], 2.0 * cur[1] - lc[1]]
                    } else {
                        cur
                    }
                } else {
                    cur
                };
                let (p2, p3) = if cmd == 's' {
                    ([cur[0] + x2, cur[1] + y2], [cur[0] + x, cur[1] + y])
                } else {
                    ([x2, y2], [x, y])
                };
                tessellate_cubic(cur, p1, p2, p3, &mut cur_pl);
                last_ctrl = Some(p2);
                cur = p3;
            }
            'Q' | 'q' => {
                let (Some(x1), Some(y1), Some(x), Some(y)) =
                    (lex.next_num(), lex.next_num(), lex.next_num(), lex.next_num())
                else {
                    break;
                };
                let (p1, p2) = if cmd == 'q' {
                    ([cur[0] + x1, cur[1] + y1], [cur[0] + x, cur[1] + y])
                } else {
                    ([x1, y1], [x, y])
                };
                tessellate_quad(cur, p1, p2, &mut cur_pl);
                last_ctrl = Some(p1);
                cur = p2;
            }
            'T' | 't' => {
                let (Some(x), Some(y)) = (lex.next_num(), lex.next_num()) else { break };
                let p1 = if matches!(last_cmd, 'Q' | 'q' | 'T' | 't') {
                    if let Some(lc) = last_ctrl {
                        [2.0 * cur[0] - lc[0], 2.0 * cur[1] - lc[1]]
                    } else {
                        cur
                    }
                } else {
                    cur
                };
                let p2 = if cmd == 't' { [cur[0] + x, cur[1] + y] } else { [x, y] };
                tessellate_quad(cur, p1, p2, &mut cur_pl);
                last_ctrl = Some(p1);
                cur = p2;
            }
            'A' | 'a' => {
                let (Some(rx), Some(ry), Some(rot), Some(la), Some(sw), Some(x), Some(y)) = (
                    lex.next_num(),
                    lex.next_num(),
                    lex.next_num(),
                    lex.next_flag(),
                    lex.next_flag(),
                    lex.next_num(),
                    lex.next_num(),
                ) else {
                    break;
                };
                let (nx, ny) = if cmd == 'a' { (cur[0] + x, cur[1] + y) } else { (x, y) };
                tessellate_svg_arc(cur[0], cur[1], rx, ry, rot, la, sw, nx, ny, &mut cur_pl);
                cur = [nx, ny];
                last_ctrl = None;
            }
            'Z' | 'z' => {
                if cur_pl.len() >= 2 && (cur[0] - start[0]).hypot(cur[1] - start[1]) > 1e-6 {
                    cur_pl.push(start);
                }
                cur = start;
                last_ctrl = None;
                cmd = ' ';
            }
            _ => break,
        }
        last_cmd = cmd;
        if lex.peek_cmd().is_none() {
            lex.skip_sep();
            if lex.pos >= lex.bytes.len() {
                break;
            }
        }
    }

    if cur_pl.len() >= 2 {
        polylines.push(cur_pl);
    }

    // Apply accumulated group translate and flip Y into standard Y-up world coordinates
    for pl in &mut polylines {
        for pt in pl.iter_mut() {
            pt[0] += tx;
            pt[1] = -(pt[1] + ty);
        }
    }
    polylines
}

/// Parse Plasticity 27.1 native Export Hidden Line SVG into our 4-layer LineLayers structure.
pub fn parse_plasticity_svg(svg: &str) -> Result<LineLayers, String> {
    let mut layers = LineLayers::default();

    struct GroupFrame {
        kind: Option<LayerKind>,
        tx: f64,
        ty: f64,
        has_dash: bool,
    }
    let mut stack: Vec<GroupFrame> = Vec::new();

    let mut pos = 0usize;
    let bytes = svg.as_bytes();
    while pos < bytes.len() {
        let Some(lt) = svg[pos..].find('<') else { break };
        let start = pos + lt;
        let Some(gt) = svg[start..].find('>') else { break };
        let end = start + gt + 1;
        let tag = &svg[start..end];
        pos = end;

        if tag.starts_with("</g") {
            stack.pop();
            continue;
        }
        if tag.starts_with("<g") && (tag.len() == 3 || tag.as_bytes()[2].is_ascii_whitespace() || tag.as_bytes()[2] == b'>') {
            let self_closing = tag.ends_with("/>");
            let prev_kind = stack.last().and_then(|f| f.kind);
            let prev_tx = stack.last().map_or(0.0, |f| f.tx);
            let prev_ty = stack.last().map_or(0.0, |f| f.ty);
            let prev_dash = stack.last().map_or(false, |f| f.has_dash);

            let has_dash = prev_dash || tag.contains("stroke-dasharray");
            let kind = extract_attr(tag, "id")
                .and_then(|id| classify_group_id(id, has_dash))
                .or(prev_kind);
            let (dtx, dty) = extract_attr(tag, "transform")
                .map(parse_translate)
                .unwrap_or((0.0, 0.0));
            if !self_closing {
                stack.push(GroupFrame {
                    kind,
                    tx: prev_tx + dtx,
                    ty: prev_ty + dty,
                    has_dash,
                });
            }
            continue;
        }

        if tag.starts_with("<path") && tag.as_bytes().get(5).map_or(false, |b| b.is_ascii_whitespace()) {
            let Some(d) = extract_attr(tag, "d") else { continue };
            let tx = stack.last().map_or(0.0, |f| f.tx);
            let ty = stack.last().map_or(0.0, |f| f.ty);
            let has_dash = stack.last().map_or(false, |f| f.has_dash) || tag.contains("stroke-dasharray");
            let kind = if has_dash {
                LayerKind::Hidden
            } else {
                stack.last().and_then(|f| f.kind).unwrap_or(LayerKind::Sharp)
            };
            let pls = parse_svg_path_d(d, tx, ty);
            match kind {
                LayerKind::Silhouette => layers.silhouette.extend(pls),
                LayerKind::Sharp => layers.sharp.extend(pls),
                LayerKind::Smooth => layers.smooth.extend(pls),
                LayerKind::Hidden => layers.hidden.extend(pls),
            }
        }
    }

    if layers.total_polylines() == 0 {
        return Err("Plasticity 原生 SVG 中未解析到任何有效矢量路径".to_string());
    }
    Ok(layers)
}

/// Export Plasticity's original lossless native SVG (keeping exact SVG `A` arcs & `C` Beziers!),
/// applying the user's current layer visibility toggles and line-weight multiplier.
pub fn build_styled_native_svg(raw_svg: &str, vis: &LayerVisibility, weight_scale: f64) -> String {
    let mut out = String::with_capacity(raw_svg.len() + 256);
    let mut skip_depth: usize = 0;

    for line in raw_svg.lines() {
        let trimmed = line.trim();
        if skip_depth > 0 {
            if trimmed.starts_with("<g") && !trimmed.ends_with("/>") {
                skip_depth += 1;
            } else if trimmed.starts_with("</g") {
                skip_depth -= 1;
            }
            continue;
        }

        if trimmed.starts_with("<g ") {
            if let Some(id) = extract_attr(trimmed, "id") {
                let has_dash = trimmed.contains("stroke-dasharray");
                if let Some(kind) = classify_group_id(id, has_dash) {
                    let enabled = match kind {
                        LayerKind::Silhouette => vis.silhouette,
                        LayerKind::Sharp => vis.sharp,
                        LayerKind::Smooth => vis.smooth,
                        LayerKind::Hidden => vis.hidden,
                    };
                    if !enabled {
                        if !trimmed.ends_with("/>") {
                            skip_depth = 1;
                        }
                        continue;
                    }
                }
            }
        }

        // Scale stroke-width cleanly when weight_scale != 1.0
        if (weight_scale - 1.0).abs() > 0.01 && trimmed.contains("stroke-width=\"") {
            if let Some(sw_str) = extract_attr(trimmed, "stroke-width") {
                if let Ok(sw) = sw_str.parse::<f64>() {
                    let new_sw = (sw * weight_scale).max(0.1);
                    let old_pat = format!("stroke-width=\"{}\"", sw_str);
                    let new_pat = format!("stroke-width=\"{:.2}\"", new_sw);
                    out.push_str(&line.replacen(&old_pat, &new_pat, 1));
                    out.push('\n');
                    continue;
                }
            }
        }

        out.push_str(line);
        out.push('\n');
    }
    out
}

#[allow(dead_code)]
#[cfg(windows)]
mod win_export {
    use std::ffi::c_void;
    use std::thread;
    use std::time::Duration;

    type HWND = *mut c_void;
    type BOOL = i32;
    type LPARAM = isize;
    type WPARAM = usize;
    type UINT = u32;

    type EnumWindowsProc = unsafe extern "system" fn(HWND, LPARAM) -> BOOL;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct KEYBDINPUT {
        w_vk: u16,
        w_scan: u16,
        dw_flags: u32,
        time: u32,
        dw_extra_info: usize,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MOUSEINPUT {
        dx: i32,
        dy: i32,
        mouse_data: u32,
        dw_flags: u32,
        time: u32,
        dw_extra_info: usize,
    }

    #[repr(C)]
    union INPUT_UNION {
        ki: KEYBDINPUT,
        mi: MOUSEINPUT,
    }

    #[repr(C)]
    struct INPUT {
        r#type: u32,
        u: INPUT_UNION,
    }

    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(lp_enum_func: EnumWindowsProc, l_param: LPARAM) -> BOOL;
        fn EnumChildWindows(h_wnd_parent: HWND, lp_enum_func: EnumWindowsProc, l_param: LPARAM) -> BOOL;
        fn IsWindowVisible(h_wnd: HWND) -> BOOL;
        fn IsIconic(h_wnd: HWND) -> BOOL;
        fn ShowWindow(h_wnd: HWND, n_cmd_show: i32) -> BOOL;
        fn GetForegroundWindow() -> HWND;
        fn SetForegroundWindow(h_wnd: HWND) -> BOOL;
        fn BringWindowToTop(h_wnd: HWND) -> BOOL;
        fn AttachThreadInput(id_attach: u32, id_attach_to: u32, f_attach: BOOL) -> BOOL;
        fn GetWindowThreadProcessId(h_wnd: HWND, lpdw_process_id: *mut u32) -> u32;
        fn GetWindowTextLengthW(h_wnd: HWND) -> i32;
        fn GetClassNameW(h_wnd: HWND, lp_class_name: *mut u16, n_max_count: i32) -> i32;
        fn GetDlgItem(h_dlg: HWND, n_id_dlg_item: i32) -> HWND;
        fn GetDlgCtrlID(h_wnd: HWND) -> i32;
        fn GetParent(h_wnd: HWND) -> HWND;
        fn SendMessageW(h_wnd: HWND, msg: UINT, w_param: WPARAM, l_param: LPARAM) -> LPARAM;
        fn SendInput(c_inputs: UINT, p_inputs: *const INPUT, cb_size: i32) -> UINT;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentThreadId() -> u32;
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
        let hproc = OpenProcess(0x1000, 0, pid);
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

    unsafe extern "system" fn find_plasticity_cb(hwnd: HWND, l_param: LPARAM) -> BOOL {
        let mut cls_buf = [0u16; 128];
        let clen = GetClassNameW(hwnd, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
        if clen <= 0 {
            return 1;
        }
        let cls = String::from_utf16_lossy(&cls_buf[..clen as usize]);
        if cls != "Chrome_WidgetWin_1" {
            return 1;
        }
        if GetWindowTextLengthW(hwnd) <= 0 {
            return 1;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return 1;
        }
        if let Some(exe) = process_exe_name(pid) {
            let base = exe
                .rsplit(|c| c == '\\' || c == '/')
                .next()
                .unwrap_or("")
                .to_lowercase();
            if base.contains("plasticity") && !base.contains("plastiline") {
                let slot = &mut *(l_param as *mut Option<(usize, u32)>);
                *slot = Some((hwnd as usize, pid));
                return 0;
            }
        }
        1
    }

    pub fn find_plasticity_window() -> Option<(usize, u32)> {
        unsafe {
            let mut found: Option<(usize, u32)> = None;
            EnumWindows(find_plasticity_cb, (&mut found as *mut Option<(usize, u32)>) as LPARAM);
            found
        }
    }

    pub fn get_foreground() -> usize {
        unsafe { GetForegroundWindow() as usize }
    }

    pub fn force_foreground(hwnd_val: usize) {
        if hwnd_val == 0 {
            return;
        }
        let hwnd = hwnd_val as HWND;
        unsafe {
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, 9); // SW_RESTORE
                thread::sleep(Duration::from_millis(200));
            }
            let fg = GetForegroundWindow();
            let fg_tid = GetWindowThreadProcessId(fg, std::ptr::null_mut());
            let cur_tid = GetCurrentThreadId();
            let tgt_tid = GetWindowThreadProcessId(hwnd, std::ptr::null_mut());
            if fg_tid != 0 && fg_tid != cur_tid {
                AttachThreadInput(cur_tid, fg_tid, 1);
            }
            if tgt_tid != 0 && tgt_tid != cur_tid {
                AttachThreadInput(cur_tid, tgt_tid, 1);
            }
            BringWindowToTop(hwnd);
            SetForegroundWindow(hwnd);
            if tgt_tid != 0 && tgt_tid != cur_tid {
                AttachThreadInput(cur_tid, tgt_tid, 0);
            }
            if fg_tid != 0 && fg_tid != cur_tid {
                AttachThreadInput(cur_tid, fg_tid, 0);
            }
        }
    }

    pub fn send_vk(vk: u16) {
        let inputs = [
            INPUT {
                r#type: 1,
                u: INPUT_UNION {
                    ki: KEYBDINPUT {
                        w_vk: vk,
                        w_scan: 0,
                        dw_flags: 0,
                        time: 0,
                        dw_extra_info: 0,
                    },
                },
            },
            INPUT {
                r#type: 1,
                u: INPUT_UNION {
                    ki: KEYBDINPUT {
                        w_vk: vk,
                        w_scan: 0,
                        dw_flags: 2, // KEYEVENTF_KEYUP
                        time: 0,
                        dw_extra_info: 0,
                    },
                },
            },
        ];
        unsafe {
            SendInput(2, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32);
        }
    }

    /// Inject UTF-16 text via KEYEVENTF_UNICODE (100% immune to Chinese/Japanese IME).
    pub fn send_unicode_text(text: &str) {
        for unit in text.encode_utf16() {
            let inputs = [
                INPUT {
                    r#type: 1,
                    u: INPUT_UNION {
                        ki: KEYBDINPUT {
                            w_vk: 0,
                            w_scan: unit,
                            dw_flags: 4, // KEYEVENTF_UNICODE
                            time: 0,
                            dw_extra_info: 0,
                        },
                    },
                },
                INPUT {
                    r#type: 1,
                    u: INPUT_UNION {
                        ki: KEYBDINPUT {
                            w_vk: 0,
                            w_scan: unit,
                            dw_flags: 4 | 2, // KEYEVENTF_UNICODE | KEYEVENTF_KEYUP
                            time: 0,
                            dw_extra_info: 0,
                        },
                    },
                },
            ];
            unsafe {
                SendInput(2, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32);
            }
            thread::sleep(Duration::from_millis(6));
        }
    }

    struct SaveDlgSearch {
        pid: u32,
        found: Option<HWND>,
    }

    unsafe extern "system" fn find_save_dlg_cb(hwnd: HWND, l_param: LPARAM) -> BOOL {
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let mut cls_buf = [0u16; 64];
        let clen = GetClassNameW(hwnd, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
        if clen <= 0 || String::from_utf16_lossy(&cls_buf[..clen as usize]) != "#32770" {
            return 1;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let ctx = &mut *(l_param as *mut SaveDlgSearch);
        if pid == ctx.pid {
            ctx.found = Some(hwnd);
            return 0;
        }
        1
    }

    unsafe extern "system" fn collect_edits_cb(hwnd: HWND, l_param: LPARAM) -> BOOL {
        let mut cls_buf = [0u16; 64];
        let clen = GetClassNameW(hwnd, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
        if clen > 0 && String::from_utf16_lossy(&cls_buf[..clen as usize]) == "Edit" {
            let list = &mut *(l_param as *mut Vec<HWND>);
            list.push(hwnd);
        }
        1
    }

    /// If a Windows `#32770` Save Dialog owned by Plasticity appears, fill `target_path` and click Save.
    pub fn try_handle_save_dialog(pid: u32, target_path: &str) -> bool {
        unsafe {
            let mut search = SaveDlgSearch { pid, found: None };
            EnumWindows(find_save_dlg_cb, (&mut search as *mut SaveDlgSearch) as LPARAM);
            let Some(dlg) = search.found else { return false };
            let mut edits: Vec<HWND> = Vec::new();
            EnumChildWindows(dlg, collect_edits_cb, (&mut edits as *mut Vec<HWND>) as LPARAM);
            let edit = edits
                .iter()
                .copied()
                .find(|&e| {
                    if GetDlgCtrlID(e) == 1148 {
                        return true;
                    }
                    let p = GetParent(e);
                    let mut pc = [0u16; 64];
                    let pl = GetClassNameW(p, pc.as_mut_ptr(), pc.len() as i32);
                    pl > 0 && String::from_utf16_lossy(&pc[..pl as usize]) == "ComboBox"
                })
                .or_else(|| edits.first().copied());
            if let Some(e) = edit {
                let wide: Vec<u16> = target_path.encode_utf16().chain(std::iter::once(0)).collect();
                SendMessageW(e, 0x000C, 0, wide.as_ptr() as LPARAM); // WM_SETTEXT
                thread::sleep(Duration::from_millis(80));
                let ok_btn = GetDlgItem(dlg, 1);
                if !ok_btn.is_null() {
                    SendMessageW(ok_btn, 0x00F5, 0, 0); // BM_CLICK
                } else {
                    send_vk(0x0D);
                }
                return true;
            }
            false
        }
    }
}

#[cfg(not(windows))]
mod win_export {
    pub fn find_plasticity_window() -> Option<(usize, u32)> { None }
    pub fn get_foreground() -> usize { 0 }
    pub fn force_foreground(_hwnd_val: usize) {}
    pub fn send_vk(_vk: u16) {}
    pub fn send_unicode_text(_text: &str) {}
    pub fn try_handle_save_dialog(_pid: u32, _target_path: &str) -> bool { false }
}

#[allow(dead_code)]
fn snapshot_svg_files(dir: &Path) -> HashSet<PathBuf> {
    let mut set = HashSet::new();
    if let Ok(rd) = fs::read_dir(dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.extension()
                .and_then(|e| e.to_str())
                .map_or(false, |e| e.eq_ignore_ascii_case("svg"))
            {
                set.insert(p);
            }
        }
    }
    set
}

#[allow(dead_code)]
fn find_newest_svg_since(dir: &Path, before: &HashSet<PathBuf>, started_at: SystemTime) -> Option<PathBuf> {
    let mut best: Option<(SystemTime, PathBuf)> = None;
    let rd = fs::read_dir(dir).ok()?;
    for entry in rd.flatten() {
        let p = entry.path();
        if !p
            .extension()
            .and_then(|e| e.to_str())
            .map_or(false, |e| e.eq_ignore_ascii_case("svg"))
        {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if meta.len() < 80 {
            continue;
        }
        let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        let is_new = !before.contains(&p) || mtime >= started_at;
        if is_new {
            if best.as_ref().map_or(true, |(bt, _)| mtime > *bt) {
                best = Some((mtime, p));
            }
        }
    }
    best.map(|(_, p)| p)
}

/// Trigger Plasticity 27.1's native `Export Hidden Line` command, capture its lossless SVG,
/// clean up the temporary file from the user's folder, restore previous foreground window, and parse layers.
#[allow(dead_code)]
pub fn capture_via_native_export<F>(
    doc_file_path: Option<&str>,
    mut poll_active_command: F,
) -> Result<(String, LineLayers), String>
where
    F: FnMut() -> Result<Option<String>, String>,
{
    let (hwnd, pid) = win_export::find_plasticity_window()
        .ok_or_else(|| "未找到正在运行的 Plasticity 窗口，无法触发原生 Export Hidden Line".to_string())?;

    // Determine where Plasticity writes its automatic SVG output
    let mut watch_dirs: Vec<PathBuf> = Vec::new();
    if let Some(fp) = doc_file_path {
        if let Some(parent) = Path::new(fp).parent() {
            if parent.exists() {
                watch_dirs.push(parent.to_path_buf());
            }
        }
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let docs = PathBuf::from(&profile).join("Documents");
        if docs.exists() && !watch_dirs.contains(&docs) {
            watch_dirs.push(docs);
        }
    }
    let fallback_dir = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("PlastiLine")
        .join("native_exports");
    let _ = fs::create_dir_all(&fallback_dir);
    let fallback_target = fallback_dir.join(format!(
        "native_{}.svg",
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
    ));
    watch_dirs.push(fallback_dir.clone());

    let before_sets: Vec<HashSet<PathBuf>> = watch_dirs.iter().map(|d| snapshot_svg_files(d)).collect();
    let started_at = SystemTime::now()
        .checked_sub(Duration::from_secs(1))
        .unwrap_or(SystemTime::UNIX_EPOCH);

    let prev_fg = win_export::get_foreground();
    win_export::force_foreground(hwnd);
    thread::sleep(Duration::from_millis(160));

    // Open Plasticity Command Palette (F) -> "Export Hidden Line" -> Enter
    win_export::send_vk(0x46); // F
    thread::sleep(Duration::from_millis(240));
    win_export::send_unicode_text("Export Hidden Line");
    thread::sleep(Duration::from_millis(240));
    win_export::send_vk(0x0D); // Enter

    let t0 = Instant::now();
    let mut last_enter = Instant::now() - Duration::from_secs(2);
    let mut save_dlg_handled = false;
    let mut exported_path: Option<PathBuf> = None;

    while t0.elapsed() < Duration::from_secs(12) {
        // Handle Save File Dialog if any version of Plasticity shows one
        if !save_dlg_handled
            && win_export::try_handle_save_dialog(pid, &fallback_target.to_string_lossy())
        {
            save_dlg_handled = true;
            thread::sleep(Duration::from_millis(300));
            continue;
        }

        let active_cmd = poll_active_command().ok().flatten();
        if let Some(ref ac) = active_cmd {
            let low = ac.to_lowercase();
            if (low.contains("export") || low.contains("hidden"))
                && last_enter.elapsed() > Duration::from_millis(850)
            {
                thread::sleep(Duration::from_millis(220));
                win_export::send_vk(0x0D); // Confirm OK in EXPORT SVG HIDDEN LINE panel
                last_enter = Instant::now();
            }
        } else {
            // Command finished -> check watch directories for newly written SVG
            for (dir, before) in watch_dirs.iter().zip(before_sets.iter()) {
                if let Some(found) = find_newest_svg_since(dir, before, started_at) {
                    let sz1 = fs::metadata(&found).map(|m| m.len()).unwrap_or(0);
                    thread::sleep(Duration::from_millis(160));
                    let sz2 = fs::metadata(&found).map(|m| m.len()).unwrap_or(0);
                    if sz2 >= 80 && sz1 == sz2 {
                        exported_path = Some(found);
                        break;
                    }
                }
            }
            if exported_path.is_some() {
                break;
            }
        }
        thread::sleep(Duration::from_millis(100));
    }

    // Restore PLASTILINE foreground focus immediately
    if prev_fg != 0 && prev_fg != hwnd {
        win_export::force_foreground(prev_fg);
    }

    let Some(svg_path) = exported_path else {
        return Err("等待 Plasticity 原生 Export Hidden Line 导出 SVG 超时（请确认 Plasticity 处于可操作状态）".to_string());
    };

    let svg_text = fs::read_to_string(&svg_path)
        .map_err(|e| format!("读取 Plasticity 导出 SVG 失败: {}", e))?;

    // Remove temporary SVG from user's project/Documents directory so we never clutter their workspace
    let _ = fs::remove_file(&svg_path);

    let mut layers = parse_plasticity_svg(&svg_text)?;
    crate::lineart::reclassify_whole_model_outer_silhouette(&mut layers);
    Ok((svg_text, layers))
}
