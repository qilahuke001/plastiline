use crate::lineart::{build_affinity_batch_js, build_svg_batch, LayerVisibility, LineArtSnapshot};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub struct AffinityClient {
    agent: ureq::Agent,
    post_url: Arc<Mutex<Option<String>>>,
    pending: Arc<Mutex<HashMap<u64, mpsc::Sender<Value>>>>,
    req_id: AtomicU64,
    initialized: bool,
    connected: Arc<Mutex<bool>>,
}

impl AffinityClient {
    pub fn new() -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(2))
            .timeout_read(Duration::from_secs(30))
            .build();
        Self {
            agent,
            post_url: Arc::new(Mutex::new(None)),
            pending: Arc::new(Mutex::new(HashMap::new())),
            req_id: AtomicU64::new(1),
            initialized: false,
            connected: Arc::new(Mutex::new(false)),
        }
    }

    fn next_id(&self) -> u64 {
        self.req_id.fetch_add(1, Ordering::Relaxed)
    }

    fn open_sse_stream() -> Result<(TcpStream, String), String> {
        let mut errs = Vec::new();
        // Try IPv6 loopback first (Affinity 3.3.3 binds ::1 on Windows), then IPv4
        let candidates = [("[::1]:6767", "http://[::1]:6767"), ("127.0.0.1:6767", "http://127.0.0.1:6767")];
        for (addr_str, origin) in candidates {
            if let Ok(mut addrs) = addr_str.to_socket_addrs() {
                if let Some(sa) = addrs.next() {
                    match TcpStream::connect_timeout(&sa, Duration::from_millis(350)) {
                        Ok(mut stream) => {
                            let _ = stream.set_nodelay(true);
                            let req = "GET /sse HTTP/1.1\r\nHost: localhost:6767\r\nAccept: text/event-stream\r\nCache-Control: no-cache\r\nConnection: keep-alive\r\n\r\n";
                            if let Err(e) = stream.write_all(req.as_bytes()) {
                                errs.push(format!("{}: write {}", addr_str, e));
                                continue;
                            }
                            return Ok((stream, origin.to_string()));
                        }
                        Err(e) => errs.push(format!("{}: {}", addr_str, e)),
                    }
                }
            }
        }
        Err(format!("无法连接 Affinity MCP (localhost:6767): {}", errs.join(" | ")))
    }

    pub fn ensure_connected(&mut self) -> Result<(), String> {
        if *self.connected.lock().unwrap() && self.post_url.lock().unwrap().is_some() {
            return Ok(());
        }
        *self.post_url.lock().unwrap() = None;
        *self.connected.lock().unwrap() = false;
        self.initialized = false;

        let (stream, base_origin) = Self::open_sse_stream()?;
        let (ep_tx, ep_rx) = mpsc::channel::<String>();
        let post_url_ref = self.post_url.clone();
        let pending_ref = self.pending.clone();
        let connected_ref = self.connected.clone();

        thread::spawn(move || {
            let mut reader = BufReader::new(stream);
            // Skip HTTP response headers until empty line
            let mut header_line = String::new();
            let mut is_chunked = false;
            loop {
                header_line.clear();
                match reader.read_line(&mut header_line) {
                    Ok(0) | Err(_) => {
                        *connected_ref.lock().unwrap() = false;
                        return;
                    }
                    Ok(_) => {
                        let lower = header_line.to_ascii_lowercase();
                        if lower.contains("transfer-encoding:") && lower.contains("chunked") {
                            is_chunked = true;
                        }
                        if header_line == "\r\n" || header_line == "\n" {
                            break;
                        }
                    }
                }
            }

            let mut event_name = String::from("message");
            let mut data_lines: Vec<String> = Vec::new();
            let mut ep_tx_opt = Some(ep_tx);

            let mut process_line = |raw_line: &str| {
                let line = raw_line.trim_end_matches(&['\r', '\n'][..]);
                if line.is_empty() {
                    if !data_lines.is_empty() {
                        let data = data_lines.join("\n");
                        if event_name == "endpoint" {
                            let ep = data.trim().to_string();
                            let full = if ep.starts_with("http://") || ep.starts_with("https://") {
                                ep
                            } else {
                                format!(
                                    "{}{}",
                                    base_origin,
                                    if ep.starts_with('/') { ep } else { format!("/{}", ep) }
                                )
                            };
                            *post_url_ref.lock().unwrap() = Some(full.clone());
                            *connected_ref.lock().unwrap() = true;
                            if let Some(tx) = ep_tx_opt.take() {
                                let _ = tx.send(full);
                            }
                        } else if event_name == "message" {
                            if let Ok(v) = serde_json::from_str::<Value>(&data) {
                                if let Some(id) = v.get("id").and_then(|x| x.as_u64()) {
                                    if let Some(tx) = pending_ref.lock().unwrap().remove(&id) {
                                        let _ = tx.send(v);
                                    }
                                }
                            }
                        }
                        data_lines.clear();
                    }
                    event_name = String::from("message");
                } else if let Some(rest) = line.strip_prefix("event:") {
                    event_name = rest.trim().to_string();
                } else if let Some(rest) = line.strip_prefix("data:") {
                    data_lines.push(rest.trim_start().to_string());
                }
            };

            if is_chunked {
                let mut carry = String::new();
                loop {
                    let mut size_line = String::new();
                    if reader.read_line(&mut size_line).unwrap_or(0) == 0 {
                        break;
                    }
                    let hex = size_line.trim().split(';').next().unwrap_or("").trim();
                    let Ok(chunk_len) = usize::from_str_radix(hex, 16) else {
                        continue;
                    };
                    if chunk_len == 0 {
                        break;
                    }
                    let mut buf = vec![0u8; chunk_len];
                    if std::io::Read::read_exact(&mut reader, &mut buf).is_err() {
                        break;
                    }
                    // Consume trailing CRLF
                    let mut crlf = [0u8; 2];
                    let _ = std::io::Read::read_exact(&mut reader, &mut crlf);
                    carry.push_str(&String::from_utf8_lossy(&buf));
                    while let Some(pos) = carry.find('\n') {
                        let line = carry[..pos].to_string();
                        carry.drain(..=pos);
                        process_line(&line);
                    }
                }
            } else {
                let mut line = String::new();
                while reader.read_line(&mut line).unwrap_or(0) > 0 {
                    process_line(&line);
                    line.clear();
                }
            }

            *connected_ref.lock().unwrap() = false;
            *post_url_ref.lock().unwrap() = None;
        });

        ep_rx
            .recv_timeout(Duration::from_secs(3))
            .map_err(|_| "Affinity SSE 未在 3 秒内返回 endpoint".to_string())?;
        Ok(())
    }

    fn rpc(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.ensure_connected()?;
        let url = self
            .post_url
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| "Affinity endpoint 未就绪".to_string())?;

        let id = self.next_id();
        let (tx, rx) = mpsc::channel();
        self.pending.lock().unwrap().insert(id, tx);

        let body = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        });
        if let Err(e) = self
            .agent
            .post(&url)
            .set("Content-Type", "application/json")
            .send_json(body)
        {
            self.pending.lock().unwrap().remove(&id);
            *self.connected.lock().unwrap() = false;
            return Err(format!("发送 Affinity MCP 请求失败: {}", e));
        }

        let resp = rx.recv_timeout(Duration::from_secs(20)).map_err(|_| {
            self.pending.lock().unwrap().remove(&id);
            "等待 Affinity MCP 响应超时".to_string()
        })?;

        if let Some(err) = resp.get("error") {
            return Err(format!("Affinity MCP 错误: {}", err));
        }
        Ok(resp.get("result").cloned().unwrap_or(Value::Null))
    }

    pub fn ensure_initialized(&mut self) -> Result<(), String> {
        self.ensure_connected()?;
        if self.initialized {
            return Ok(());
        }
        let _ = self.rpc(
            "initialize",
            json!({
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": { "name": "PlastiLine", "version": "2.0.1" }
            }),
        )?;
        if let Some(url) = self.post_url.lock().unwrap().clone() {
            let _ = self
                .agent
                .post(&url)
                .set("Content-Type", "application/json")
                .send_json(json!({
                    "jsonrpc": "2.0",
                    "method": "notifications/initialized"
                }));
        }
        let _ = self.rpc(
            "tools/call",
            json!({
                "name": "read_sdk_documentation_topic",
                "arguments": { "filename": "preamble" }
            }),
        )?;
        self.initialized = true;
        Ok(())
    }

    /// Lightweight non-intrusive check: tests if Affinity MCP port 6767 is listening
    /// without executing scripts inside Affinity every few seconds.
    pub fn is_mcp_online(&self) -> bool {
        if *self.connected.lock().unwrap() && self.post_url.lock().unwrap().is_some() {
            return true;
        }
        for addr_str in ["[::1]:6767", "127.0.0.1:6767"] {
            if let Ok(mut addrs) = addr_str.to_socket_addrs() {
                if let Some(sa) = addrs.next() {
                    if TcpStream::connect_timeout(&sa, Duration::from_millis(150)).is_ok() {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn ping(&mut self) -> Result<String, String> {
        self.ensure_initialized()?;
        let res = self.rpc(
            "tools/call",
            json!({
                "name": "execute_script",
                "arguments": {
                    "script": "const { Document } = require('/document.js'); const d = Document.current; console.log(JSON.stringify(d ? { uuid: d.sessionUuid, w: d.widthPixels, h: d.heightPixels, title: d.title } : null));"
                }
            }),
        )?;
        Ok(extract_tool_text(&res))
    }

    fn is_engineering_sheet(snap: &LineArtSnapshot) -> bool {
        snap.id.starts_with("sheet_")
            || snap
                .raw_native_svg
                .as_deref()
                .map_or(false, |s| s.contains("00_Sheet_Frame"))
    }

    pub fn export_snapshots(
        &mut self,
        snaps: &[LineArtSnapshot],
        vis: &LayerVisibility,
        weight_scale: f64,
        use_colors: bool,
    ) -> Result<String, String> {
        if snaps.is_empty() {
            return Err("没有可导出的线稿".to_string());
        }

        let mcp_online = self.is_mcp_online();
        let (sheet_snaps, normal_snaps): (Vec<LineArtSnapshot>, Vec<LineArtSnapshot>) =
            snaps.iter().cloned().partition(Self::is_engineering_sheet);

        let mut messages: Vec<String> = Vec::new();

        // 2D Engineering Sheets (ISO/ANSI) contain full `00_Sheet_Frame` title blocks, zone ticks & editable <text> labels:
        // launch the complete layered SVG directly into Affinity so all text and sheet annotations stay 100% intact.
        for sheet in &sheet_snaps {
            let msg = self.export_via_svg_launch(
                std::slice::from_ref(sheet),
                vis,
                weight_scale,
                use_colors,
                mcp_online,
                true,
            )?;
            messages.push(msg);
        }

        if !normal_snaps.is_empty() {
            if mcp_online {
                match self.export_via_mcp(&normal_snaps, vis, weight_scale, use_colors) {
                    Ok(msg) => messages.push(msg),
                    Err(_) => {
                        *self.connected.lock().unwrap() = false;
                        *self.post_url.lock().unwrap() = None;
                        self.initialized = false;
                        messages.push(self.export_via_svg_launch(
                            &normal_snaps,
                            vis,
                            weight_scale,
                            use_colors,
                            false,
                            false,
                        )?);
                    }
                }
            } else {
                messages.push(self.export_via_svg_launch(
                    &normal_snaps,
                    vis,
                    weight_scale,
                    use_colors,
                    false,
                    false,
                )?);
            }
        }

        Ok(messages.join("；"))
    }

    fn export_via_mcp(
        &mut self,
        snaps: &[LineArtSnapshot],
        vis: &LayerVisibility,
        weight_scale: f64,
        use_colors: bool,
    ) -> Result<String, String> {
        self.ensure_initialized()?;
        let info_txt = self.ping()?;
        let mut target_w = 1920.0_f64;
        let mut target_h = 1080.0_f64;
        let mut doc_uuid: Option<String> = None;

        if let Ok(v) = serde_json::from_str::<Value>(info_txt.trim()) {
            if let (Some(w), Some(h)) = (
                v.get("w").and_then(|x| x.as_f64()),
                v.get("h").and_then(|x| x.as_f64()),
            ) {
                if w > 64.0 && h > 64.0 {
                    target_w = w.round();
                    target_h = h.round();
                    doc_uuid = v.get("uuid").and_then(|u| u.as_str()).map(|s| s.to_string());
                }
            }
        }

        let script = build_affinity_batch_js(
            snaps,
            vis,
            weight_scale,
            target_w,
            target_h,
            doc_uuid.as_deref(),
            use_colors,
        );

        let res = self.rpc(
            "tools/call",
            json!({
                "name": "execute_script",
                "arguments": { "script": script }
            }),
        )?;
        let out = extract_tool_text(&res);
        if res.get("isError").and_then(|b| b.as_bool()).unwrap_or(false) {
            return Err(format!("Affinity 脚本执行失败: {}", out));
        }
        if snaps.len() == 1 {
            Ok(format!(
                "已通过 MCP 直推当前 Affinity 画布 ({:.0}×{:.0} px) · Plasticity_{}",
                target_w, target_h, snaps[0].name
            ))
        } else {
            Ok(format!(
                "已通过 MCP 批量直推 {} 张线稿到当前 Affinity 画布 ({:.0}×{:.0} px)",
                snaps.len(),
                target_w,
                target_h
            ))
        }
    }

    fn export_via_svg_launch(
        &self,
        snaps: &[LineArtSnapshot],
        vis: &LayerVisibility,
        weight_scale: f64,
        use_colors: bool,
        prefer_affinity3: bool,
        is_sheet: bool,
    ) -> Result<String, String> {
        let base = std::env::var("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("."));
        let export_dir = base.join("PlastiLine").join("exports");
        std::fs::create_dir_all(&export_dir)
            .map_err(|e| format!("创建导出目录失败: {}", e))?;

        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let filename = if snaps.len() == 1 {
            if is_sheet {
                format!("plastiline_sheet_{}.svg", ts)
            } else {
                format!("plastiline_{}_{}.svg", snaps[0].view_mode, ts)
            }
        } else {
            format!("plastiline_batch_{}views_{}.svg", snaps.len(), ts)
        };
        let svg_path = export_dir.join(&filename);
        let svg = build_svg_batch(snaps, vis, weight_scale, 1920.0, 1080.0, use_colors);
        std::fs::write(&svg_path, svg).map_err(|e| format!("写入分层 SVG 失败: {}", e))?;

        // Find installed Affinity executable (when Affinity 3 MCP is active, prefer Affinity 3 directly so sheets open in the same app)
        let local_apps = base.join("Microsoft").join("WindowsApps");
        let candidates: Vec<(PathBuf, &str)> = if prefer_affinity3 {
            vec![
                (PathBuf::from(r"C:\Program Files\Affinity\Affinity\Affinity.exe"), "Affinity 3"),
                (local_apps.join("Affinity.exe"), "Affinity"),
                (local_apps.join("AffinityCn.exe"), "Affinity CN"),
                (local_apps.join("AffinityDesigner2.exe"), "Affinity Designer 2"),
            ]
        } else {
            vec![
                (local_apps.join("AffinityCn.exe"), "Affinity CN"),
                (PathBuf::from(r"C:\Program Files\Affinity\Affinity\Affinity.exe"), "Affinity 3"),
                (local_apps.join("Affinity.exe"), "Affinity"),
                (local_apps.join("AffinityDesigner2.exe"), "Affinity Designer 2"),
            ]
        };

        for (exe, label) in &candidates {
            if exe.exists() {
                if Command::new(exe).arg(&svg_path).spawn().is_ok() {
                    return Ok(if is_sheet {
                        format!(
                            "已将完整 2D 工程图幅（含图框、标题栏与文字）送入 {} 打开",
                            label
                        )
                    } else {
                        format!(
                            "已导出 {} 张分层 SVG 并直接送入 {} 打开（开启 3.3.3 MCP 可直写当前画布）",
                            snaps.len(),
                            label
                        )
                    });
                }
            }
        }

        // Fallback to Windows shell open if no known Affinity path matched
        let _ = Command::new("cmd")
            .args(["/C", "start", "", &svg_path.to_string_lossy()])
            .spawn();
        Ok(if is_sheet {
            format!("已导出完整 2D 工程图幅 SVG：{}", filename)
        } else {
            format!(
                "已导出 {} 张分层 SVG：{}（未检测到 Affinity MCP 6767）",
                snaps.len(),
                filename
            )
        })
    }
}

fn extract_tool_text(res: &Value) -> String {
    if let Some(arr) = res.get("content").and_then(|c| c.as_array()) {
        let mut parts = Vec::new();
        for item in arr {
            if let Some(t) = item.get("text").and_then(|x| x.as_str()) {
                parts.push(t.to_string());
            }
        }
        return parts.join("\n");
    }
    res.to_string()
}
