#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod affinity_mcp;
mod lineart;
mod plasticity_mcp;
mod plasticity_native_svg;
mod ui_widgets;

use affinity_mcp::AffinityClient;
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, Pos2, Rect, RichText, Rounding, Sense, Stroke, Vec2};
use lineart::{
    build_svg, load_snapshots, load_style_prefs, map_to_canvas, save_snapshots, save_style_prefs,
    CameraState, HiddenLineOptions, LayerVisibility, LineArtSnapshot, LineLayers,
    SnapshotColorStyle,
};
use plasticity_mcp::PlasticityClient;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};
use ui_widgets::{
    binary_toggle, centered_icon_button, centered_segment_row, compact_icon_pill,
    gradient_cta_button, paint_icon, titlebar_win_btn, IconKind,
};

// Dynamic Dark / Light Studio Palette
#[derive(Clone, Copy)]
struct UiPalette {
    app: Color32,
    titlebar: Color32,
    canvas_dark: Color32,
    card: Color32,
    well: Color32,
    pill_active: Color32,
    border: Color32,
    text_primary: Color32,
    text_muted: Color32,
}

impl UiPalette {
    fn dark() -> Self {
        Self {
            app: Color32::from_rgb(12, 13, 16),
            titlebar: Color32::from_rgb(12, 13, 16),
            canvas_dark: Color32::from_rgb(8, 9, 12),
            card: Color32::from_rgb(23, 24, 30),
            well: Color32::from_rgb(15, 16, 20),
            pill_active: Color32::from_rgb(46, 49, 58),
            border: Color32::from_rgb(38, 41, 48),
            text_primary: Color32::from_rgb(236, 238, 244),
            text_muted: Color32::from_rgb(138, 144, 158),
        }
    }

    fn light() -> Self {
        Self {
            app: Color32::from_rgb(240, 243, 248),
            titlebar: Color32::from_rgb(252, 253, 255),
            canvas_dark: Color32::from_rgb(18, 20, 26),
            card: Color32::from_rgb(255, 255, 255),
            well: Color32::from_rgb(242, 245, 250),
            pill_active: Color32::from_rgb(220, 227, 240),
            border: Color32::from_rgb(210, 216, 228),
            text_primary: Color32::from_rgb(22, 25, 32),
            text_muted: Color32::from_rgb(98, 106, 122),
        }
    }
}

const BG_APP: Color32 = Color32::from_rgb(13, 14, 16);
const BG_CARD: Color32 = Color32::from_rgb(21, 22, 26);
const BG_WELL: Color32 = Color32::from_rgb(14, 15, 18);
const BG_PILL_ACTIVE: Color32 = Color32::from_rgb(46, 49, 58);
const BORDER_SUBTLE: Color32 = Color32::from_rgb(38, 41, 48);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(236, 238, 244);
const TEXT_MUTED: Color32 = Color32::from_rgb(134, 139, 150);
const ACCENT_TEAL: Color32 = Color32::from_rgb(52, 211, 153);
const ACCENT_AMBER: Color32 = Color32::from_rgb(245, 158, 11);
const ACCENT_PURPLE: Color32 = Color32::from_rgb(168, 85, 247);
const ACCENT_RED: Color32 = Color32::from_rgb(248, 113, 113);

enum WorkerCmd {
    CheckHealth,
    Capture {
        opts: HiddenLineOptions,
        snapshot_index: usize,
    },
    LivePreview {
        opts: HiddenLineOptions,
    },
    CaptureSheet {
        opts: HiddenLineOptions,
        sheet_standard: String,
        snapshot_index: usize,
    },
    SyncCamera {
        view_mode: String,
        cam: CameraState,
    },
    ExportAffinity {
        snapshots: Vec<LineArtSnapshot>,
        vis: LayerVisibility,
        weight_scale: f64,
        use_colors: bool,
    },
}

enum WorkerEvent {
    Health {
        plasticity_ok: bool,
        affinity_ok: bool,
    },
    StatusNotice {
        zh: String,
        en: String,
    },
    Captured(Result<LineArtSnapshot, String>),
    LivePreviewReady(Result<LineArtSnapshot, String>),
    CameraSynced(Result<String, String>),
    AffinityExported(Result<String, String>),
}

struct PlastiLineApp {
    cmd_tx: Sender<WorkerCmd>,
    evt_rx: Receiver<WorkerEvent>,

    plasticity_connected: bool,
    affinity_connected: bool,
    always_on_top: bool,
    busy: bool,
    status_msg: String,
    status_is_error: bool,
    last_health_check: Instant,

    snapshots: Vec<LineArtSnapshot>,
    selected_idx: Option<usize>,
    live_preview: Option<LineArtSnapshot>,
    preview_busy: bool,
    multi_select_mode: bool,
    checked_ids: HashSet<String>,
    next_counter: usize,

    // Native Plasticity Export SVG Hidden Line Parameters (Right Upper Card)
    hlr_opts: HiddenLineOptions,
    sec_views: bool,
    sec_style: bool,
    sec_shaded: bool,
    sec_hidden: bool,
    sec_planar: bool,
    sec_radial: bool,
    sec_param: bool,
    sec_tolerance: bool,

    vis: LayerVisibility,
    weight_scale: f32,
    camera_sync_enabled: bool,
    paper_light_bg: bool,
    canvas_bg_mode: u8, // 0 = Dark (#08090C), 1 = Light Gray (#DCE0E8), 2 = Mid Gray (#B3B3B3)

    // Canvas pan/zoom
    zoom: f32,
    pan: Vec2,

    // Overall UI zoom, language, light/dark UI theme, sheet standard, DWM rounded corners & live-preview debounce
    ui_scale: f32,
    right_top_ratio: f32,
    is_zh: bool,
    light_theme: bool,
    sheet_standard: String,
    dwm_rounded_applied: bool,
    last_geom_sig: u64,
    pending_preview_at: Option<Instant>,
    shaded_tex_cache: HashMap<String, Vec<(egui::TextureHandle, [f64; 4])>>,
    pending_recent_fill_color: Option<([u8; 3], Instant)>,
    pending_style_save_at: Option<Instant>,
}

impl PlastiLineApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let args: Vec<String> = std::env::args().collect();
        let start_light = args.iter().any(|a| a == "--light");
        let start_en = args.iter().any(|a| a == "--en");
        let expand_all = args.iter().any(|a| a == "--expand-all");
        install_cjk_fonts(&cc.egui_ctx);
        apply_ui_theme(&cc.egui_ctx, start_light);

        let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCmd>();
        let (evt_tx, evt_rx) = mpsc::channel::<WorkerEvent>();
        let ctx_clone = cc.egui_ctx.clone();

        thread::spawn(move || {
            let mut plasticity = PlasticityClient::new();
            let mut affinity = AffinityClient::new();
            let wait_tx = evt_tx.clone();
            let wait_ctx = ctx_clone.clone();
            plasticity.set_wait_notifier(move |payload: &str| {
                let (cmd, rem) = payload.split_once('|').unwrap_or((payload, "10"));
                let cn_label = match cmd {
                    "move-item" | "move" => "移动",
                    "rotate-item" | "rotate" => "旋转",
                    "scale-item" | "scale" => "缩放",
                    "fillet" | "fillet-shell" => "倒圆角",
                    "extrude" => "拉伸",
                    "boolean" => "布尔运算",
                    _ => "编辑操作",
                };
                let _ = wait_tx.send(WorkerEvent::StatusNotice {
                    zh: format!("Plasticity 正在执行{}（{}），请按回车/右键确认或 Esc 取消（自动等待 {}s）...", cn_label, cmd, rem),
                    en: format!("Plasticity is busy ({}); confirm or press Esc — auto-waiting {}s...", cmd, rem),
                });
                wait_ctx.request_repaint();
            });

            while let Ok(cmd) = cmd_rx.recv() {
                match cmd {
                    WorkerCmd::CheckHealth => {
                        let p_ok = plasticity.ping_and_camera().is_ok();
                        let a_ok = affinity.is_mcp_online();
                        let _ = evt_tx.send(WorkerEvent::Health {
                            plasticity_ok: p_ok,
                            affinity_ok: a_ok,
                        });
                    }
                    WorkerCmd::Capture {
                        opts,
                        snapshot_index,
                    } => {
                        let res = plasticity.capture_native_hidden_lines(&opts, snapshot_index);
                        let _ = evt_tx.send(WorkerEvent::Captured(res));
                    }
                    WorkerCmd::LivePreview { mut opts } => {
                        // Coalesce rapid view toggles so only the latest multi-view combination runs
                        while let Ok(next) = cmd_rx.try_recv() {
                            match next {
                                WorkerCmd::LivePreview { opts: newer } => opts = newer,
                                WorkerCmd::Capture { opts: co, snapshot_index } => {
                                    let r = plasticity.capture_native_hidden_lines(&co, snapshot_index);
                                    let _ = evt_tx.send(WorkerEvent::Captured(r));
                                }
                                WorkerCmd::CaptureSheet { opts: co, sheet_standard, snapshot_index } => {
                                    let r = plasticity.capture_engineering_sheet(&co, &sheet_standard, snapshot_index);
                                    let _ = evt_tx.send(WorkerEvent::Captured(r));
                                }
                                WorkerCmd::ExportAffinity { snapshots, vis, weight_scale, use_colors } => {
                                    let r = affinity.export_snapshots(&snapshots, &vis, weight_scale, use_colors);
                                    let _ = evt_tx.send(WorkerEvent::AffinityExported(r));
                                }
                                WorkerCmd::CheckHealth => {
                                    let p_ok = plasticity.ping_and_camera().is_ok();
                                    let a_ok = affinity.is_mcp_online();
                                    let _ = evt_tx.send(WorkerEvent::Health { plasticity_ok: p_ok, affinity_ok: a_ok });
                                }
                                WorkerCmd::SyncCamera { view_mode, cam } => {
                                    let r = plasticity.sync_camera(&view_mode, &cam);
                                    let _ = evt_tx.send(WorkerEvent::CameraSynced(r));
                                }
                            }
                        }
                        let res = plasticity.capture_native_hidden_lines(&opts, 0);
                        let _ = evt_tx.send(WorkerEvent::LivePreviewReady(res));
                    }
                    WorkerCmd::CaptureSheet {
                        opts,
                        sheet_standard,
                        snapshot_index,
                    } => {
                        let res = plasticity.capture_engineering_sheet(&opts, &sheet_standard, snapshot_index);
                        let _ = evt_tx.send(WorkerEvent::Captured(res));
                    }
                    WorkerCmd::SyncCamera { mut view_mode, mut cam } => {
                        // Coalesce burst clicks on snapshot cards so only the latest camera target runs
                        let mut deferred = Vec::new();
                        while let Ok(next) = cmd_rx.try_recv() {
                            match next {
                                WorkerCmd::SyncCamera { view_mode: vm, cam: c } => {
                                    view_mode = vm;
                                    cam = c;
                                }
                                other => deferred.push(other),
                            }
                        }
                        let res = plasticity.sync_camera(&view_mode, &cam);
                        let _ = evt_tx.send(WorkerEvent::CameraSynced(res));
                        for other in deferred {
                            match other {
                                WorkerCmd::CheckHealth => {
                                    let p_ok = plasticity.ping_and_camera().is_ok();
                                    let a_ok = affinity.is_mcp_online();
                                    let _ = evt_tx.send(WorkerEvent::Health {
                                        plasticity_ok: p_ok,
                                        affinity_ok: a_ok,
                                    });
                                }
                                WorkerCmd::Capture {
                                    opts,
                                    snapshot_index,
                                } => {
                                    let res = plasticity.capture_native_hidden_lines(&opts, snapshot_index);
                                    let _ = evt_tx.send(WorkerEvent::Captured(res));
                                }
                                WorkerCmd::LivePreview { opts } => {
                                    let res = plasticity.capture_native_hidden_lines(&opts, 0);
                                    let _ = evt_tx.send(WorkerEvent::LivePreviewReady(res));
                                }
                                WorkerCmd::CaptureSheet {
                                    opts,
                                    sheet_standard,
                                    snapshot_index,
                                } => {
                                    let res = plasticity.capture_engineering_sheet(&opts, &sheet_standard, snapshot_index);
                                    let _ = evt_tx.send(WorkerEvent::Captured(res));
                                }
                                WorkerCmd::ExportAffinity {
                                    snapshots,
                                    vis,
                                    weight_scale,
                                    use_colors,
                                } => {
                                    let res = affinity.export_snapshots(&snapshots, &vis, weight_scale, use_colors);
                                    let _ = evt_tx.send(WorkerEvent::AffinityExported(res));
                                }
                                WorkerCmd::SyncCamera { .. } => {}
                            }
                        }
                    }
                    WorkerCmd::ExportAffinity {
                        snapshots,
                        vis,
                        weight_scale,
                        use_colors,
                    } => {
                        let res = affinity.export_snapshots(&snapshots, &vis, weight_scale, use_colors);
                        let _ = evt_tx.send(WorkerEvent::AffinityExported(res));
                    }
                }
                ctx_clone.request_repaint();
            }
        });

        let snapshots = load_snapshots();
        let selected_idx = if snapshots.is_empty() { None } else { Some(0) };
        let next_counter = snapshots.len() + 1;

        let _ = cmd_tx.send(WorkerCmd::CheckHealth);

        let mut hlr_opts = HiddenLineOptions::default();
        hlr_opts.apply_style_prefs(&load_style_prefs());
        let mut initial_bg_mode: u8 = if start_light || hlr_opts.silhouette_fill_enabled { 1 } else { 0 };
        if let Some(st) = selected_idx.and_then(|i| snapshots.get(i)).and_then(|s| s.color_style.clone()) {
            hlr_opts.use_colors = st.use_colors;
            hlr_opts.visible_color = st.visible_color;
            hlr_opts.silhouette_color = st.silhouette_color;
            hlr_opts.smooth_color = st.smooth_color;
            hlr_opts.dark_visible_color = st.dark_visible_color;
            hlr_opts.dark_silhouette_color = st.dark_silhouette_color;
            hlr_opts.dark_smooth_color = st.dark_smooth_color;
            hlr_opts.silhouette_fill_enabled = st.silhouette_fill_enabled;
            hlr_opts.silhouette_fill_color = st.silhouette_fill_color;
            initial_bg_mode = st.bg_mode();
        }
        let initial_light_bg = initial_bg_mode != 0;
        let last_geom_sig = hlr_geom_signature(&hlr_opts);

        Self {
            cmd_tx,
            evt_rx,
            plasticity_connected: false,
            affinity_connected: false,
            always_on_top: false,
            busy: false,
            status_msg: if start_en {
                "Ready · Orbit in Plasticity 3D or toggle Standard Views".to_string()
            } else {
                "就绪 · 旋转 Plasticity 3D 视角后点击生成线稿".to_string()
            },
            status_is_error: false,
            last_health_check: Instant::now(),
            snapshots,
            selected_idx,
            live_preview: None,
            preview_busy: false,
            multi_select_mode: false,
            checked_ids: HashSet::new(),
            next_counter,
            hlr_opts,
            sec_views: !expand_all,
            sec_style: !expand_all,
            sec_shaded: expand_all,
            sec_hidden: true,
            sec_planar: expand_all,
            sec_radial: expand_all,
            sec_param: expand_all,
            sec_tolerance: true,
            vis: LayerVisibility::default(),
            weight_scale: 1.0,
            camera_sync_enabled: true,
            paper_light_bg: initial_light_bg,
            canvas_bg_mode: initial_bg_mode,
            zoom: 1.0,
            pan: Vec2::ZERO,
            ui_scale: 1.0,
            right_top_ratio: 0.60,
            is_zh: !start_en,
            light_theme: start_light,
            sheet_standard: "ISO_A3".to_string(),
            dwm_rounded_applied: false,
            last_geom_sig,
            pending_preview_at: None,
            shaded_tex_cache: HashMap::new(),
            pending_recent_fill_color: None,
            pending_style_save_at: None,
        }
    }

    fn palette(&self) -> UiPalette {
        if self.light_theme { UiPalette::light() } else { UiPalette::dark() }
    }

    fn poll_events(&mut self) {
        while let Ok(evt) = self.evt_rx.try_recv() {
            match evt {
                WorkerEvent::Health {
                    plasticity_ok,
                    affinity_ok,
                } => {
                    self.plasticity_connected = plasticity_ok;
                    self.affinity_connected = affinity_ok;
                }
                WorkerEvent::StatusNotice { zh, en } => {
                    self.status_msg = if self.is_zh { zh } else { en };
                    self.status_is_error = false;
                }
                WorkerEvent::Captured(res) => {
                    self.busy = false;
                    match res {
                        Ok(mut snap) => {
                            snap.color_style = Some(self.current_color_style());
                            let disp_name = display_snap_name(&snap.name, self.is_zh);
                            let msg = if self.is_zh {
                                let scope = match snap.selection_mode.as_str() {
                                    "selected" => "仅选中",
                                    "isolated" => "仅独显",
                                    _ => "全部可见",
                                };
                                format!(
                                    "已生成 {}（{} {} 个物体 · {} 条路径，已绑定当前3D相机）",
                                    disp_name, scope, snap.body_count, snap.layers.total_polylines()
                                )
                            } else {
                                let scope = if snap.selection_mode == "selected" { "selected" } else { "visible" };
                                format!(
                                    "Generated {} ({} {} bodies · {} paths, 3D camera bound)",
                                    disp_name, scope, snap.body_count, snap.layers.total_polylines()
                                )
                            };
                            self.snapshots.insert(0, snap);
                            self.selected_idx = Some(0);
                            self.next_counter += 1;
                            self.zoom = 1.0;
                            self.pan = Vec2::ZERO;
                            save_snapshots(&self.snapshots);
                            self.plasticity_connected = true;
                            self.status_msg = msg;
                            self.status_is_error = false;
                            self.live_preview = None;
                        }
                        Err(e) => {
                            self.status_msg = e;
                            self.status_is_error = true;
                        }
                    }
                }
                WorkerEvent::LivePreviewReady(res) => {
                    self.preview_busy = false;
                    match res {
                        Ok(snap) => {
                            self.plasticity_connected = true;
                            let n_views = self.hlr_opts.selected_views.len();
                            self.status_msg = if self.is_zh {
                                if n_views == 0 {
                                    format!("实时预览已更新 · 当前视角 ({} 条路径)", snap.layers.total_polylines())
                                } else {
                                    format!("实时预览已更新 · {} 视图组合 ({} 条路径)", n_views, snap.layers.total_polylines())
                                }
                            } else if n_views == 0 {
                                format!("Live preview updated · Current View ({} paths)", snap.layers.total_polylines())
                            } else {
                                format!("Live preview updated · {} views ({} paths)", n_views, snap.layers.total_polylines())
                            };
                            self.status_is_error = false;
                            self.live_preview = Some(snap);
                            self.zoom = 1.0;
                            self.pan = Vec2::ZERO;
                        }
                        Err(e) => {
                            self.status_msg = e;
                            self.status_is_error = true;
                        }
                    }
                }
                WorkerEvent::CameraSynced(res) => match res {
                    Ok(msg) => {
                        self.plasticity_connected = true;
                        self.status_msg = if self.is_zh {
                            msg
                        } else {
                            "3D camera synced to selected snapshot".to_string()
                        };
                        self.status_is_error = false;
                    }
                    Err(e) => {
                        self.status_msg = e;
                        self.status_is_error = true;
                    }
                },
                WorkerEvent::AffinityExported(res) => {
                    self.busy = false;
                    match res {
                        Ok(msg) => {
                            if !msg.contains("SVG") {
                                self.affinity_connected = true;
                            }
                            self.status_msg = if self.is_zh {
                                msg
                            } else {
                                "Exported to Affinity successfully".to_string()
                            };
                            self.status_is_error = false;
                        }
                        Err(e) => {
                            self.status_msg = e;
                            self.status_is_error = true;
                        }
                    }
                }
            }
        }
    }

    fn select_snapshot(&mut self, idx: usize, force_sync: bool) {
        if idx >= self.snapshots.len() {
            return;
        }
        self.live_preview = None;
        self.selected_idx = Some(idx);
        self.load_style_from_snapshot(idx);
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
        if force_sync || self.camera_sync_enabled {
            let snap = &self.snapshots[idx];
            let _ = self.cmd_tx.send(WorkerCmd::SyncCamera {
                view_mode: snap.view_mode.clone(),
                cam: snap.camera.clone(),
            });
        }
    }

    fn delete_snapshot(&mut self, idx: usize) {
        if idx >= self.snapshots.len() {
            return;
        }
        let removed = self.snapshots.remove(idx);
        self.checked_ids.remove(&removed.id);
        save_snapshots(&self.snapshots);
        if self.snapshots.is_empty() {
            self.selected_idx = None;
            self.multi_select_mode = false;
        } else if let Some(sel) = self.selected_idx {
            if sel == idx {
                self.selected_idx = Some(idx.min(self.snapshots.len() - 1));
            } else if sel > idx {
                self.selected_idx = Some(sel - 1);
            }
        }
        if let Some(sel) = self.selected_idx {
            self.load_style_from_snapshot(sel);
        }
        let disp = display_snap_name(&removed.name, self.is_zh);
        self.status_msg = if self.is_zh {
            format!("已删除 {}", disp)
        } else {
            format!("Deleted {}", disp)
        };
        self.status_is_error = false;
    }

    fn delete_checked_snapshots(&mut self) {
        if self.checked_ids.is_empty() {
            return;
        }
        let before = self.snapshots.len();
        let active_id = self
            .selected_idx
            .and_then(|i| self.snapshots.get(i))
            .map(|s| s.id.clone());
        self.snapshots.retain(|s| !self.checked_ids.contains(&s.id));
        let removed_count = before - self.snapshots.len();
        self.checked_ids.clear();
        save_snapshots(&self.snapshots);
        if self.snapshots.is_empty() {
            self.selected_idx = None;
            self.multi_select_mode = false;
        } else if let Some(aid) = active_id {
            self.selected_idx = self
                .snapshots
                .iter()
                .position(|s| s.id == aid)
                .or(Some(0));
        } else {
            self.selected_idx = Some(0);
        }
        self.status_msg = if self.is_zh {
            format!("已批量删除 {} 张线稿", removed_count)
        } else {
            format!("Deleted {} snapshots", removed_count)
        };
        self.status_is_error = false;
    }

    fn checked_snapshots_in_order(&self) -> Vec<LineArtSnapshot> {
        self.snapshots
            .iter()
            .filter(|s| self.checked_ids.contains(&s.id))
            .cloned()
            .collect()
    }

    fn trigger_live_preview(&mut self) {
        self.preview_busy = true;
        let _ = self.cmd_tx.send(WorkerCmd::LivePreview {
            opts: self.hlr_opts.clone(),
        });
    }

    fn trigger_capture(&mut self) {
        if self.busy {
            return;
        }
        // If a multi-view live preview is already rendered and idle, save it directly to the left gallery!
        if !self.preview_busy && !self.hlr_opts.selected_views.is_empty() {
            if let Some(mut snap) = self.live_preview.take() {
                let idx = self.next_counter;
                self.next_counter += 1;
                snap.id = format!(
                    "snap_{}_{}",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis(),
                    idx
                );
                let label = if self.hlr_opts.selected_views.len() == 1 {
                    snap.name.split('·').nth(1).unwrap_or("标准视图").trim().to_string()
                } else {
                    format!("{}视图组合", self.hlr_opts.selected_views.len())
                };
                snap.name = format!("线稿 #{} · {}", idx, label);
                let disp = display_snap_name(&snap.name, self.is_zh);
                let msg = if self.is_zh {
                    format!("已保存 {} 到左侧列表 ({} 条路径)", disp, snap.layers.total_polylines())
                } else {
                    format!("Saved {} to gallery ({} paths)", disp, snap.layers.total_polylines())
                };
                snap.color_style = Some(self.current_color_style());
                self.snapshots.insert(0, snap);
                self.selected_idx = Some(0);
                save_snapshots(&self.snapshots);
                self.status_msg = msg;
                self.status_is_error = false;
                return;
            }
        }
        self.busy = true;
        self.status_msg = tr(
            self.is_zh,
            "正在后台静默运行 Plasticity 原生 Export Hidden Line...",
            "Running native Plasticity Export Hidden Line silently...",
        )
        .to_string();
        self.status_is_error = false;
        let _ = self.cmd_tx.send(WorkerCmd::Capture {
            opts: self.hlr_opts.clone(),
            snapshot_index: self.next_counter,
        });
    }

    fn trigger_capture_sheet(&mut self) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.status_msg = if self.is_zh {
            format!("正在后台生成 {} 四视图 2D 工程图幅...", self.sheet_standard.replace('_', " "))
        } else {
            format!("Generating {} 4-view 2D engineering sheet...", self.sheet_standard.replace('_', " "))
        };
        self.status_is_error = false;
        let _ = self.cmd_tx.send(WorkerCmd::CaptureSheet {
            opts: self.hlr_opts.clone(),
            sheet_standard: self.sheet_standard.clone(),
            snapshot_index: self.next_counter,
        });
    }

    fn trigger_export_affinity(&mut self) {
        if self.busy {
            return;
        }
        let batch = self.checked_snapshots_in_order();
        let targets = if !batch.is_empty() {
            batch
        } else if let Some(ref lp) = self.live_preview {
            vec![lp.clone()]
        } else if let Some(idx) = self.selected_idx {
            vec![self.snapshots[idx].clone()]
        } else {
            self.status_msg = tr(self.is_zh, "请先捕捉或选择线稿", "Please capture or select a sketch first").to_string();
            self.status_is_error = true;
            return;
        };
        self.busy = true;
        self.status_msg = if targets.len() == 1 {
            let disp = display_snap_name(&targets[0].name, self.is_zh);
            if self.is_zh {
                format!("正在推送 {} 到 Affinity 原生矢量图层...", disp)
            } else {
                format!("Sending {} to Affinity vector layers...", disp)
            }
        } else if self.is_zh {
            format!("正在批量推送 {} 张线稿到 Affinity 网格排版...", targets.len())
        } else {
            format!("Batch exporting {} sketches to Affinity...", targets.len())
        };
        self.status_is_error = false;
        let _ = self.cmd_tx.send(WorkerCmd::ExportAffinity {
            snapshots: targets,
            vis: self.effective_vis(),
            weight_scale: self.weight_scale as f64,
            use_colors: self.hlr_opts.use_colors,
        });
    }

    fn set_canvas_bg_mode(&mut self, mode: u8) {
        // Two modes only: 0 = Dark (#08090C), 1 = Light Gray (#DCE0E8)
        self.canvas_bg_mode = if mode == 0 { 0 } else { 1 };
        self.paper_light_bg = self.canvas_bg_mode != 0;
    }

    fn current_color_style(&self) -> SnapshotColorStyle {
        SnapshotColorStyle {
            light_bg: self.paper_light_bg,
            canvas_bg_mode: Some(self.canvas_bg_mode),
            use_colors: self.hlr_opts.use_colors,
            visible_color: self.hlr_opts.visible_color,
            silhouette_color: self.hlr_opts.silhouette_color,
            smooth_color: self.hlr_opts.smooth_color,
            dark_visible_color: self.hlr_opts.dark_visible_color,
            dark_silhouette_color: self.hlr_opts.dark_silhouette_color,
            dark_smooth_color: self.hlr_opts.dark_smooth_color,
            silhouette_fill_enabled: self.hlr_opts.silhouette_fill_enabled,
            silhouette_fill_color: self.hlr_opts.silhouette_fill_color,
        }
    }

    fn save_style_to_selected_snapshot(&mut self) {
        if self.live_preview.is_some() {
            return;
        }
        if let Some(idx) = self.selected_idx {
            let st = self.current_color_style();
            if let Some(snap) = self.snapshots.get_mut(idx) {
                snap.color_style = Some(st);
                save_snapshots(&self.snapshots);
            }
        }
    }

    fn load_style_from_snapshot(&mut self, idx: usize) {
        if let Some(st) = self.snapshots.get(idx).and_then(|s| s.color_style.clone()) {
            self.set_canvas_bg_mode(st.bg_mode());
            self.hlr_opts.use_colors = st.use_colors;
            self.hlr_opts.visible_color = st.visible_color;
            self.hlr_opts.silhouette_color = st.silhouette_color;
            self.hlr_opts.smooth_color = st.smooth_color;
            self.hlr_opts.dark_visible_color = st.dark_visible_color;
            self.hlr_opts.dark_silhouette_color = st.dark_silhouette_color;
            self.hlr_opts.dark_smooth_color = st.dark_smooth_color;
            self.hlr_opts.silhouette_fill_enabled = st.silhouette_fill_enabled;
            self.hlr_opts.silhouette_fill_color = st.silhouette_fill_color;
        }
    }

    fn effective_vis(&self) -> LayerVisibility {
        LayerVisibility {
            silhouette: self.vis.silhouette,
            sharp: self.vis.sharp,
            smooth: self.vis.smooth,
            hidden: self.vis.hidden,
            silhouette_fill: if self.hlr_opts.silhouette_fill_enabled {
                Some(self.hlr_opts.silhouette_fill_color)
            } else {
                None
            },
            visible_color: self.hlr_opts.visible_color,
            silhouette_color: self.hlr_opts.silhouette_color,
            smooth_color: self.hlr_opts.smooth_color,
            visible_stroke: self.hlr_opts.visible_stroke as f64,
            silhouette_stroke: self.hlr_opts.silhouette_stroke as f64,
            hidden_stroke: self.hlr_opts.hidden_stroke as f64,
        }
    }

    fn export_local_svg(&mut self) {
        let batch = self.checked_snapshots_in_order();
        let targets = if !batch.is_empty() {
            batch
        } else if let Some(ref lp) = self.live_preview {
            vec![lp.clone()]
        } else if let Some(idx) = self.selected_idx {
            vec![self.snapshots[idx].clone()]
        } else {
            self.status_msg = tr(self.is_zh, "请先选择一张线稿", "Please select a sketch first").to_string();
            self.status_is_error = true;
            return;
        };
        let dir = std::env::var("USERPROFILE")
            .map(|p| std::path::PathBuf::from(p).join("Desktop"))
            .unwrap_or_else(|_| std::path::PathBuf::from("."));
        let mut ok_count = 0usize;
        let mut last_name = String::new();
        let eff_vis = self.effective_vis();
        for snap in &targets {
            let svg = build_svg(
                snap,
                &eff_vis,
                self.weight_scale as f64,
                1920.0,
                1080.0,
                self.hlr_opts.use_colors,
            );
            let file = dir.join(format!("{}.svg", snap.id));
            match std::fs::write(&file, svg) {
                Ok(_) => {
                    ok_count += 1;
                    last_name = file
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();
                }
                Err(e) => {
                    self.status_msg = if self.is_zh {
                        format!("导出 SVG 失败: {}", e)
                    } else {
                        format!("SVG export failed: {}", e)
                    };
                    self.status_is_error = true;
                    return;
                }
            }
        }
        self.status_msg = if ok_count == 1 {
            if self.is_zh {
                format!("已导出分层 SVG 至桌面: {}", last_name)
            } else {
                format!("Exported layered SVG to Desktop: {}", last_name)
            }
        } else if self.is_zh {
            format!("已批量导出 {} 份分层 SVG 至桌面", ok_count)
        } else {
            format!("Exported {} layered SVGs to Desktop", ok_count)
        };
        self.status_is_error = false;
    }

    fn draw_titlebar(&mut self, ctx: &egui::Context) {
        let pal = self.palette();
        let zh = self.is_zh;
        egui::TopBottomPanel::top("custom_titlebar")
            .exact_height(44.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::none()
                    .fill(pal.titlebar)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(14.0, 0.0)),
            )
            .show(ctx, |ui| {
                let title_rect = ui.max_rect();
                let drag_resp = ui.interact(title_rect, ui.id().with("titlebar_drag"), Sense::click_and_drag());
                if drag_resp.double_clicked() {
                    let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
                } else if drag_resp.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }

                let compact_bar = title_rect.width() < 960.0;
                ui.horizontal_centered(|ui| {
                    // Geometric 3D wireframe app logo + brand title
                    let (logo_rect, _) = ui.allocate_exact_size(Vec2::new(18.0, 18.0), Sense::hover());
                    paint_icon(ui.painter(), logo_rect.center(), 16.0, IconKind::AppLogo, pal.text_primary);
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(if compact_bar { "PLASTILINE" } else { "P L A S T I L I N E" })
                            .size(13.0)
                            .strong()
                            .color(pal.text_primary),
                    );
                    ui.add_space(if compact_bar { 6.0 } else { 12.0 });
                    status_pill(
                        ui,
                        self.plasticity_connected,
                        "Plasticity",
                        zh,
                        !compact_bar,
                        "Plasticity 27.1 MCP (127.0.0.1:8982)",
                    );
                    ui.add_space(4.0);
                    status_pill(
                        ui,
                        self.affinity_connected,
                        "Affinity",
                        zh,
                        !compact_bar,
                        if self.affinity_connected {
                            tr(zh, "Affinity 3.3.3 MCP (localhost:6767) 已连接", "Affinity 3.3.3 MCP (localhost:6767) Connected")
                        } else {
                            tr(zh, "Affinity MCP 已断开（导出时将自动使用分层 SVG 直开模式）", "Affinity MCP Offline (will launch layered SVG directly)")
                        },
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if titlebar_win_btn(ui, IconKind::WinClose, true).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if titlebar_win_btn(ui, IconKind::WinMax, false).clicked() {
                            let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
                        }
                        if titlebar_win_btn(ui, IconKind::WinMin, false).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                        ui.add_space(4.0);
                        let pin_color = if self.always_on_top { ACCENT_AMBER } else { pal.text_muted };
                        let pin_fill = if self.always_on_top {
                            Color32::from_rgba_unmultiplied(245, 158, 11, 24)
                        } else {
                            Color32::TRANSPARENT
                        };
                        let pin_border = if self.always_on_top { Some(Color32::from_rgb(120, 82, 20)) } else { None };
                        if compact_icon_pill(ui, Some(IconKind::Pin), if compact_bar { "" } else { tr(zh, "置顶", "Pin") }, pin_color, pin_fill, pin_border, 24.0)
                            .on_hover_text(tr(zh, "切换窗口置顶", "Toggle Always on Top"))
                            .clicked()
                        {
                            self.always_on_top = !self.always_on_top;
                            let level = if self.always_on_top {
                                egui::WindowLevel::AlwaysOnTop
                            } else {
                                egui::WindowLevel::Normal
                            };
                            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
                        }
                        ui.add_space(2.0);
                        if compact_icon_pill(ui, Some(IconKind::Refresh), if compact_bar { "" } else { tr(zh, "重连", "Ping") }, pal.text_muted, Color32::TRANSPARENT, None, 24.0)
                            .on_hover_text(tr(zh, "重新检测连接状态", "Re-check MCP status"))
                            .clicked()
                        {
                            let _ = self.cmd_tx.send(WorkerCmd::CheckHealth);
                        }
                        ui.add_space(3.0);
                        // Overall UI Light / Dark theme toggle
                        if compact_icon_pill(
                            ui,
                            Some(if self.light_theme { IconKind::Sun } else { IconKind::Moon }),
                            if compact_bar { "" } else if self.light_theme { tr(zh, "浅色", "Light") } else { tr(zh, "深色", "Dark") },
                            pal.text_primary,
                            pal.well,
                            Some(pal.border),
                            22.0,
                        )
                        .on_hover_text(tr(zh, "切换整体界面深色 / 浅色主题", "Toggle Overall Dark / Light UI Theme"))
                        .clicked()
                        {
                            self.light_theme = !self.light_theme;
                            self.set_canvas_bg_mode(if self.light_theme { 1 } else { 0 });
                            apply_ui_theme(ctx, self.light_theme);
                        }
                        ui.add_space(3.0);
                        // Pure CN / EN switch button
                        if compact_icon_pill(
                            ui,
                            None,
                            if zh { "EN" } else { "中文" },
                            if self.light_theme { Color32::from_rgb(13, 148, 136) } else { ACCENT_TEAL },
                            Color32::from_rgba_unmultiplied(52, 211, 153, 20),
                            Some(Color32::from_rgba_unmultiplied(52, 211, 153, 65)),
                            22.0,
                        )
                        .on_hover_text(tr(zh, "切换为纯英文界面", "Switch to Chinese UI"))
                        .clicked()
                        {
                            self.is_zh = !self.is_zh;
                            self.status_msg = tr(
                                self.is_zh,
                                "已切换为中文界面",
                                "Switched to English UI",
                            )
                            .to_string();
                        }
                        ui.add_space(4.0);
                        // Compact UI scale controls (- 100% +)
                        if compact_icon_pill(ui, None, "+", pal.text_muted, pal.well, Some(pal.border), 22.0)
                            .on_hover_text(tr(zh, "放大界面 (Ctrl + 滚轮)", "Zoom In UI (Ctrl + Wheel)"))
                            .clicked()
                        {
                            self.ui_scale = (self.ui_scale + 0.1).clamp(0.70, 1.60);
                        }
                        ui.add_space(2.0);
                        if compact_icon_pill(
                            ui,
                            None,
                            &format!("{:.0}%", self.ui_scale * 100.0),
                            if (self.ui_scale - 1.0).abs() > 0.01 { ACCENT_AMBER } else { pal.text_muted },
                            pal.well,
                            Some(pal.border),
                            22.0,
                        )
                        .on_hover_text(tr(zh, "重置界面缩放到 100% (Ctrl + 0)", "Reset UI Zoom to 100% (Ctrl + 0)"))
                        .clicked()
                        {
                            self.ui_scale = 1.0;
                        }
                        ui.add_space(2.0);
                        if compact_icon_pill(ui, None, "-", pal.text_muted, pal.well, Some(pal.border), 22.0)
                            .on_hover_text(tr(zh, "缩小界面 (Ctrl + 滚轮)", "Zoom Out UI (Ctrl + Wheel)"))
                            .clicked()
                        {
                            self.ui_scale = (self.ui_scale - 0.1).clamp(0.70, 1.60);
                        }
                    });
                });
            });
    }

    fn draw_gallery_sidebar(&mut self, ui: &mut egui::Ui) {
        let pal = self.palette();
        let zh = self.is_zh;
        egui::Frame::none()
            .fill(pal.card)
            .rounding(Rounding::same(14.0_f32))
            .stroke(Stroke::NONE)
            .inner_margin(egui::Margin::same(10.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(ui.available_height());

                let avail_w = ui.available_width();
                let compact_hdr = avail_w < 195.0;
                let right_slot_w = if self.snapshots.is_empty() {
                    0.0
                } else if compact_hdr {
                    58.0
                } else {
                    94.0
                };

                // Header row: icon + truncated title + right-aligned Multi-Select + Clear (zero overlap!)
                ui.horizontal(|ui| {
                    let left_w = (avail_w - right_slot_w - 4.0).max(40.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(left_w, 22.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let (ic_r, _) = ui.allocate_exact_size(Vec2::new(14.0, 22.0), Sense::hover());
                            paint_icon(ui.painter(), ic_r.center(), 12.5, IconKind::Gallery, pal.text_muted);
                            let hdr_txt = if zh {
                                format!("线稿存储 ({})", self.snapshots.len())
                            } else {
                                format!("Gallery ({})", self.snapshots.len())
                            };
                            let font_sz = if left_w < 96.0 { 11.0 } else { 12.0 };
                            ui.add(
                                egui::Label::new(
                                    RichText::new(hdr_txt)
                                        .size(font_sz)
                                        .strong()
                                        .color(pal.text_primary),
                                )
                                .truncate(),
                            );
                        },
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !self.snapshots.is_empty() {
                            if compact_icon_pill(
                                ui,
                                Some(IconKind::Trash),
                                "",
                                pal.text_muted,
                                Color32::TRANSPARENT,
                                None,
                                22.0,
                            )
                            .on_hover_text(tr(zh, "清空全部线稿", "Clear All Sketches"))
                            .clicked()
                            {
                                self.snapshots.clear();
                                self.selected_idx = None;
                                self.checked_ids.clear();
                                self.multi_select_mode = false;
                                save_snapshots(&self.snapshots);
                                self.status_msg = tr(zh, "已清空线稿列表", "Gallery cleared").to_string();
                                self.status_is_error = false;
                            }
                            ui.add_space(2.0);
                            let ms_active = self.multi_select_mode || !self.checked_ids.is_empty();
                            let ms_label = if compact_hdr {
                                ""
                            } else if ms_active {
                                tr(zh, "完成", "Done")
                            } else {
                                tr(zh, "多选", "Select")
                            };
                            if compact_icon_pill(
                                ui,
                                Some(IconKind::CheckSquare),
                                ms_label,
                                if ms_active { Color32::from_rgb(13, 14, 16) } else { pal.text_primary },
                                if ms_active { ACCENT_AMBER } else { pal.pill_active },
                                None,
                                22.0,
                            )
                            .on_hover_text(tr(zh, "多选批量导出或删除", "Multi-select for batch export or delete"))
                            .clicked()
                            {
                                if ms_active {
                                    self.multi_select_mode = false;
                                    self.checked_ids.clear();
                                } else {
                                    self.multi_select_mode = true;
                                }
                            }
                        }
                    });
                });

                // Batch action bar when multi-select is active or items are checked
                if (self.multi_select_mode || !self.checked_ids.is_empty()) && !self.snapshots.is_empty() {
                    ui.add_space(6.0);
                    egui::Frame::none()
                        .fill(pal.well)
                        .rounding(Rounding::same(8.0_f32))
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .inner_margin(egui::Margin::symmetric(8.0, 6.0))
                        .show(ui, |ui| {
                            let all_checked = self.checked_ids.len() == self.snapshots.len();
                            let checked_cnt = self.checked_ids.len();
                            ui.horizontal(|ui| {
                                if compact_icon_pill(
                                    ui,
                                    None,
                                    if all_checked {
                                        tr(zh, "取消全选", "None")
                                    } else {
                                        tr(zh, "全选", "All")
                                    },
                                    pal.text_primary,
                                    pal.pill_active,
                                    None,
                                    22.0,
                                )
                                .clicked()
                                {
                                    if all_checked {
                                        self.checked_ids.clear();
                                    } else {
                                        for s in &self.snapshots {
                                            self.checked_ids.insert(s.id.clone());
                                        }
                                    }
                                }
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    let del_enabled = checked_cnt > 0;
                                    let del_lbl = if zh {
                                        format!("删除({})", checked_cnt)
                                    } else {
                                        format!("Del({})", checked_cnt)
                                    };
                                    let resp = compact_icon_pill(
                                        ui,
                                        Some(IconKind::Trash),
                                        &del_lbl,
                                        if del_enabled { Color32::WHITE } else { pal.text_muted },
                                        if del_enabled {
                                            Color32::from_rgb(185, 28, 28)
                                        } else {
                                            pal.pill_active
                                        },
                                        None,
                                        22.0,
                                    );
                                    if del_enabled && resp.clicked() {
                                        self.delete_checked_snapshots();
                                    }
                                });
                            });
                        });
                }

                ui.add_space(6.0);

                if self.snapshots.is_empty() {
                    ui.add_space(32.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(tr(zh, "暂无线稿记录", "No sketches yet")).size(12.5).color(pal.text_muted));
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(tr(
                                zh,
                                "点击右侧「捕捉当前视角」\n生成并自动绑定3D相机",
                                "Click Capture on the right\nto save & bind 3D camera",
                            ))
                            .size(11.0)
                            .color(pal.text_muted),
                        );
                    });
                    return;
                }

                let mut click_select: Option<usize> = None;
                let mut dblclick_sync: Option<usize> = None;
                let mut click_toggle_check: Option<String> = None;
                let mut click_delete: Option<usize> = None;
                let ctrl_held = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
                let show_checks = self.multi_select_mode || !self.checked_ids.is_empty();

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let scroll_w = (ui.available_width() - 6.0).max(120.0);
                        let cols = if scroll_w >= 320.0 { 2 } else { 1 };
                        let gap = 8.0_f32;
                        let cell_w = if cols == 2 {
                            ((scroll_w - gap) * 0.5).floor().max(110.0)
                        } else {
                            scroll_w
                        };

                        let mut render_card = |ui: &mut egui::Ui, idx: usize, snap: &LineArtSnapshot| {
                            let is_sel = self.selected_idx == Some(idx);
                            let is_checked = self.checked_ids.contains(&snap.id);
                            let border = if is_checked && is_sel {
                                Stroke::new(1.8_f32, ACCENT_AMBER)
                            } else if is_checked {
                                Stroke::new(1.5_f32, ACCENT_PURPLE)
                            } else if is_sel {
                                Stroke::new(1.5_f32, ACCENT_AMBER)
                            } else {
                                Stroke::NONE
                            };
                            let fill = if is_checked {
                                if self.light_theme { Color32::from_rgb(238, 232, 255) } else { Color32::from_rgb(30, 25, 42) }
                            } else if is_sel {
                                if self.light_theme { Color32::from_rgb(245, 240, 230) } else { Color32::from_rgb(28, 30, 38) }
                            } else {
                                pal.well
                            };
                            let disp_name = display_snap_name(&snap.name, zh);

                            ui.push_id(&snap.id, |ui| {
                                egui::Frame::none()
                                    .fill(fill)
                                    .rounding(Rounding::same(10.0_f32))
                                    .stroke(border)
                                    .inner_margin(egui::Margin::same(8.0))
                                    .show(ui, |ui| {
                                        ui.set_width((cell_w - 16.0).max(80.0));
                                        let card_inner_w = ui.available_width();
                                        // Top row: [optional checkbox] + Truncated Name + fixed right × delete button (zero overlap!)
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 4.0;
                                            let cb_space = if show_checks { 22.0 } else { 0.0 };
                                            let title_w = (card_inner_w - cb_space - 26.0).max(36.0);
                                            if show_checks {
                                                let (cb_rect, cb_resp) = ui.allocate_exact_size(Vec2::new(18.0, 18.0), Sense::click());
                                                let p = ui.painter();
                                                p.rect_filled(
                                                    cb_rect,
                                                    Rounding::same(4.0),
                                                    if is_checked { ACCENT_PURPLE } else { pal.card },
                                                );
                                                p.rect_stroke(
                                                    cb_rect,
                                                    Rounding::same(4.0),
                                                    Stroke::new(1.0_f32, if is_checked { ACCENT_PURPLE } else { pal.text_muted }),
                                                );
                                                if is_checked {
                                                    p.line_segment(
                                                        [Pos2::new(cb_rect.left() + 4.5, cb_rect.center().y + 0.5), Pos2::new(cb_rect.center().x - 1.0, cb_rect.bottom() - 4.5)],
                                                        Stroke::new(1.7_f32, Color32::WHITE),
                                                    );
                                                    p.line_segment(
                                                        [Pos2::new(cb_rect.center().x - 1.0, cb_rect.bottom() - 4.5), Pos2::new(cb_rect.right() - 4.0, cb_rect.top() + 4.5)],
                                                        Stroke::new(1.7_f32, Color32::WHITE),
                                                    );
                                                }
                                                if cb_resp.clicked() {
                                                    click_toggle_check = Some(snap.id.clone());
                                                }
                                            }
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(title_w, 20.0),
                                                egui::Layout::left_to_right(egui::Align::Center),
                                                |ui| {
                                                    let title_resp = ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&disp_name)
                                                                .size(if title_w < 110.0 { 10.5 } else { 11.5 })
                                                                .strong()
                                                                .color(if is_sel || is_checked {
                                                                    pal.text_primary
                                                                } else {
                                                                    pal.text_muted
                                                                }),
                                                        )
                                                        .truncate()
                                                        .sense(Sense::click()),
                                                    );
                                                    if title_resp.double_clicked() {
                                                        dblclick_sync = Some(idx);
                                                    } else if title_resp.clicked() {
                                                        if self.multi_select_mode || ctrl_held {
                                                            click_toggle_check = Some(snap.id.clone());
                                                        } else {
                                                            click_select = Some(idx);
                                                        }
                                                    }
                                                },
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    let (del_rect, del_resp) = ui.allocate_exact_size(Vec2::new(20.0, 20.0), Sense::click());
                                                    let del_bg = if del_resp.hovered() {
                                                        Color32::from_rgba_unmultiplied(248, 113, 113, 55)
                                                    } else {
                                                        Color32::from_rgba_unmultiplied(248, 113, 113, 18)
                                                    };
                                                    ui.painter().rect_filled(del_rect, Rounding::same(5.0), del_bg);
                                                    paint_icon(ui.painter(), del_rect.center(), 9.0, IconKind::CloseSmall, ACCENT_RED);
                                                    if del_resp.on_hover_text(tr(zh, "删除此线稿", "Delete sketch")).clicked() {
                                                        click_delete = Some(idx);
                                                    }
                                                },
                                            );
                                        });

                                        ui.add_space(4.0);

                                        // Mini vector thumbnail (generous fill ratio + crisp fine strokes)
                                        let thumb_w = ui.available_width();
                                        let thumb_h = if cols == 2 {
                                            (thumb_w * 0.66).clamp(76.0, 148.0)
                                        } else {
                                            (thumb_w * 0.56).clamp(72.0, 195.0)
                                        };
                                        let thumb_size = Vec2::new(thumb_w, thumb_h);
                                        let (rect, resp) = ui.allocate_exact_size(thumb_size, Sense::click());
                                        let painter = ui.painter_at(rect);
                                        let (thumb_light_bg, thumb_opts_opt) = if let Some(ref st) = snap.color_style {
                                            let mut o = HiddenLineOptions::default();
                                            o.use_colors = st.use_colors;
                                            o.visible_color = st.visible_color;
                                            o.silhouette_color = st.silhouette_color;
                                            o.smooth_color = st.smooth_color;
                                            o.dark_visible_color = st.dark_visible_color;
                                            o.dark_silhouette_color = st.dark_silhouette_color;
                                            o.dark_smooth_color = st.dark_smooth_color;
                                            o.silhouette_fill_enabled = st.silhouette_fill_enabled;
                                            o.silhouette_fill_color = st.silhouette_fill_color;
                                            (st.bg_mode() != 0, Some(o))
                                        } else {
                                            (self.light_theme, None)
                                        };
                                        painter.rect_filled(
                                            rect,
                                            Rounding::same(6.0_f32),
                                            if thumb_light_bg {
                                                Color32::from_rgb(220, 224, 232)
                                            } else {
                                                Color32::from_rgb(8, 9, 12)
                                            },
                                        );
                                        paint_line_layers(
                                            &painter,
                                            rect.shrink(1.5),
                                            &snap.layers,
                                            &self.vis,
                                            thumb_light_bg,
                                            0.45,
                                            thumb_opts_opt.as_ref(),
                                        );
                                        if resp.double_clicked() {
                                            dblclick_sync = Some(idx);
                                        } else if resp.clicked() {
                                            if self.multi_select_mode || ctrl_held {
                                                click_toggle_check = Some(snap.id.clone());
                                            } else {
                                                click_select = Some(idx);
                                            }
                                        }

                                        ui.add_space(4.0);
                                        // Footer row: adaptive — hide timestamp when card is narrow so counts NEVER overlap
                                        let show_time = card_inner_w >= 178.0;
                                        let stats_txt = if zh {
                                            let scope_tag = if snap.selection_mode == "selected" {
                                                format!("选中{}体", snap.body_count)
                                            } else {
                                                format!("{}体", snap.body_count)
                                            };
                                            format!("{} · {}路径", scope_tag, snap.layers.total_polylines())
                                        } else {
                                            let scope_tag = if snap.selection_mode == "selected" {
                                                format!("Sel {}", snap.body_count)
                                            } else {
                                                format!("{}B", snap.body_count)
                                            };
                                            format!("{} · {} paths", scope_tag, snap.layers.total_polylines())
                                        };
                                        ui.horizontal(|ui| {
                                            if show_time {
                                                ui.allocate_ui_with_layout(
                                                    Vec2::new(56.0, 14.0),
                                                    egui::Layout::left_to_right(egui::Align::Center),
                                                    |ui| {
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(&snap.created_at)
                                                                    .size(9.5)
                                                                    .color(pal.text_muted),
                                                            )
                                                            .truncate(),
                                                        );
                                                    },
                                                );
                                            }
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(stats_txt)
                                                                .size(9.5)
                                                                .color(if is_sel {
                                                                    if self.light_theme { Color32::from_rgb(13, 148, 136) } else { ACCENT_TEAL }
                                                                } else {
                                                                    pal.text_muted
                                                                }),
                                                        )
                                                        .truncate(),
                                                    );
                                                },
                                            );
                                        });
                                    });
                            });
                        };

                        if cols == 2 {
                            let mut i = 0;
                            while i < self.snapshots.len() {
                                ui.horizontal_top(|ui| {
                                    ui.spacing_mut().item_spacing.x = gap;
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(cell_w, 0.0),
                                        egui::Layout::top_down(egui::Align::Min),
                                        |ui| {
                                            ui.set_max_width(cell_w);
                                            render_card(ui, i, &self.snapshots[i]);
                                        },
                                    );
                                    if i + 1 < self.snapshots.len() {
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(cell_w, 0.0),
                                            egui::Layout::top_down(egui::Align::Min),
                                            |ui| {
                                                ui.set_max_width(cell_w);
                                                render_card(ui, i + 1, &self.snapshots[i + 1]);
                                            },
                                        );
                                    }
                                });
                                ui.add_space(gap);
                                i += 2;
                            }
                        } else {
                            for (idx, snap) in self.snapshots.iter().enumerate() {
                                ui.allocate_ui_with_layout(
                                    Vec2::new(cell_w, 0.0),
                                    egui::Layout::top_down(egui::Align::Min),
                                    |ui| {
                                        ui.set_max_width(cell_w);
                                        render_card(ui, idx, snap);
                                    },
                                );
                                ui.add_space(gap);
                            }
                        }
                    });

                if let Some(d) = click_delete {
                    self.delete_snapshot(d);
                } else if let Some(ds) = dblclick_sync {
                    self.select_snapshot(ds, true);
                } else if let Some(cid) = click_toggle_check {
                    if !self.checked_ids.remove(&cid) {
                        self.checked_ids.insert(cid.clone());
                        if let Some(pos) = self.snapshots.iter().position(|s| s.id == cid) {
                            self.live_preview = None;
                            self.selected_idx = Some(pos);
                            self.load_style_from_snapshot(pos);
                        }
                    } else if let Some(pos) = self.snapshots.iter().position(|s| s.id == cid) {
                        // Even when unchecking, keep preview & its saved color synced if user clicked it
                        self.live_preview = None;
                        self.selected_idx = Some(pos);
                        self.load_style_from_snapshot(pos);
                    }
                } else if let Some(s) = click_select {
                    self.select_snapshot(s, false);
                }
            });
    }

    fn draw_preview_canvas(&mut self, ui: &mut egui::Ui) {
        let pal = self.palette();
        let zh = self.is_zh;
        let bg = if self.paper_light_bg {
            Color32::from_rgb(220, 224, 232) // Soft eye-care light gray canvas
        } else {
            pal.canvas_dark
        };
        egui::Frame::none()
            .fill(bg)
            .rounding(Rounding::same(14.0_f32))
            .stroke(Stroke::NONE)
            .inner_margin(egui::Margin::same(12.0))
            .show(ui, |ui| {
                let full_rect = ui.available_rect_before_wrap();
                let resp = ui.allocate_rect(full_rect, Sense::click_and_drag());

                // Mouse zoom & pan (ignore when Ctrl is held so Ctrl+Wheel zooms overall UI)
                if resp.hovered() {
                    let (scroll, ctrl_down) = ui.input(|i| (i.raw_scroll_delta.y, i.modifiers.ctrl || i.modifiers.command));
                    if !ctrl_down && scroll.abs() > 0.1 {
                        let factor = (1.0 + scroll * 0.0015).clamp(0.8, 1.25);
                        self.zoom = (self.zoom * factor).clamp(0.35, 6.0);
                    }
                }
                if resp.dragged() {
                    self.pan += resp.drag_delta();
                }

                let painter = ui.painter_at(full_rect);

                let active_snap = self
                    .live_preview
                    .as_ref()
                    .or_else(|| self.selected_idx.and_then(|i| self.snapshots.get(i)));

                if let Some(snap) = active_snap.cloned() {
                    let draw_rect = Rect::from_center_size(
                        full_rect.center() + self.pan,
                        (full_rect.size() - Vec2::splat(64.0)) * self.zoom,
                    );
                    if !snap.shaded_overlays.is_empty() {
                        if let Some((bx0, bx1, by0, by1)) = snap.layers.bounds() {
                            let cache_key = format!("{}_{}", snap.id, snap.shaded_overlays.len());
                            if !self.shaded_tex_cache.contains_key(&cache_key) {
                                let mut built = Vec::new();
                                for (idx, ov) in snap.shaded_overlays.iter().enumerate() {
                                    if let Some(color_img) = decode_png_b64_to_color_image(&ov.png_b64) {
                                        let tex = ui.ctx().load_texture(
                                            format!("shaded_{}_{}", cache_key, idx),
                                            color_img,
                                            egui::TextureOptions::LINEAR,
                                        );
                                        built.push((tex, ov.bounds));
                                    }
                                }
                                if self.shaded_tex_cache.len() > 16 {
                                    self.shaded_tex_cache.clear();
                                }
                                self.shaded_tex_cache.insert(cache_key.clone(), built);
                            }
                            if let Some(tex_list) = self.shaded_tex_cache.get(&cache_key) {
                                let pad = 8.0_f64;
                                let span_x = (bx1 - bx0).max(1e-6);
                                let span_y = (by1 - by0).max(1e-6);
                                let avail_w = (draw_rect.width() as f64 - 2.0 * pad).max(1.0);
                                let avail_h = (draw_rect.height() as f64 - 2.0 * pad).max(1.0);
                                let scale = (avail_w / span_x).min(avail_h / span_y) * 0.92;
                                let cx = draw_rect.left() as f64 + draw_rect.width() as f64 * 0.5;
                                let cy = draw_rect.top() as f64 + draw_rect.height() as f64 * 0.5;
                                let mx = (bx0 + bx1) * 0.5;
                                let my = (by0 + by1) * 0.5;
                                let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
                                for (tex, [x0, x1, y0, y1]) in tex_list {
                                    let px0 = (cx + (*x0 - mx) * scale) as f32;
                                    let px1 = (cx + (*x1 - mx) * scale) as f32;
                                    let py0 = (cy - (*y1 - my) * scale) as f32;
                                    let py1 = (cy - (*y0 - my) * scale) as f32;
                                    let img_rect = Rect::from_min_max(Pos2::new(px0, py0), Pos2::new(px1, py1));
                                    painter.image(tex.id(), img_rect, uv, Color32::WHITE);
                                }
                            }
                        }
                    }
                    paint_line_layers(
                        &painter,
                        draw_rect,
                        &snap.layers,
                        &self.vis,
                        self.paper_light_bg,
                        self.weight_scale,
                        Some(&self.hlr_opts),
                    );

                    // Bottom-left ruler icon + bbox mm + body scope
                    let scope_label = if zh {
                        if snap.selection_mode == "selected" {
                            format!("仅选中 {} 个物体", snap.body_count)
                        } else {
                            format!("{} 个物体", snap.body_count)
                        }
                    } else if snap.selection_mode == "selected" {
                        format!("Selected {} bodies", snap.body_count)
                    } else {
                        format!("{} bodies", snap.body_count)
                    };
                    let dim_txt = format!(
                        "{:.1} × {:.1} × {:.1} MM  ·  {}",
                        snap.bbox_mm[0], snap.bbox_mm[1], snap.bbox_mm[2], scope_label
                    );
                    let dim_col = if self.paper_light_bg { Color32::from_rgb(70, 75, 85) } else { TEXT_PRIMARY };
                    paint_icon(
                        &painter,
                        Pos2::new(full_rect.left() + 14.0, full_rect.bottom() - 13.5),
                        12.0,
                        IconKind::Ruler,
                        TEXT_MUTED,
                    );
                    painter.text(
                        Pos2::new(full_rect.left() + 26.0, full_rect.bottom() - 13.5),
                        egui::Align2::LEFT_CENTER,
                        dim_txt,
                        egui::FontId::proportional(12.0),
                        dim_col,
                    );
                } else {
                    painter.text(
                        full_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        tr(
                            zh,
                            "在 Plasticity 中旋转好角度，或直接勾选右侧标准视图实时预览",
                            "Orbit in Plasticity or toggle Standard Views on the right for live preview",
                        ),
                        egui::FontId::proportional(14.0),
                        TEXT_MUTED,
                    );
                }

                // Top-left icon + label ("预览" / live preview badge) — hide gracefully on ultra-narrow canvas
                if full_rect.width() >= 250.0 {
                    let teal_col = if self.paper_light_bg { Color32::from_rgb(13, 148, 136) } else { ACCENT_TEAL };
                    paint_icon(
                        &painter,
                        Pos2::new(full_rect.left() + 14.0, full_rect.top() + 13.0),
                        13.0,
                        IconKind::Eye,
                        if self.live_preview.is_some() { teal_col } else { TEXT_MUTED },
                    );
                    let preview_title = if self.preview_busy {
                        tr(zh, "实时预览计算中...", "Updating Live Preview...").to_string()
                    } else if self.live_preview.is_some() {
                        let nv = self.hlr_opts.selected_views.len();
                        if nv == 0 {
                            tr(zh, "实时预览 · 当前视角", "Live Preview · Current View").to_string()
                        } else if zh {
                            format!("实时预览 · 已选 {} 个标准视图", nv)
                        } else {
                            format!("Live Preview · {} Standard Views", nv)
                        }
                    } else {
                        tr(zh, "预览", "Preview").to_string()
                    };
                    painter.text(
                        Pos2::new(full_rect.left() + 26.0, full_rect.top() + 13.0),
                        egui::Align2::LEFT_CENTER,
                        preview_title,
                        egui::FontId::proportional(12.0),
                        if self.live_preview.is_some() || self.preview_busy { teal_col } else { TEXT_MUTED },
                    );
                }

                // Bottom-right controls hint (hide gracefully when canvas is narrow)
                if full_rect.width() >= 480.0 {
                    painter.text(
                        Pos2::new(full_rect.right() - 8.0, full_rect.bottom() - 13.5),
                        egui::Align2::RIGHT_CENTER,
                        tr(
                            zh,
                            "左键拖动平移 · 滚轮缩放 · 点击列表同步 3D 相机",
                            "Drag to pan · Wheel to zoom · Click gallery to sync 3D camera",
                        ),
                        egui::FontId::proportional(11.0),
                        TEXT_MUTED,
                    );
                }

                // Top-right overlay controls (paper toggle & zoom reset) with icons
                let ctrl_rect = Rect::from_min_size(
                    Pos2::new(full_rect.right() - 178.0, full_rect.top() + 1.0),
                    Vec2::new(174.0, 26.0),
                );
                ui.allocate_ui_at_rect(ctrl_rect, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let pill_bg = if self.paper_light_bg {
                            Color32::from_rgba_unmultiplied(226, 230, 238, 235)
                        } else {
                            Color32::from_rgba_unmultiplied(26, 28, 34, 225)
                        };
                        let pill_fg = if self.paper_light_bg {
                            Color32::from_rgb(55, 62, 74)
                        } else {
                            TEXT_MUTED
                        };
                        if compact_icon_pill(
                            ui,
                            Some(IconKind::FitReset),
                            &format!("{:.0}%", self.zoom * 100.0),
                            pill_fg,
                            pill_bg,
                            Some(pal.border),
                            24.0,
                        )
                        .on_hover_text(tr(zh, "重置视图缩放与平移", "Reset Canvas Zoom & Pan"))
                        .clicked()
                        {
                            self.zoom = 1.0;
                            self.pan = Vec2::ZERO;
                        }
                        ui.add_space(4.0);
                        if compact_icon_pill(
                            ui,
                            Some(if self.paper_light_bg { IconKind::Sun } else { IconKind::Moon }),
                            if self.paper_light_bg { tr(zh, "浅灰", "Light") } else { tr(zh, "深色", "Dark") },
                            pill_fg,
                            pill_bg,
                            Some(pal.border),
                            24.0,
                        )
                        .on_hover_text(tr(zh, "切换预览背景：深色 / 浅灰", "Toggle canvas background: Dark / Light Gray"))
                        .clicked()
                        {
                            self.set_canvas_bg_mode(if self.paper_light_bg { 0 } else { 1 });
                            self.save_style_to_selected_snapshot();
                        }
                    });
                });
            });
    }

    fn draw_right_panel(&mut self, ui: &mut egui::Ui) {
        let pal = self.palette();
        let zh = self.is_zh;
        let teal_col = if self.light_theme { Color32::from_rgb(13, 148, 136) } else { ACCENT_TEAL };
        let total_h = ui.available_height().max(260.0);
        let splitter_h = 10.0_f32;
        let usable_h = (total_h - splitter_h).max(180.0);
        let min_top = 120.0_f32.min(usable_h * 0.45);
        let min_bot = 140.0_f32.min(usable_h * 0.45);
        let top_h = (usable_h * self.right_top_ratio).clamp(min_top, (usable_h - min_bot).max(min_top));
        let bot_h = (usable_h - top_h).max(min_bot);

        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;

            // 1. Upper Parameters Card (vertically resizable + scrollable)
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), top_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    egui::Frame::none()
                        .fill(pal.card)
                        .rounding(Rounding::same(14.0_f32))
                        .stroke(Stroke::NONE)
                        .inner_margin(egui::Margin::same(12.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.set_min_height((top_h - 24.0).max(40.0));

                            // ── PINNED TOPMOST: Sync 3D Camera on Click (adaptive width, zero overlap!) ──
                            let top_avail = ui.available_width();
                            ui.horizontal(|ui| {
                                let left_w = (top_avail - 74.0 - 4.0).max(40.0);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(left_w, 24.0),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        let (ic_r, _) = ui.allocate_exact_size(Vec2::new(14.0, 24.0), Sense::hover());
                                        paint_icon(ui.painter(), ic_r.center(), 12.5, IconKind::CameraSync, pal.text_muted);
                                        let lbl_sz = if left_w < 130.0 { 10.5 } else { 11.5 };
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(tr(zh, "点击列表同步 3D 相机", "Sync 3D Camera on Click"))
                                                    .size(lbl_sz)
                                                    .color(pal.text_primary),
                                            )
                                            .truncate(),
                                        );
                                    },
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    binary_toggle(ui, &mut self.camera_sync_enabled, tr(zh, "开", "ON"), tr(zh, "关", "OFF"));
                                });
                            });
                            hlr_divider(ui);

                            egui::ScrollArea::vertical()
                                .id_source("right_upper_scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    egui::Frame::none()
                                        .inner_margin(egui::Margin {
                                            left: 0.0,
                                            right: 6.0,
                                            top: 4.0,
                                            bottom: 6.0,
                                        })
                                        .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 7.0;

                                    // Panel Title: 导出消隐线稿 (SVG) / EXPORT SVG HIDDEN LINE
                                    let hdr_avail = ui.available_width();
                                    ui.horizontal(|ui| {
                                        let title_w = (hdr_avail - 76.0).max(60.0);
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(title_w, 18.0),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(tr(zh, "导出消隐线稿 (SVG)", "EXPORT SVG HIDDEN LINE"))
                                                            .size(11.0)
                                                            .strong()
                                                            .color(pal.text_primary),
                                                    )
                                                    .truncate(),
                                                );
                                            },
                                        );
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(
                                                RichText::new(tr(zh, "原生后台引擎", "Native HLR"))
                                                    .size(9.5)
                                                    .color(teal_col),
                                            );
                                        });
                                    });
                                    hlr_divider(ui);

                                    // ── 1. STANDARD VIEWS / 标准视图 (Multi-Select Toggle Grid + Instant Live Preview, NO 3D Camera Sync!) ──
                                    hlr_section_header(ui, tr(zh, "标准视图 (可多选·实时预览)", "STANDARD VIEWS (Multi-Select)"), &mut self.sec_views, None);
                                    if self.sec_views {
                                        let mut preview_dirty = false;
                                        let is_current_active = self.hlr_opts.selected_views.is_empty();
                                        let cur_label = if is_current_active {
                                            tr(zh, "当前视角 (已激活)", "Current View (Active)")
                                        } else {
                                            tr(zh, "切换回当前视角 (清空多选)", "Reset to Current View")
                                        };
                                        if centered_segment_row(
                                            ui,
                                            &[("current", cur_label)],
                                            if is_current_active { "current" } else { "" },
                                            24.0,
                                            3.0,
                                        )
                                        .is_some()
                                        {
                                            self.hlr_opts.selected_views.clear();
                                            self.hlr_opts.view_mode = "current".to_string();
                                            preview_dirty = true;
                                        }
                                        ui.add_space(3.0);
                                        let grid_rows: [[(&str, &str); 3]; 3] = if zh {
                                            [
                                                [("top_left", "左上等轴"), ("top", "顶视"), ("top_right", "右上等轴")],
                                                [("left", "左视"), ("front", "正视"), ("right", "右视")],
                                                [("bottom_left", "左下仰轴"), ("bottom", "底视"), ("bottom_right", "右下仰轴")],
                                            ]
                                        } else {
                                            [
                                                [("top_left", "Top Left"), ("top", "Top"), ("top_right", "Top Right")],
                                                [("left", "Left"), ("front", "Front"), ("right", "Right")],
                                                [("bottom_left", "Bottom Left"), ("bottom", "Bottom"), ("bottom_right", "Bottom Right")],
                                            ]
                                        };
                                        for row in &grid_rows {
                                            if let Some(toggled) = hlr_multi_view_row(
                                                ui,
                                                row,
                                                &self.hlr_opts.selected_views,
                                                25.0,
                                                3.0,
                                            ) {
                                                if let Some(pos) = self.hlr_opts.selected_views.iter().position(|v| v == toggled) {
                                                    self.hlr_opts.selected_views.remove(pos);
                                                } else {
                                                    self.hlr_opts.selected_views.push(toggled.to_string());
                                                }
                                                self.hlr_opts.view_mode = if self.hlr_opts.selected_views.is_empty() {
                                                    "current".to_string()
                                                } else {
                                                    "multi".to_string()
                                                };
                                                preview_dirty = true;
                                            }
                                            ui.add_space(2.0);
                                        }
                                        if preview_dirty {
                                            self.trigger_live_preview();
                                        }
                                    }
                                    hlr_divider(ui);

                                    // ── 2. STYLE / 线条样式 (Proposal A: Unified single-box capsules [swatch | width]) ──
                                    hlr_section_header(ui, tr(zh, "线条样式", "STYLE"), &mut self.sec_style, None);
                                    if self.sec_style {
                                        let is_light_canvas = self.paper_light_bg;
                                        let mut status_notice: Option<String> = None;
                                        let mut color_dirty = false;
                                        let w_total = ui.available_width();
                                        let gap = 6.0_f32;
                                        let cw = ((w_total - gap * 2.0) / 3.0).max(58.0);
                                        let dark = ui.visuals().dark_mode;
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = gap;
                                            let items: [(&str, &mut f32, &mut [u8; 3]); 3] = if is_light_canvas {
                                                [
                                                    (tr(zh, "可见线", "Visible"), &mut self.hlr_opts.visible_stroke, &mut self.hlr_opts.visible_color),
                                                    (tr(zh, "外轮廓", "Silhouette"), &mut self.hlr_opts.silhouette_stroke, &mut self.hlr_opts.silhouette_color),
                                                    (tr(zh, "圆角线", "Smooth"), &mut self.hlr_opts.smooth_stroke, &mut self.hlr_opts.smooth_color),
                                                ]
                                            } else {
                                                [
                                                    (tr(zh, "可见线", "Visible"), &mut self.hlr_opts.visible_stroke, &mut self.hlr_opts.dark_visible_color),
                                                    (tr(zh, "外轮廓", "Silhouette"), &mut self.hlr_opts.silhouette_stroke, &mut self.hlr_opts.dark_silhouette_color),
                                                    (tr(zh, "圆角线", "Smooth"), &mut self.hlr_opts.smooth_stroke, &mut self.hlr_opts.dark_smooth_color),
                                                ]
                                            };
                                            for (ci, (lbl, val_ref, col_ref)) in items.into_iter().enumerate() {
                                                ui.vertical(|ui| {
                                                    ui.set_width(cw);
                                                    ui.add(egui::Label::new(RichText::new(lbl).size(10.5).color(pal.text_muted)).truncate());
                                                    ui.add_space(2.0);
                                                    egui::Frame::none()
                                                        .fill(if dark { BG_WELL } else { Color32::from_rgb(241, 244, 249) })
                                                        .rounding(Rounding::same(8.0_f32))
                                                        .stroke(Stroke::new(1.0_f32, if dark { Color32::from_rgb(44, 48, 58) } else { Color32::from_rgb(206, 212, 224) }))
                                                        .inner_margin(egui::Margin::symmetric(5.0, 4.0))
                                                        .show(ui, |ui| {
                                                            let inner_w = (cw - 10.0).max(40.0);
                                                            ui.set_min_size(Vec2::new(inner_w, 20.0));
                                                            ui.set_max_size(Vec2::new(inner_w, 20.0));
                                                            ui.horizontal(|ui| {
                                                                ui.spacing_mut().item_spacing.x = 4.0;
                                                                let (changed, note) = color_swatch_with_hex_popup(
                                                                    ui,
                                                                    format!("line_col_{}_{}", is_light_canvas as u8, ci),
                                                                    col_ref,
                                                                    Vec2::new(20.0, 20.0),
                                                                    zh,
                                                                );
                                                                if changed {
                                                                    color_dirty = true;
                                                                }
                                                                if let Some(n) = note {
                                                                    status_notice = Some(n);
                                                                }
                                                                let num_w = (inner_w - 24.0).max(20.0);
                                                                ui.allocate_ui_with_layout(
                                                                    Vec2::new(num_w, 20.0),
                                                                    egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                                                                    |ui| {
                                                                        ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                                                                        ui.visuals_mut().widgets.hovered.weak_bg_fill = Color32::TRANSPARENT;
                                                                        ui.visuals_mut().widgets.active.weak_bg_fill = Color32::TRANSPARENT;
                                                                        ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
                                                                        ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::NONE;
                                                                        ui.add(
                                                                            egui::DragValue::new(val_ref)
                                                                                .range(0.0..=10.0)
                                                                                .speed(0.05)
                                                                                .fixed_decimals(2),
                                                                        );
                                                                    },
                                                                );
                                                            });
                                                        });
                                                });
                                            }
                                        });
                                        if color_dirty {
                                            self.pending_style_save_at = Some(Instant::now() + Duration::from_millis(450));
                                        }
                                        if let Some(n) = status_notice {
                                            self.status_msg = n;
                                            self.status_is_error = false;
                                        }
                                        ui.horizontal(|ui| {
                                            let mode_hint = if self.paper_light_bg {
                                                tr(zh, "当前编辑：浅灰画板配色（同步导出）", "Editing: Light Gray set (used for export)")
                                            } else {
                                                tr(zh, "当前编辑：深色画板配色（仅预览）", "Editing: Dark Canvas set (preview only)")
                                            };
                                            ui.label(RichText::new(mode_hint).size(9.5).color(pal.text_muted));
                                        });
                                        ui.add_space(4.0);
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(tr(zh, "启用颜色", "Use colors")).size(11.5).color(pal.text_primary));
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                let prev_uc = self.hlr_opts.use_colors;
                                                hlr_orange_toggle(ui, &mut self.hlr_opts.use_colors);
                                                if self.hlr_opts.use_colors != prev_uc {
                                                    self.save_style_to_selected_snapshot();
                                                }
                                            });
                                        });
                                        ui.add_space(4.0);
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(tr(zh, "轮廓填色", "Silhouette fill")).size(11.5).color(pal.text_primary));
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                let prev_on = self.hlr_opts.silhouette_fill_enabled;
                                                hlr_orange_toggle(ui, &mut self.hlr_opts.silhouette_fill_enabled);
                                                if self.hlr_opts.silhouette_fill_enabled != prev_on {
                                                    if self.hlr_opts.silhouette_fill_enabled && self.canvas_bg_mode == 0 {
                                                        self.set_canvas_bg_mode(1);
                                                    }
                                                    save_style_prefs(&self.hlr_opts.to_style_prefs());
                                                    self.save_style_to_selected_snapshot();
                                                }
                                                ui.add_space(6.0);
                                                let (pick_changed, pick_note) = color_swatch_with_hex_popup(
                                                    ui,
                                                    "sil_fill_main".to_string(),
                                                    &mut self.hlr_opts.silhouette_fill_color,
                                                    Vec2::new(40.0, 20.0),
                                                    zh,
                                                );
                                                ui.add_space(4.0);
                                                let hex_changed = inline_hex_input(
                                                    ui,
                                                    "sil_fill_inline_hex",
                                                    &mut self.hlr_opts.silhouette_fill_color,
                                                );
                                                if pick_changed || hex_changed {
                                                    if self.hlr_opts.silhouette_fill_enabled && self.canvas_bg_mode == 0 {
                                                        self.set_canvas_bg_mode(1);
                                                    }
                                                    self.pending_recent_fill_color = Some((
                                                        self.hlr_opts.silhouette_fill_color,
                                                        Instant::now() + Duration::from_millis(450),
                                                    ));
                                                    self.pending_style_save_at = Some(Instant::now() + Duration::from_millis(450));
                                                }
                                                if let Some(n) = pick_note {
                                                    self.status_msg = n;
                                                    self.status_is_error = false;
                                                }
                                            });
                                        });
                                        if self.hlr_opts.silhouette_fill_enabled {
                                            ui.add_space(6.0);
                                            // 6 Most Recently Used fill colors
                                            ui.horizontal(|ui| {
                                                ui.label(RichText::new(tr(zh, "最近使用", "Recent")).size(10.5).color(pal.text_muted));
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    ui.spacing_mut().item_spacing.x = 5.0;
                                                    let recents: Vec<[u8; 3]> = self.hlr_opts.recent_fill_colors.iter().copied().take(6).collect();
                                                    let mut picked_recent: Option<[u8; 3]> = None;
                                                    let mut pasted_recent: Option<[u8; 3]> = None;
                                                    let mut copied_note: Option<String> = None;
                                                    for col in recents.into_iter().rev() {
                                                        let active = self.hlr_opts.silhouette_fill_color == col;
                                                        let (sw_rect, sw_resp) = ui.allocate_exact_size(Vec2::new(18.0, 18.0), Sense::click());
                                                        let p = ui.painter();
                                                        p.rect_filled(sw_rect, Rounding::same(4.5), Color32::from_rgb(col[0], col[1], col[2]));
                                                        let border_col = if active {
                                                            ACCENT_AMBER
                                                        } else if sw_resp.hovered() {
                                                            Color32::WHITE
                                                        } else {
                                                            Color32::from_rgba_unmultiplied(150, 158, 175, 130)
                                                        };
                                                        p.rect_stroke(sw_rect, Rounding::same(4.5), Stroke::new(if active || sw_resp.hovered() { 2.0_f32 } else { 1.0_f32 }, border_col));
                                                        let tip = if zh {
                                                            format!("{} · 悬停 Ctrl+C 复制 / Ctrl+V 粘贴添加", format_hex_rgb(col))
                                                        } else {
                                                            format!("{} · Hover Ctrl+C copy / Ctrl+V paste", format_hex_rgb(col))
                                                        };
                                                        let sw_resp = sw_resp.on_hover_text(tip);
                                                        if sw_resp.clicked() {
                                                            picked_recent = Some(col);
                                                        }
                                                        let (copied, pasted) = check_hover_copy_paste(ui, sw_resp.hovered(), col);
                                                        if let Some(hx) = copied {
                                                            copied_note = Some(if zh { format!("已复制颜色 {}", hx) } else { format!("Copied {}", hx) });
                                                        }
                                                        if let Some(rgb) = pasted {
                                                            pasted_recent = Some(rgb);
                                                        }
                                                    }
                                                    if let Some(col) = pasted_recent.or(picked_recent) {
                                                        self.hlr_opts.silhouette_fill_color = col;
                                                        if self.canvas_bg_mode == 0 {
                                                            self.set_canvas_bg_mode(1);
                                                        }
                                                        self.hlr_opts.push_recent_fill_color(col);
                                                        save_style_prefs(&self.hlr_opts.to_style_prefs());
                                                        self.save_style_to_selected_snapshot();
                                                        if pasted_recent.is_some() {
                                                            self.status_msg = if zh {
                                                                format!("已粘贴并添加颜色 {}", format_hex_rgb(col))
                                                            } else {
                                                                format!("Pasted color {}", format_hex_rgb(col))
                                                            };
                                                            self.status_is_error = false;
                                                        }
                                                    } else if let Some(n) = copied_note {
                                                        self.status_msg = n;
                                                        self.status_is_error = false;
                                                    }
                                                });
                                            });
                                            ui.add_space(5.0);
                                            // Star favorite toggle on the LEFT + 6 Favorite fill colors aligned on the right
                                            ui.horizontal(|ui| {
                                                let cur_col = self.hlr_opts.silhouette_fill_color;
                                                let is_fav = self.hlr_opts.favorite_fill_colors.contains(&cur_col);
                                                ui.label(RichText::new(tr(zh, "最喜欢", "Favorites")).size(10.5).color(pal.text_muted));
                                                ui.add_space(4.0);
                                                let star_btn = ui.add(
                                                    egui::Button::new(
                                                        RichText::new(if is_fav { "★" } else { "☆" })
                                                            .size(13.0)
                                                            .color(if is_fav { ACCENT_AMBER } else { pal.text_muted }),
                                                    )
                                                    .fill(pal.well)
                                                    .stroke(Stroke::new(1.0_f32, if is_fav { ACCENT_AMBER } else { pal.border }))
                                                    .rounding(Rounding::same(5.0))
                                                    .min_size(Vec2::new(22.0, 20.0)),
                                                );
                                                if star_btn
                                                    .on_hover_text(tr(zh, "收藏或取消收藏当前填色（最多 6 个）", "Favorite / unfavorite current color (max 6)"))
                                                    .clicked()
                                                {
                                                    self.hlr_opts.toggle_favorite_fill_color(cur_col);
                                                    save_style_prefs(&self.hlr_opts.to_style_prefs());
                                                }
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    ui.spacing_mut().item_spacing.x = 5.0;
                                                    let favs: Vec<[u8; 3]> = self.hlr_opts.favorite_fill_colors.iter().copied().take(6).collect();
                                                    let mut picked_fav: Option<[u8; 3]> = None;
                                                    let mut pasted_fav: Option<[u8; 3]> = None;
                                                    let mut copied_fav_note: Option<String> = None;
                                                    for col in favs.into_iter().rev() {
                                                        let active = cur_col == col;
                                                        let (sw_rect, sw_resp) = ui.allocate_exact_size(Vec2::new(18.0, 18.0), Sense::click());
                                                        let p = ui.painter();
                                                        p.rect_filled(sw_rect, Rounding::same(4.5), Color32::from_rgb(col[0], col[1], col[2]));
                                                        let border_col = if active {
                                                            ACCENT_AMBER
                                                        } else if sw_resp.hovered() {
                                                            Color32::WHITE
                                                        } else {
                                                            Color32::from_rgba_unmultiplied(150, 158, 175, 130)
                                                        };
                                                        p.rect_stroke(sw_rect, Rounding::same(4.5), Stroke::new(if active || sw_resp.hovered() { 2.0_f32 } else { 1.0_f32 }, border_col));
                                                        let tip = if zh {
                                                            format!("{} · 悬停 Ctrl+C 复制 / Ctrl+V 粘贴收藏", format_hex_rgb(col))
                                                        } else {
                                                            format!("{} · Hover Ctrl+C copy / Ctrl+V paste to favorites", format_hex_rgb(col))
                                                        };
                                                        let sw_resp = sw_resp.on_hover_text(tip);
                                                        if sw_resp.clicked() {
                                                            picked_fav = Some(col);
                                                        }
                                                        let (copied, pasted) = check_hover_copy_paste(ui, sw_resp.hovered(), col);
                                                        if let Some(hx) = copied {
                                                            copied_fav_note = Some(if zh { format!("已复制颜色 {}", hx) } else { format!("Copied {}", hx) });
                                                        }
                                                        if let Some(rgb) = pasted {
                                                            pasted_fav = Some(rgb);
                                                        }
                                                    }
                                                    if let Some(col) = pasted_fav {
                                                        self.hlr_opts.silhouette_fill_color = col;
                                                        if self.canvas_bg_mode == 0 {
                                                            self.set_canvas_bg_mode(1);
                                                        }
                                                        self.hlr_opts.push_recent_fill_color(col);
                                                        if !self.hlr_opts.favorite_fill_colors.contains(&col) {
                                                            self.hlr_opts.toggle_favorite_fill_color(col);
                                                        }
                                                        save_style_prefs(&self.hlr_opts.to_style_prefs());
                                                        self.save_style_to_selected_snapshot();
                                                        self.status_msg = if zh {
                                                            format!("已粘贴并收藏颜色 {}", format_hex_rgb(col))
                                                        } else {
                                                            format!("Pasted & favorited {}", format_hex_rgb(col))
                                                        };
                                                        self.status_is_error = false;
                                                    } else if let Some(col) = picked_fav {
                                                        self.hlr_opts.silhouette_fill_color = col;
                                                        if self.canvas_bg_mode == 0 {
                                                            self.set_canvas_bg_mode(1);
                                                        }
                                                        self.hlr_opts.push_recent_fill_color(col);
                                                        save_style_prefs(&self.hlr_opts.to_style_prefs());
                                                        self.save_style_to_selected_snapshot();
                                                    } else if let Some(n) = copied_fav_note {
                                                        self.status_msg = n;
                                                        self.status_is_error = false;
                                                    }
                                                });
                                            });
                                        }
                                        // Custom Color Presets (one-click save & apply lines + fill + canvas background)
                                        ui.add_space(7.0);
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(tr(zh, "配色方案", "Color presets")).size(11.5).color(pal.text_primary));
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                let save_btn = ui.add(
                                                    egui::Button::new(
                                                        RichText::new(tr(zh, "+ 保存当前", "+ Save current"))
                                                            .size(10.5)
                                                            .color(pal.text_primary),
                                                    )
                                                    .fill(pal.well)
                                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                                    .rounding(Rounding::same(6.0)),
                                                );
                                                if save_btn
                                                    .on_hover_text(tr(
                                                        zh,
                                                        "一键保存当前线条颜色、轮廓填色与画板背景色",
                                                        "Save current line colors, silhouette fill & canvas background",
                                                    ))
                                                    .clicked()
                                                {
                                                    let next_n = self.hlr_opts.custom_presets.len() + 1;
                                                    let name = if zh {
                                                        format!("方案 {}", next_n)
                                                    } else {
                                                        format!("Preset {}", next_n)
                                                    };
                                                    self.hlr_opts.save_custom_preset(name.clone(), self.canvas_bg_mode);
                                                    save_style_prefs(&self.hlr_opts.to_style_prefs());
                                                    self.status_msg = if zh {
                                                        format!("已保存自定义配色：{}", name)
                                                    } else {
                                                        format!("Saved custom color preset: {}", name)
                                                    };
                                                    self.status_is_error = false;
                                                }
                                            });
                                        });
                                        if !self.hlr_opts.custom_presets.is_empty() {
                                            ui.add_space(5.0);
                                            let presets_snap = self.hlr_opts.custom_presets.clone();
                                            let mut apply_idx: Option<usize> = None;
                                            let mut remove_idx: Option<usize> = None;
                                            ui.horizontal_wrapped(|ui| {
                                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                                                for (i, pr) in presets_snap.iter().enumerate() {
                                                    let mut del_clicked = false;
                                                    let chip_id = ui.id().with(("preset_chip_box", i));
                                                    let was_hovered = ui.memory(|m| m.data.get_temp::<bool>(chip_id).unwrap_or(false));
                                                    let chip_resp = egui::Frame::none()
                                                        .fill(if was_hovered { pal.pill_active } else { pal.well })
                                                        .stroke(Stroke::new(
                                                            if was_hovered { 1.3_f32 } else { 1.0_f32 },
                                                            if was_hovered { ACCENT_AMBER } else { Color32::from_rgba_unmultiplied(120, 128, 145, 70) },
                                                        ))
                                                        .rounding(Rounding::same(7.0))
                                                        .inner_margin(egui::Margin::symmetric(8.0, 4.5))
                                                        .show(ui, |ui| {
                                                            ui.horizontal(|ui| {
                                                                ui.spacing_mut().item_spacing.x = 5.0;
                                                                // Larger, high-contrast color preview icons
                                                                let bg_dot = if pr.bg_mode() != 0 {
                                                                    Color32::from_rgb(220, 224, 232)
                                                                } else {
                                                                    Color32::from_rgb(24, 26, 32)
                                                                };
                                                                let sil_dot = Color32::from_rgb(pr.silhouette_color[0], pr.silhouette_color[1], pr.silhouette_color[2]);
                                                                let (r1, _) = ui.allocate_exact_size(Vec2::new(13.0, 13.0), Sense::hover());
                                                                ui.painter().rect_filled(r1, Rounding::same(3.5), bg_dot);
                                                                ui.painter().rect_stroke(r1, Rounding::same(3.5), Stroke::new(1.8_f32, sil_dot));
                                                                if pr.silhouette_fill_enabled {
                                                                    let f_dot = Color32::from_rgb(pr.silhouette_fill_color[0], pr.silhouette_fill_color[1], pr.silhouette_fill_color[2]);
                                                                    let (r2, _) = ui.allocate_exact_size(Vec2::new(13.0, 13.0), Sense::hover());
                                                                    ui.painter().circle_filled(r2.center(), 6.2, f_dot);
                                                                    ui.painter().circle_stroke(r2.center(), 6.2, Stroke::new(1.2_f32, sil_dot));
                                                                }
                                                                let disp_preset = display_preset_name(&pr.name, zh);
                                                                ui.label(
                                                                    RichText::new(disp_preset).size(11.0).strong().color(pal.text_primary),
                                                                );
                                                                let del_resp = ui.add(
                                                                    egui::Label::new(
                                                                        RichText::new("×").size(12.0).color(pal.text_muted),
                                                                    )
                                                                    .sense(Sense::click()),
                                                                );
                                                                if del_resp
                                                                    .on_hover_text(tr(zh, "删除此方案", "Delete preset"))
                                                                    .clicked()
                                                                {
                                                                    del_clicked = true;
                                                                    remove_idx = Some(i);
                                                                }
                                                            });
                                                        });
                                                    // Make the ENTIRE preset box clickable (icons, padding, and text), except the × delete icon
                                                    let box_resp = ui
                                                        .interact(chip_resp.response.rect, chip_id, Sense::click())
                                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                        .on_hover_text(tr(zh, "点击整个卡片一键应用此配色方案", "Click anywhere on card to apply preset"));
                                                    ui.memory_mut(|m| m.data.insert_temp(chip_id, box_resp.hovered()));
                                                    if box_resp.clicked() && !del_clicked {
                                                        apply_idx = Some(i);
                                                    }
                                                }
                                            });
                                            if let Some(idx) = apply_idx {
                                                if let Some(new_bg_mode) = self.hlr_opts.apply_custom_preset(idx) {
                                                    self.set_canvas_bg_mode(new_bg_mode);
                                                    save_style_prefs(&self.hlr_opts.to_style_prefs());
                                                    self.save_style_to_selected_snapshot();
                                                    let pname = display_preset_name(&presets_snap[idx].name, zh);
                                                    self.status_msg = if zh {
                                                        format!("已一键应用配色方案：{}", pname)
                                                    } else {
                                                        format!("Applied color preset: {}", pname)
                                                    };
                                                    self.status_is_error = false;
                                                }
                                            } else if let Some(idx) = remove_idx {
                                                if idx < self.hlr_opts.custom_presets.len() {
                                                    self.hlr_opts.custom_presets.remove(idx);
                                                    save_style_prefs(&self.hlr_opts.to_style_prefs());
                                                }
                                            }
                                        }
                                    }
                                    hlr_divider(ui);

                                    // ── 3. SHADED BACKGROUND / 着色背景 ──
                                    hlr_section_header(
                                        ui,
                                        tr(zh, "着色背景", "SHADED BACKGROUND"),
                                        &mut self.sec_shaded,
                                        Some(&mut self.hlr_opts.shaded_enabled),
                                    );
                                    if self.sec_shaded {
                                        hlr_num_row_1(
                                            ui,
                                            tr(zh, "像素倍率", "Pixel scale"),
                                            &mut self.hlr_opts.pixel_scale,
                                            0.5..=4.0,
                                            0.25,
                                            1,
                                            self.hlr_opts.shaded_enabled,
                                        );
                                    }
                                    hlr_divider(ui);

                                    // ── 4. HIDDEN LINES / 隐藏虚线 ──
                                    hlr_section_header(
                                        ui,
                                        tr(zh, "隐藏虚线", "HIDDEN LINES"),
                                        &mut self.sec_hidden,
                                        Some(&mut self.hlr_opts.hidden_enabled),
                                    );
                                    if self.sec_hidden {
                                        ui.add_enabled_ui(self.hlr_opts.hidden_enabled, |ui| {
                                            hlr_num_row_3(
                                                ui,
                                                (tr(zh, "线宽", "Stroke width"), &mut self.hlr_opts.hidden_stroke, 0.0..=10.0, 0.05, 2),
                                                (tr(zh, "虚线长度", "Dash length"), &mut self.hlr_opts.dash_length, 0.2..=30.0, 0.1, 1),
                                                (tr(zh, "虚线间距", "Dash gap"), &mut self.hlr_opts.dash_gap, 0.2..=30.0, 0.1, 1),
                                            );
                                        });
                                    }
                                    hlr_divider(ui);

                                    // ── 5. PLANAR HATCHING / 平面剖面线 ──
                                    hlr_section_header(
                                        ui,
                                        tr(zh, "平面剖面线", "PLANAR HATCHING"),
                                        &mut self.sec_planar,
                                        Some(&mut self.hlr_opts.planar_enabled),
                                    );
                                    if self.sec_planar {
                                        ui.add_enabled_ui(self.hlr_opts.planar_enabled, |ui| {
                                            hlr_num_row_1(
                                                ui,
                                                tr(zh, "间距", "Spacing"),
                                                &mut self.hlr_opts.planar_spacing,
                                                0.001..=5.0,
                                                0.005,
                                                3,
                                                true,
                                            );
                                            ui.add_space(2.0);
                                            ui.label(RichText::new(tr(zh, "轴向 XYZ", "Axis XYZ")).size(11.0).color(TEXT_MUTED));
                                            let [ref mut ax, ref mut ay, ref mut az] = self.hlr_opts.planar_axis;
                                            hlr_num_row_3_bare(
                                                ui,
                                                (ax, -1.0..=1.0, 0.05, 2),
                                                (ay, -1.0..=1.0, 0.05, 2),
                                                (az, -1.0..=1.0, 0.05, 2),
                                            );
                                        });
                                    }
                                    hlr_divider(ui);

                                    // ── 6. RADIAL HATCHING / 径向剖面线 ──
                                    hlr_section_header(
                                        ui,
                                        tr(zh, "径向剖面线", "RADIAL HATCHING"),
                                        &mut self.sec_radial,
                                        Some(&mut self.hlr_opts.radial_enabled),
                                    );
                                    if self.sec_radial {
                                        ui.add_enabled_ui(self.hlr_opts.radial_enabled, |ui| {
                                            hlr_check_num_row_3(
                                                ui,
                                                (tr(zh, "环向", "Around"), &mut self.hlr_opts.radial_around_on, &mut self.hlr_opts.radial_around),
                                                (tr(zh, "沿轴", "Along"), &mut self.hlr_opts.radial_along_on, &mut self.hlr_opts.radial_along),
                                                (tr(zh, "绕轴", "About"), &mut self.hlr_opts.radial_about_on, &mut self.hlr_opts.radial_about),
                                            );
                                        });
                                    }
                                    hlr_divider(ui);

                                    // ── 7. PARAMETRIC HATCHING / 参数剖面线 ──
                                    hlr_section_header(
                                        ui,
                                        tr(zh, "参数剖面线", "PARAMETRIC HATCHING"),
                                        &mut self.sec_param,
                                        Some(&mut self.hlr_opts.param_enabled),
                                    );
                                    if self.sec_param {
                                        ui.add_enabled_ui(self.hlr_opts.param_enabled, |ui| {
                                            hlr_check_num_row_2(
                                                ui,
                                                (tr(zh, "U 间距", "U spacing"), &mut self.hlr_opts.param_u_on, &mut self.hlr_opts.param_u),
                                                (tr(zh, "V 间距", "V spacing"), &mut self.hlr_opts.param_v_on, &mut self.hlr_opts.param_v),
                                            );
                                        });
                                    }
                                    hlr_divider(ui);

                                    // ── 8. TOLERANCE / 曲线容差 ──
                                    hlr_section_header(ui, tr(zh, "曲线容差", "TOLERANCE"), &mut self.sec_tolerance, None);
                                    if self.sec_tolerance {
                                        hlr_num_row_2(
                                            ui,
                                            (tr(zh, "弦公差", "Curve chord tolerance"), &mut self.hlr_opts.curve_chord_tolerance, 0.00001..=0.05, 0.00005, 5),
                                            (tr(zh, "弦角度", "Curve chord angle"), &mut self.hlr_opts.curve_chord_angle, 0.5..=45.0, 0.5, 1),
                                        );
                                    }

                                    // Keep preview layer visibility synced with STYLE / HIDDEN LINES options
                                    self.vis.silhouette = self.hlr_opts.silhouette_stroke > 0.0;
                                    self.vis.sharp = self.hlr_opts.visible_stroke > 0.0;
                                    self.vis.smooth = self.hlr_opts.smooth_stroke > 0.0;
                                    self.vis.hidden = self.hlr_opts.hidden_enabled && self.hlr_opts.hidden_stroke > 0.0;

                                    // Auto-seed hatching values when user checks a hatching checkbox while at 0.00
                                    if self.hlr_opts.radial_around_on && self.hlr_opts.radial_around <= 0.0 {
                                        self.hlr_opts.radial_around = 0.10;
                                    }
                                    if self.hlr_opts.radial_along_on && self.hlr_opts.radial_along <= 0.0 {
                                        self.hlr_opts.radial_along = 0.10;
                                    }
                                    if self.hlr_opts.radial_about_on && self.hlr_opts.radial_about <= 0.0 {
                                        self.hlr_opts.radial_about = 0.10;
                                    }
                                    if self.hlr_opts.param_u_on && self.hlr_opts.param_u <= 0.0 {
                                        self.hlr_opts.param_u = 0.10;
                                    }
                                    if self.hlr_opts.param_v_on && self.hlr_opts.param_v <= 0.0 {
                                        self.hlr_opts.param_v = 0.10;
                                    }

                                    // Detect any geometry-affecting HLR option change and schedule debounced live preview
                                    let cur_sig = hlr_geom_signature(&self.hlr_opts);
                                    if cur_sig != self.last_geom_sig {
                                        self.last_geom_sig = cur_sig;
                                        self.pending_preview_at = Some(Instant::now() + Duration::from_millis(220));
                                    }
                                    });
                                });
                        });
                },
            );

            // Draggable horizontal splitter between upper and lower right cards
            let (split_rect, split_resp) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), splitter_h), Sense::drag());
            if split_resp.hovered() || split_resp.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
            }
            if split_resp.dragged() {
                let delta_ratio = split_resp.drag_delta().y / usable_h;
                self.right_top_ratio = (self.right_top_ratio + delta_ratio).clamp(0.24, 0.78);
            }
            let grip_col = if split_resp.dragged() {
                ACCENT_AMBER
            } else if split_resp.hovered() {
                Color32::from_rgb(100, 108, 124)
            } else {
                Color32::from_rgb(44, 48, 58)
            };
            let grip_w = 36.0_f32.min(split_rect.width() * 0.25);
            let grip_rect = Rect::from_center_size(split_rect.center(), Vec2::new(grip_w, 3.0));
            ui.painter().rect_filled(grip_rect, Rounding::same(1.5_f32), grip_col);

            // 2. Lower Status & Action Card (vertically resizable + scrollable)
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), bot_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    egui::Frame::none()
                        .fill(pal.card)
                        .rounding(Rounding::same(14.0_f32))
                        .stroke(Stroke::NONE)
                        .inner_margin(egui::Margin::same(12.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.set_min_height((bot_h - 24.0).max(40.0));
                            egui::ScrollArea::vertical()
                                .id_source("right_lower_scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 6.0;
                                    let (sub_label, main_title) =
                                        if let Some(snap) = self.selected_idx.and_then(|i| self.snapshots.get(i)) {
                                            (
                                                display_snap_name(&snap.name, zh),
                                                format!(
                                                    "{:.1} × {:.1} × {:.1} MM",
                                                    snap.bbox_mm[0], snap.bbox_mm[1], snap.bbox_mm[2]
                                                ),
                                            )
                                        } else {
                                            (tr(zh, "等待捕捉", "Ready to Capture").to_string(), "PLASTILINE".to_string())
                                        };

                                    let bot_avail = ui.available_width();
                                    ui.horizontal(|ui| {
                                        let sub_w = (bot_avail - 68.0).max(48.0);
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(sub_w, 18.0),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(sub_label).size(11.5).color(pal.text_muted),
                                                    )
                                                    .truncate(),
                                                );
                                            },
                                        );
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            let (dot_col, txt) = if self.busy {
                                                (ACCENT_AMBER, tr(zh, "处理中...", "Busy..."))
                                            } else if self.status_is_error {
                                                (ACCENT_RED, tr(zh, "需注意", "Notice"))
                                            } else {
                                                (teal_col, tr(zh, "已完成", "Ready"))
                                            };
                                            ui.label(RichText::new(txt).size(11.0).color(dot_col));
                                            let (dr, _) = ui.allocate_exact_size(Vec2::new(8.0, 14.0), Sense::hover());
                                            ui.painter().circle_filled(dr.center(), 3.2, dot_col);
                                        });
                                    });

                                    ui.label(
                                        RichText::new(main_title)
                                            .size(11.0)
                                            .strong()
                                            .color(pal.text_primary),
                                    );
                                    ui.label(
                                        RichText::new(&self.status_msg)
                                            .size(11.0)
                                            .color(if self.status_is_error { ACCENT_RED } else { teal_col }),
                                    );

                                    ui.add_space(6.0);

                                    // Primary KNURLR Smooth Gradient-Border CTA Button with viewfinder icon
                                    let zh = self.is_zh;
                                    let cap_label = if self.busy {
                                        tr(zh, "正在后台提取消隐线稿...", "Extracting Hidden Lines...")
                                    } else if !self.hlr_opts.selected_views.is_empty() && self.live_preview.is_some() {
                                        tr(zh, "保存当前多视图到左侧列表", "Save Multi-View to Gallery")
                                    } else {
                                        tr(zh, "捕捉当前视角生成线稿", "Capture Hidden Line View")
                                    };
                                    if gradient_cta_button(ui, IconKind::Shutter, cap_label, !self.busy).clicked() {
                                        self.trigger_capture();
                                    }

                                    ui.add_space(4.0);

                                    // MCP: 2D Drawings on ISO / ANSI Background Sheets
                                    let sheet_opts = [
                                        ("ISO_A3", "ISO A3"),
                                        ("ISO_A4", "ISO A4"),
                                        ("ANSI_B", "ANSI B"),
                                        ("ANSI_A", "ANSI A"),
                                    ];
                                    if let Some(sk) = centered_segment_row(ui, &sheet_opts, &self.sheet_standard, 22.0, 3.0) {
                                        self.sheet_standard = sk.to_string();
                                    }
                                    ui.add_space(3.0);
                                    let sheet_btn_w = ui.available_width();
                                    let (sheet_rect, _) = ui.allocate_exact_size(Vec2::new(sheet_btn_w, 32.0), Sense::hover());
                                    let sheet_label = if zh {
                                        format!("生成 {} 四视图 2D 工程图幅", self.sheet_standard.replace('_', " "))
                                    } else {
                                        format!("2D Drawing on {} Sheet", self.sheet_standard.replace('_', " "))
                                    };
                                    if centered_icon_button(
                                        ui,
                                        sheet_rect,
                                        "btn_iso_ansi_sheet",
                                        IconKind::Gallery,
                                        &sheet_label,
                                        !self.busy,
                                        false,
                                    )
                                    .on_hover_text(tr(
                                        zh,
                                        "MCP: 在 ISO(第一角) / ANSI(第三角) 标准工程图框上自动生成四视图 2D 工程图",
                                        "MCP: Generate 4-view 2D engineering drawing on ISO (1st-angle) / ANSI (3rd-angle) sheet",
                                    ))
                                    .clicked()
                                    {
                                        self.trigger_capture_sheet();
                                    }

                                    ui.add_space(4.0);

                                    // Secondary Row: Exact 50/50 split optically centered icon + label buttons
                                    let checked_cnt = self.checked_ids.len();
                                    let has_sel = (checked_cnt > 0 || self.live_preview.is_some() || self.selected_idx.is_some()) && !self.busy;
                                    let aff_label = if checked_cnt > 1 {
                                        if zh { format!("批量导出 ({})", checked_cnt) } else { format!("Batch Affinity ({})", checked_cnt) }
                                    } else {
                                        tr(zh, "导出到 Affinity", "Export Affinity").to_string()
                                    };
                                    let svg_label = if checked_cnt > 1 {
                                        if zh { format!("批量 SVG ({})", checked_cnt) } else { format!("Batch SVG ({})", checked_cnt) }
                                    } else {
                                        tr(zh, "导出桌面 SVG", "Export SVG").to_string()
                                    };

                                    let row_w = ui.available_width();
                                    let gap = 8.0;
                                    let half_w = (row_w - gap) * 0.5;
                                    let (row_rect, _) = ui.allocate_exact_size(Vec2::new(row_w, 38.0), Sense::hover());
                                    let left_rect = Rect::from_min_size(row_rect.min, Vec2::new(half_w, 38.0));
                                    let right_rect = Rect::from_min_size(
                                        Pos2::new(row_rect.left() + half_w + gap, row_rect.top()),
                                        Vec2::new(half_w, 38.0),
                                    );

                                    if centered_icon_button(
                                        ui,
                                        left_rect,
                                        "btn_export_affinity",
                                        IconKind::AffinityPrism,
                                        &aff_label,
                                        has_sel,
                                        true,
                                    )
                                    .clicked()
                                    {
                                        self.trigger_export_affinity();
                                    }
                                    if centered_icon_button(
                                        ui,
                                        right_rect,
                                        "btn_export_svg",
                                        IconKind::ExportSvg,
                                        &svg_label,
                                        has_sel,
                                        false,
                                    )
                                    .clicked()
                                    {
                                        self.export_local_svg();
                                    }
                                });
                        });
                },
            );
        });
    }
}

impl eframe::App for PlastiLineApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.dwm_rounded_applied {
            if apply_win11_rounded_corners() {
                self.dwm_rounded_applied = true;
            }
        }
        self.poll_events();

        if let Some((col, due)) = self.pending_recent_fill_color {
            if Instant::now() >= due {
                self.pending_recent_fill_color = None;
                self.hlr_opts.push_recent_fill_color(col);
                save_style_prefs(&self.hlr_opts.to_style_prefs());
            } else {
                ctx.request_repaint_after(Duration::from_millis(60));
            }
        }
        if let Some(due) = self.pending_style_save_at {
            if Instant::now() >= due {
                self.pending_style_save_at = None;
                save_style_prefs(&self.hlr_opts.to_style_prefs());
                self.save_style_to_selected_snapshot();
            } else {
                ctx.request_repaint_after(Duration::from_millis(60));
            }
        }

        // Fire debounced live preview when right-panel geometry options (hidden/hatching/tolerance) changed
        if let Some(due) = self.pending_preview_at {
            if Instant::now() >= due {
                self.pending_preview_at = None;
                self.trigger_live_preview();
            } else {
                ctx.request_repaint_after(Duration::from_millis(40));
            }
        }

        // Global UI zoom shortcuts: Ctrl + Wheel / Ctrl + = / Ctrl + - / Ctrl + 0
        ctx.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            if ctrl {
                if i.raw_scroll_delta.y.abs() > 0.1 {
                    let step = if i.raw_scroll_delta.y > 0.0 { 0.05 } else { -0.05 };
                    self.ui_scale = (self.ui_scale + step).clamp(0.70, 1.60);
                }
                if i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals) {
                    self.ui_scale = (self.ui_scale + 0.10).clamp(0.70, 1.60);
                }
                if i.key_pressed(egui::Key::Minus) {
                    self.ui_scale = (self.ui_scale - 0.10).clamp(0.70, 1.60);
                }
                if i.key_pressed(egui::Key::Num0) {
                    self.ui_scale = 1.0;
                }
            }
        });
        ctx.set_zoom_factor(self.ui_scale);

        // Frameless window 8-direction edge & corner resize handles
        handle_frameless_window_resize(ctx);

        // Periodic health ping every 6s when idle
        if !self.busy && self.last_health_check.elapsed() > Duration::from_secs(6) {
            self.last_health_check = Instant::now();
            let _ = self.cmd_tx.send(WorkerCmd::CheckHealth);
        }

        self.draw_titlebar(ctx);
        let pal = self.palette();

        // Leftmost: Resizable Stored Line-Art Gallery (auto-switches to 2 columns when widened)
        egui::SidePanel::left("gallery_sidebar")
            .default_width(248.0)
            .width_range(160.0..=580.0)
            .resizable(true)
            .show_separator_line(false)
            .frame(
                egui::Frame::none()
                    .fill(pal.app)
                    .inner_margin(egui::Margin {
                        left: 12.0,
                        right: 5.0,
                        top: 8.0,
                        bottom: 12.0,
                    }),
            )
            .show(ctx, |ui| {
                self.draw_gallery_sidebar(ui);
            });

        // Right: Resizable KNURLR-style Controls & Actions
        egui::SidePanel::right("right_controls")
            .default_width(352.0)
            .width_range(260.0..=560.0)
            .resizable(true)
            .show_separator_line(false)
            .frame(
                egui::Frame::none()
                    .fill(pal.app)
                    .inner_margin(egui::Margin {
                        left: 5.0,
                        right: 12.0,
                        top: 8.0,
                        bottom: 12.0,
                    }),
            )
            .show(ctx, |ui| {
                self.draw_right_panel(ui);
            });

        // Center: Large Interactive Preview Canvas
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(pal.app)
                    .inner_margin(egui::Margin {
                        left: 5.0,
                        right: 5.0,
                        top: 8.0,
                        bottom: 12.0,
                    }),
            )
            .show(ctx, |ui| {
                self.draw_preview_canvas(ui);
            });
    }
}

fn handle_frameless_window_resize(ctx: &egui::Context) {
    let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    if is_max {
        return;
    }
    let screen = ctx.screen_rect();
    let edge = 6.0_f32;
    let corner = 12.0_f32;

    let (pos, pressed) = ctx.input(|i| (i.pointer.hover_pos(), i.pointer.primary_pressed()));
    let Some(p) = pos else {
        return;
    };

    let near_l = (p.x - screen.left()) <= edge;
    let near_r = (screen.right() - p.x) <= edge;
    let near_t = (p.y - screen.top()) <= edge;
    let near_b = (screen.bottom() - p.y) <= edge;

    let corner_l = (p.x - screen.left()) <= corner;
    let corner_r = (screen.right() - p.x) <= corner;
    let corner_t = (p.y - screen.top()) <= corner;
    let corner_b = (screen.bottom() - p.y) <= corner;

    let dir_and_cursor = if (near_l && corner_t) || (near_t && corner_l) {
        Some((egui::ResizeDirection::NorthWest, egui::CursorIcon::ResizeNwSe))
    } else if (near_r && corner_t) || (near_t && corner_r) {
        Some((egui::ResizeDirection::NorthEast, egui::CursorIcon::ResizeNeSw))
    } else if (near_l && corner_b) || (near_b && corner_l) {
        Some((egui::ResizeDirection::SouthWest, egui::CursorIcon::ResizeNeSw))
    } else if (near_r && corner_b) || (near_b && corner_r) {
        Some((egui::ResizeDirection::SouthEast, egui::CursorIcon::ResizeNwSe))
    } else if near_l {
        Some((egui::ResizeDirection::West, egui::CursorIcon::ResizeHorizontal))
    } else if near_r {
        Some((egui::ResizeDirection::East, egui::CursorIcon::ResizeHorizontal))
    } else if near_t {
        Some((egui::ResizeDirection::North, egui::CursorIcon::ResizeVertical))
    } else if near_b {
        Some((egui::ResizeDirection::South, egui::CursorIcon::ResizeVertical))
    } else {
        None
    };

    if let Some((dir, cursor)) = dir_and_cursor {
        ctx.set_cursor_icon(cursor);
        if pressed {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
        }
    }
}

fn hlr_multi_view_row(
    ui: &mut egui::Ui,
    items: &[(&'static str, &str)],
    selected: &[String],
    height: f32,
    gap: f32,
) -> Option<&'static str> {
    let n = items.len();
    if n == 0 {
        return None;
    }
    let dark = ui.visuals().dark_mode;
    let total_w = ui.available_width();
    let item_w = ((total_w - gap * (n as f32 - 1.0)) / n as f32).max(20.0);
    let (row_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, height), Sense::hover());
    let mut clicked = None;
    for (i, &(key, label)) in items.iter().enumerate() {
        let x0 = row_rect.left() + i as f32 * (item_w + gap);
        let rect = Rect::from_min_size(Pos2::new(x0, row_rect.top()), Vec2::new(item_w, height));
        let resp = ui.interact(rect, ui.id().with("mv").with(key), Sense::click());
        let is_on = selected.iter().any(|v| v == key);
        let fill = if is_on {
            if dark { Color32::from_rgb(56, 60, 72) } else { Color32::from_rgb(218, 224, 236) }
        } else if resp.hovered() {
            if dark { Color32::from_rgb(30, 32, 39) } else { Color32::from_rgb(232, 236, 244) }
        } else if dark {
            BG_WELL
        } else {
            Color32::from_rgb(241, 244, 249)
        };
        let stroke = if is_on {
            Stroke::new(1.2_f32, if dark { Color32::from_rgb(130, 140, 165) } else { Color32::from_rgb(99, 102, 241) })
        } else {
            Stroke::new(1.0_f32, if dark { Color32::from_rgb(34, 37, 44) } else { Color32::from_rgb(210, 215, 226) })
        };
        let text_col = if is_on {
            if dark { Color32::WHITE } else { Color32::from_rgb(24, 28, 38) }
        } else if resp.hovered() {
            if dark { TEXT_PRIMARY } else { Color32::from_rgb(30, 35, 45) }
        } else if dark {
            TEXT_MUTED
        } else {
            Color32::from_rgb(90, 98, 114)
        };
        let p = ui.painter();
        p.rect_filled(rect, Rounding::same(6.0_f32), fill);
        p.rect_stroke(rect, Rounding::same(6.0_f32), stroke);
        // Adaptive font scaling so labels NEVER overflow or clip awkwardly on narrow sidebars
        let avail_txt_w = (item_w - 6.0).max(12.0);
        let mut fsz = 11.0_f32;
        let mut galley = p.layout_no_wrap(label.to_string(), egui::FontId::proportional(fsz), text_col);
        while galley.size().x > avail_txt_w && fsz > 8.5 {
            fsz -= 0.5;
            galley = p.layout_no_wrap(label.to_string(), egui::FontId::proportional(fsz), text_col);
        }
        let cp = p.with_clip_rect(rect.shrink2(Vec2::new(2.0, 0.0)));
        cp.galley(
            Pos2::new(rect.center().x - galley.size().x * 0.5, rect.center().y - galley.size().y * 0.5),
            galley,
            text_col,
        );
        if resp.clicked() {
            clicked = Some(key);
        }
    }
    clicked
}

fn hlr_divider(ui: &mut egui::Ui) {
    // Borderless modern UI: use clean vertical breathing room instead of hard horizontal divider lines
    ui.add_space(10.0);
}

fn hlr_section_header(
    ui: &mut egui::Ui,
    title: &str,
    expanded: &mut bool,
    enabled: Option<&mut bool>,
) {
    let dark = ui.visuals().dark_mode;
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::click());
    let mut text_x = rect.left();

    if let Some(en) = enabled {
        let cb_rect = Rect::from_min_size(Pos2::new(rect.left(), rect.center().y - 7.0), Vec2::new(14.0, 14.0));
        let cb_resp = ui.interact(cb_rect, ui.id().with(title).with("en"), Sense::click());
        if cb_resp.clicked() {
            *en = !*en;
            if *en {
                *expanded = true;
            }
        }
        let p = ui.painter();
        p.rect_filled(
            cb_rect,
            Rounding::same(3.5_f32),
            if *en { Color32::from_rgb(234, 88, 12) } else if dark { BG_WELL } else { Color32::from_rgb(238, 241, 247) },
        );
        p.rect_stroke(
            cb_rect,
            Rounding::same(3.5_f32),
            Stroke::new(1.0_f32, if *en { Color32::from_rgb(249, 115, 22) } else if dark { BORDER_SUBTLE } else { Color32::from_rgb(190, 196, 210) }),
        );
        if *en {
            p.line_segment(
                [Pos2::new(cb_rect.left() + 3.0, cb_rect.center().y + 0.5), Pos2::new(cb_rect.center().x - 0.5, cb_rect.bottom() - 3.0)],
                Stroke::new(1.6_f32, Color32::WHITE),
            );
            p.line_segment(
                [Pos2::new(cb_rect.center().x - 0.5, cb_rect.bottom() - 3.0), Pos2::new(cb_rect.right() - 2.8, cb_rect.top() + 3.2)],
                Stroke::new(1.6_f32, Color32::WHITE),
            );
        }
        text_x += 20.0;
    }

    if resp.clicked() {
        *expanded = !*expanded;
    }

    let col = if resp.hovered() {
        if dark { TEXT_PRIMARY } else { Color32::from_rgb(20, 24, 34) }
    } else if dark {
        Color32::from_rgb(172, 177, 188)
    } else {
        Color32::from_rgb(72, 80, 96)
    };
    let p = ui.painter();
    let title_clip = Rect::from_min_max(rect.min, Pos2::new((rect.right() - 16.0).max(text_x + 10.0), rect.max.y));
    p.with_clip_rect(title_clip).text(
        Pos2::new(text_x, rect.center().y),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(11.0),
        col,
    );

    // Chevron on right (v when expanded, > when collapsed)
    let cx = rect.right() - 7.0;
    let cy = rect.center().y;
    let st = Stroke::new(1.4_f32, col);
    if *expanded {
        p.line_segment([Pos2::new(cx - 4.0, cy - 2.0), Pos2::new(cx, cy + 2.5)], st);
        p.line_segment([Pos2::new(cx, cy + 2.5), Pos2::new(cx + 4.0, cy - 2.0)], st);
    } else {
        p.line_segment([Pos2::new(cx - 2.0, cy - 4.0), Pos2::new(cx + 2.5, cy)], st);
        p.line_segment([Pos2::new(cx + 2.5, cy), Pos2::new(cx - 2.0, cy + 4.0)], st);
    }
}

fn hlr_orange_toggle(ui: &mut egui::Ui, value: &mut bool) {
    let dark = ui.visuals().dark_mode;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(36.0, 18.0), Sense::click());
    if resp.clicked() {
        *value = !*value;
    }
    let p = ui.painter();
    let bg = if *value {
        Color32::from_rgb(234, 88, 12)
    } else if dark {
        Color32::from_rgb(40, 43, 52)
    } else {
        Color32::from_rgb(200, 206, 218)
    };
    p.rect_filled(rect, Rounding::same(9.0_f32), bg);
    let knob_x = if *value { rect.right() - 9.0 } else { rect.left() + 9.0 };
    p.circle_filled(Pos2::new(knob_x, rect.center().y), 6.5, Color32::WHITE);
}

fn hlr_drag_box(
    ui: &mut egui::Ui,
    val: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    speed: f32,
    decimals: usize,
    width: f32,
) {
    let dark = ui.visuals().dark_mode;
    let inner_w = (width - 12.0).max(24.0);
    let inner_h = 18.0_f32;
    egui::Frame::none()
        .fill(if dark { BG_WELL } else { Color32::from_rgb(241, 244, 249) })
        .rounding(Rounding::same(7.0_f32))
        .stroke(Stroke::new(1.0_f32, if dark { Color32::from_rgb(44, 48, 58) } else { Color32::from_rgb(206, 212, 224) }))
        .inner_margin(egui::Margin::symmetric(6.0, 4.0))
        .show(ui, |ui| {
            ui.set_min_size(Vec2::new(inner_w, inner_h));
            ui.set_max_size(Vec2::new(inner_w, inner_h));
            ui.allocate_ui_with_layout(
                Vec2::new(inner_w, inner_h),
                egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                |ui| {
                    ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                    ui.visuals_mut().widgets.hovered.weak_bg_fill = Color32::TRANSPARENT;
                    ui.visuals_mut().widgets.active.weak_bg_fill = Color32::TRANSPARENT;
                    ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
                    ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::NONE;
                    ui.add(
                        egui::DragValue::new(val)
                            .range(range)
                            .speed(speed)
                            .fixed_decimals(decimals),
                    );
                },
            );
        });
}

fn hlr_num_row_1(
    ui: &mut egui::Ui,
    label: &str,
    val: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    speed: f32,
    decimals: usize,
    enabled: bool,
) {
    let lbl_col = if ui.visuals().dark_mode { TEXT_MUTED } else { Color32::from_rgb(86, 94, 110) };
    ui.add_enabled_ui(enabled, |ui| {
        ui.add(egui::Label::new(RichText::new(label).size(10.5).color(lbl_col)).truncate());
        let w = ui.available_width();
        hlr_drag_box(ui, val, range, speed, decimals, w);
    });
}

fn hlr_num_row_2(
    ui: &mut egui::Ui,
    a: (&str, &mut f32, std::ops::RangeInclusive<f32>, f32, usize),
    b: (&str, &mut f32, std::ops::RangeInclusive<f32>, f32, usize),
) {
    let lbl_col = if ui.visuals().dark_mode { TEXT_MUTED } else { Color32::from_rgb(86, 94, 110) };
    let w = ui.available_width();
    let gap = 6.0_f32;
    let cw = (w - gap) * 0.5;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        ui.vertical(|ui| {
            ui.set_width(cw);
            ui.add(egui::Label::new(RichText::new(a.0).size(10.5).color(lbl_col)).truncate());
            hlr_drag_box(ui, a.1, a.2, a.3, a.4, cw);
        });
        ui.vertical(|ui| {
            ui.set_width(cw);
            ui.add(egui::Label::new(RichText::new(b.0).size(10.5).color(lbl_col)).truncate());
            hlr_drag_box(ui, b.1, b.2, b.3, b.4, cw);
        });
    });
}

fn hlr_num_row_3(
    ui: &mut egui::Ui,
    a: (&str, &mut f32, std::ops::RangeInclusive<f32>, f32, usize),
    b: (&str, &mut f32, std::ops::RangeInclusive<f32>, f32, usize),
    c: (&str, &mut f32, std::ops::RangeInclusive<f32>, f32, usize),
) {
    let lbl_col = if ui.visuals().dark_mode { TEXT_MUTED } else { Color32::from_rgb(86, 94, 110) };
    let w = ui.available_width();
    let gap = 5.0_f32;
    let cw = (w - gap * 2.0) / 3.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (lbl, val, rng, spd, dec) in [a, b, c] {
            ui.vertical(|ui| {
                ui.set_width(cw);
                ui.add(egui::Label::new(RichText::new(lbl).size(10.5).color(lbl_col)).truncate());
                hlr_drag_box(ui, val, rng, spd, dec, cw);
            });
        }
    });
}

fn hlr_num_row_3_bare(
    ui: &mut egui::Ui,
    a: (&mut f32, std::ops::RangeInclusive<f32>, f32, usize),
    b: (&mut f32, std::ops::RangeInclusive<f32>, f32, usize),
    c: (&mut f32, std::ops::RangeInclusive<f32>, f32, usize),
) {
    let w = ui.available_width();
    let gap = 5.0_f32;
    let cw = (w - gap * 2.0) / 3.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (val, rng, spd, dec) in [a, b, c] {
            hlr_drag_box(ui, val, rng, spd, dec, cw);
        }
    });
}

fn hlr_check_num_row_3(
    ui: &mut egui::Ui,
    a: (&str, &mut bool, &mut f32),
    b: (&str, &mut bool, &mut f32),
    c: (&str, &mut bool, &mut f32),
) {
    let w = ui.available_width();
    let gap = 5.0_f32;
    let cw = (w - gap * 2.0) / 3.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (lbl, on, val) in [a, b, c] {
            ui.vertical(|ui| {
                ui.set_width(cw);
                ui.checkbox(on, RichText::new(lbl).size(10.5).color(TEXT_MUTED));
                ui.add_enabled_ui(*on, |ui| {
                    hlr_drag_box(ui, val, 0.0..=5.0, 0.005, 2, cw);
                });
            });
        }
    });
}

fn hlr_check_num_row_2(
    ui: &mut egui::Ui,
    a: (&str, &mut bool, &mut f32),
    b: (&str, &mut bool, &mut f32),
) {
    let w = ui.available_width();
    let gap = 6.0_f32;
    let cw = (w - gap) * 0.5;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (lbl, on, val) in [a, b] {
            ui.vertical(|ui| {
                ui.set_width(cw);
                ui.checkbox(on, RichText::new(lbl).size(10.5).color(TEXT_MUTED));
                ui.add_enabled_ui(*on, |ui| {
                    hlr_drag_box(ui, val, 0.0..=5.0, 0.005, 2, cw);
                });
            });
        }
    });
}

fn tr<'a>(is_zh: bool, zh: &'a str, en: &'a str) -> &'a str {
    if is_zh { zh } else { en }
}

fn display_snap_name(raw: &str, is_zh: bool) -> String {
    if is_zh {
        raw.replace("Sketch #", "线稿 #")
            .replace("Drawing #", "工程图 #")
            .replace("Current View", "当前视角")
            .replace("Standard View", "标准视图")
            .replace("Multi-View", "多视图")
    } else {
        raw.replace("线稿 #", "Sketch #")
            .replace("工程图 #", "Drawing #")
            .replace("当前视角", "Current View")
            .replace("标准视图", "Standard View")
            .replace("视图组合", " Views")
            .replace("多视图", "Multi-View")
            .replace("左上等轴", "Top Left")
            .replace("右上等轴", "Top Right")
            .replace("左下仰轴", "Bottom Left")
            .replace("右下仰轴", "Bottom Right")
            .replace("顶视", "Top")
            .replace("正视", "Front")
            .replace("右视", "Right")
            .replace("左视", "Left")
            .replace("底视", "Bottom")
    }
}

fn status_pill(ui: &mut egui::Ui, ok: bool, label: &str, is_zh: bool, show_state: bool, tooltip: &str) {
    let dark = ui.visuals().dark_mode;
    let (dot_col, txt_col, state) = if ok {
        let tc = if dark { ACCENT_TEAL } else { Color32::from_rgb(13, 148, 136) };
        (tc, tc, tr(is_zh, "已连接", "Online"))
    } else {
        let rc = if dark { Color32::from_rgb(200, 125, 125) } else { Color32::from_rgb(185, 28, 28) };
        (ACCENT_RED, rc, tr(is_zh, "已断开", "Offline"))
    };
    let text = if show_state { format!("{} {}", label, state) } else { label.to_string() };
    let font = egui::FontId::proportional(11.5);
    let galley = ui.painter().layout_no_wrap(text, font, txt_col);
    let w = 8.0 + 6.0 + 6.0 + galley.size().x + 8.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::hover());
    let bg = if ok {
        Color32::from_rgba_unmultiplied(16, 185, 129, if dark { 20 } else { 28 })
    } else {
        Color32::from_rgba_unmultiplied(239, 68, 68, if dark { 18 } else { 24 })
    };
    let border = if ok {
        Color32::from_rgba_unmultiplied(16, 185, 129, if dark { 55 } else { 85 })
    } else {
        Color32::from_rgba_unmultiplied(239, 68, 68, if dark { 50 } else { 80 })
    };
    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(11.0), bg);
    p.rect_stroke(rect, Rounding::same(11.0), Stroke::new(1.0_f32, border));
    p.circle_filled(Pos2::new(rect.left() + 10.0, rect.center().y), 3.1, dot_col);
    p.galley(
        Pos2::new(rect.left() + 18.0, rect.center().y - galley.size().y * 0.5),
        galley,
        txt_col,
    );
    let _ = resp.on_hover_text(tooltip);
}

fn hlr_geom_signature(o: &HiddenLineOptions) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    o.shaded_enabled.hash(&mut h);
    o.pixel_scale.to_bits().hash(&mut h);
    o.hidden_enabled.hash(&mut h);
    o.planar_enabled.hash(&mut h);
    (o.planar_spacing.to_bits()).hash(&mut h);
    for v in o.planar_axis {
        v.to_bits().hash(&mut h);
    }
    o.radial_enabled.hash(&mut h);
    o.radial_around_on.hash(&mut h);
    o.radial_around.to_bits().hash(&mut h);
    o.radial_along_on.hash(&mut h);
    o.radial_along.to_bits().hash(&mut h);
    o.radial_about_on.hash(&mut h);
    o.radial_about.to_bits().hash(&mut h);
    o.param_enabled.hash(&mut h);
    o.param_u_on.hash(&mut h);
    o.param_u.to_bits().hash(&mut h);
    o.param_v_on.hash(&mut h);
    o.param_v.to_bits().hash(&mut h);
    o.curve_chord_tolerance.to_bits().hash(&mut h);
    o.curve_chord_angle.to_bits().hash(&mut h);
    h.finish()
}

#[cfg(target_os = "windows")]
fn apply_win11_rounded_corners() -> bool {
    use std::ffi::c_void;
    type HWND = *mut c_void;
    type BOOL = i32;
    type LPARAM = isize;
    type WNDENUMPROC = unsafe extern "system" fn(HWND, LPARAM) -> BOOL;

    #[repr(C)]
    struct RECT {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(lpEnumFunc: WNDENUMPROC, lParam: LPARAM) -> BOOL;
        fn GetWindowThreadProcessId(hWnd: HWND, lpdwProcessId: *mut u32) -> u32;
        fn IsWindowVisible(hWnd: HWND) -> BOOL;
        fn GetWindowRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcessId() -> u32;
        fn LoadLibraryA(lpLibFileName: *const u8) -> *mut c_void;
        fn GetProcAddress(hModule: *mut c_void, lpProcName: *const u8) -> *mut c_void;
    }

    type DwmSetWindowAttributeFn =
        unsafe extern "system" fn(HWND, u32, *const c_void, u32) -> i32;

    struct FindCtx {
        pid: u32,
        hwnd: HWND,
    }
    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam as *mut FindCtx);
        let mut wpid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut wpid);
        if wpid == ctx.pid && IsWindowVisible(hwnd) != 0 {
            let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            if GetWindowRect(hwnd, &mut r) != 0 && (r.right - r.left) >= 300 && (r.bottom - r.top) >= 200 {
                ctx.hwnd = hwnd;
                return 0;
            }
        }
        1
    }

    unsafe {
        let mut ctx = FindCtx {
            pid: GetCurrentProcessId(),
            hwnd: std::ptr::null_mut(),
        };
        EnumWindows(enum_cb, (&mut ctx as *mut FindCtx) as LPARAM);
        if ctx.hwnd.is_null() {
            return false;
        }
        let dwm = LoadLibraryA(b"dwmapi.dll\0".as_ptr());
        if dwm.is_null() {
            return true;
        }
        let proc_ptr = GetProcAddress(dwm, b"DwmSetWindowAttribute\0".as_ptr());
        if proc_ptr.is_null() {
            return true;
        }
        let dwm_set: DwmSetWindowAttributeFn = std::mem::transmute(proc_ptr);
        // DWMWA_WINDOW_CORNER_PREFERENCE = 33, DWMWCP_ROUND = 2 (Windows 11 native rounded corners)
        let pref: u32 = 2;
        let hr = dwm_set(
            ctx.hwnd,
            33,
            (&pref as *const u32) as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );
        // DWMWA_BORDER_COLOR = 34 (subtle dark industrial 1px frame matching reference)
        let border_bgr: u32 = 0x00342F2A;
        let _ = dwm_set(
            ctx.hwnd,
            34,
            (&border_bgr as *const u32) as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );
        hr == 0
    }
}

#[cfg(not(target_os = "windows"))]
fn apply_win11_rounded_corners() -> bool {
    true
}

fn decode_base64_bytes(input: &str) -> Option<Vec<u8>> {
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

fn decode_png_b64_to_color_image(b64: &str) -> Option<egui::ColorImage> {
    let bytes = decode_base64_bytes(b64)?;
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let raw = &buf[..info.buffer_size()];
    let w = info.width as usize;
    let h = info.height as usize;
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => {
            let mut v = Vec::with_capacity(w * h * 4);
            for c in raw.chunks_exact(3) {
                v.extend_from_slice(&[c[0], c[1], c[2], 255]);
            }
            v
        }
        png::ColorType::GrayscaleAlpha => {
            let mut v = Vec::with_capacity(w * h * 4);
            for c in raw.chunks_exact(2) {
                v.extend_from_slice(&[c[0], c[0], c[0], c[1]]);
            }
            v
        }
        png::ColorType::Grayscale => {
            let mut v = Vec::with_capacity(w * h * 4);
            for &g in raw {
                v.extend_from_slice(&[g, g, g, 255]);
            }
            v
        }
        _ => return None,
    };
    Some(egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba))
}

fn paint_line_layers(
    painter: &egui::Painter,
    rect: Rect,
    layers: &LineLayers,
    vis: &LayerVisibility,
    light_bg: bool,
    weight_scale: f32,
    hlr_opts: Option<&HiddenLineOptions>,
) {
    let is_thumb = weight_scale < 0.85;
    let map_margin = if is_thumb { 1.5 } else { 8.0 };
    let mapped = map_to_canvas(layers, rect.width() as f64, rect.height() as f64, map_margin);
    let ox = rect.left();
    let oy = rect.top();

    let use_colors = hlr_opts.map(|o| o.use_colors).unwrap_or(true);
    let (sil_rgb, vis_rgb, sm_rgb) = if light_bg {
        (
            hlr_opts.map(|o| o.silhouette_color).unwrap_or(vis.silhouette_color),
            hlr_opts.map(|o| o.visible_color).unwrap_or(vis.visible_color),
            hlr_opts.map(|o| o.smooth_color).unwrap_or(vis.smooth_color),
        )
    } else {
        (
            hlr_opts.map(|o| o.dark_silhouette_color).unwrap_or([245, 247, 252]),
            hlr_opts.map(|o| o.dark_visible_color).unwrap_or([212, 218, 228]),
            hlr_opts.map(|o| o.dark_smooth_color).unwrap_or([212, 218, 228]),
        )
    };
    let (col_sil, col_sharp, col_smooth, col_hidden) = (
        Color32::from_rgb(sil_rgb[0], sil_rgb[1], sil_rgb[2]),
        Color32::from_rgb(vis_rgb[0], vis_rgb[1], vis_rgb[2]),
        Color32::from_rgb(sm_rgb[0], sm_rgb[1], sm_rgb[2]),
        if light_bg {
            Color32::from_rgb(115, 122, 136)
        } else {
            Color32::from_rgb(138, 144, 158)
        },
    );

    let (w_sil, w_sharp, w_smooth, w_hidden, dash_len, dash_gap) = if is_thumb {
        (
            0.95_f32,
            0.42_f32,
            0.42_f32,
            0.32_f32,
            3.5_f32,
            3.0_f32,
        )
    } else if let Some(o) = hlr_opts {
        let w_inner = (o.visible_stroke * 2.4).clamp(0.4, 12.0);
        (
            (o.silhouette_stroke * 3.2).clamp(0.4, 14.0),
            w_inner,
            w_inner,
            (o.hidden_stroke * 2.4).clamp(0.4, 10.0),
            (o.dash_length * 2.0).clamp(1.5, 48.0),
            (o.dash_gap * 2.0).clamp(1.0, 48.0),
        )
    } else {
        let w_inner = (1.6 * weight_scale).max(1.0);
        (
            (2.6 * weight_scale).max(1.4),
            w_inner,
            w_inner,
            (1.0 * weight_scale).max(0.7),
            6.0,
            5.0,
        )
    };

    let pick_col = |cols: &[Option<[u8; 3]>], idx: usize, fallback: Color32| -> Color32 {
        if use_colors {
            if let Some([r, g, b]) = cols.get(idx).copied().flatten() {
                return Color32::from_rgb(r, g, b);
            }
        }
        fallback
    };

    // Bottom-to-top draw order matching Affinity: 01_Silhouette fill + stroke at bottom, then 04, 03, 02 on top
    if vis.silhouette {
        let sil_fill = vis.silhouette_fill.or_else(|| {
            hlr_opts.and_then(|o| {
                if o.silhouette_fill_enabled {
                    Some(o.silhouette_fill_color)
                } else {
                    None
                }
            })
        });
        if let Some([fr, fg, fb]) = sil_fill {
            let fill_col = Color32::from_rgb(fr, fg, fb);
            for pl in &mapped.silhouette {
                draw_filled_polygon_concave(painter, pl, ox, oy, fill_col);
            }
        }
        let stroke = Stroke::new(w_sil, col_sil);
        for pl in &mapped.silhouette {
            draw_solid_polyline(painter, pl, ox, oy, stroke);
        }
    }
    if vis.hidden {
        for (idx, pl) in mapped.hidden.iter().enumerate() {
            let stroke = Stroke::new(w_hidden, pick_col(&mapped.hidden_colors, idx, col_hidden));
            draw_dashed_polyline(painter, pl, ox, oy, stroke, dash_len, dash_gap);
        }
    }
    if vis.smooth {
        for (idx, pl) in mapped.smooth.iter().enumerate() {
            let stroke = Stroke::new(w_smooth, pick_col(&mapped.smooth_colors, idx, col_smooth));
            draw_solid_polyline(painter, pl, ox, oy, stroke);
        }
    }
    if vis.sharp {
        for (idx, pl) in mapped.sharp.iter().enumerate() {
            let stroke = Stroke::new(w_sharp, pick_col(&mapped.sharp_colors, idx, col_sharp));
            draw_solid_polyline(painter, pl, ox, oy, stroke);
        }
    }
}

fn draw_filled_polygon_concave(
    painter: &egui::Painter,
    pl: &[[f64; 2]],
    ox: f32,
    oy: f32,
    fill: Color32,
) {
    if pl.len() < 4 {
        return;
    }
    let first = pl[0];
    let last = *pl.last().unwrap();
    if (first[0] - last[0]).hypot(first[1] - last[1]) > 2.0 {
        return;
    }
    // Deduplicate consecutive near-identical vertices so ear-clipping stays fast and stable
    let mut ring: Vec<[f64; 2]> = Vec::with_capacity(pl.len());
    for &p in &pl[..pl.len() - 1] {
        if let Some(&prev) = ring.last() {
            if (p[0] - prev[0]).hypot(p[1] - prev[1]) < 0.35 {
                continue;
            }
        }
        ring.push(p);
    }
    while ring.len() >= 3 {
        let a = ring[0];
        let b = *ring.last().unwrap();
        if (a[0] - b[0]).hypot(a[1] - b[1]) < 0.35 {
            ring.pop();
        } else {
            break;
        }
    }
    if ring.len() < 3 {
        return;
    }
    // Ensure counter-clockwise orientation in Y-down screen space (signed area > 0)
    let mut area2 = 0.0_f64;
    for i in 0..ring.len() {
        let a = ring[i];
        let b = ring[(i + 1) % ring.len()];
        area2 += a[0] * b[1] - b[0] * a[1];
    }
    if area2.abs() < 1e-6 {
        return;
    }
    if area2 < 0.0 {
        ring.reverse();
    }

    let cross2 = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| -> f64 {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let pt_in_tri = |p: [f64; 2], a: [f64; 2], b: [f64; 2], c: [f64; 2]| -> bool {
        let c1 = cross2(a, b, p);
        let c2 = cross2(b, c, p);
        let c3 = cross2(c, a, p);
        c1 >= -1e-9 && c2 >= -1e-9 && c3 >= -1e-9
    };

    let mut mesh = egui::Mesh::default();
    mesh.vertices.reserve(ring.len());
    for &p in &ring {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: Pos2::new(ox + p[0] as f32, oy + p[1] as f32),
            uv: egui::epaint::WHITE_UV,
            color: fill,
        });
    }

    let mut idx: Vec<usize> = (0..ring.len()).collect();
    let mut guard = 0usize;
    let max_iters = ring.len().saturating_mul(3).max(16);
    while idx.len() > 3 && guard < max_iters {
        guard += 1;
        let m = idx.len();
        let mut clipped = false;
        for i in 0..m {
            let i_prev = idx[(i + m - 1) % m];
            let i_curr = idx[i];
            let i_next = idx[(i + 1) % m];
            let a = ring[i_prev];
            let b = ring[i_curr];
            let c = ring[i_next];
            if cross2(a, b, c) <= 1e-9 {
                continue;
            }
            let min_x = a[0].min(b[0]).min(c[0]);
            let max_x = a[0].max(b[0]).max(c[0]);
            let min_y = a[1].min(b[1]).min(c[1]);
            let max_y = a[1].max(b[1]).max(c[1]);
            let mut any_inside = false;
            for &other in &idx {
                if other == i_prev || other == i_curr || other == i_next {
                    continue;
                }
                let p = ring[other];
                if p[0] < min_x || p[0] > max_x || p[1] < min_y || p[1] > max_y {
                    continue;
                }
                if pt_in_tri(p, a, b, c) {
                    any_inside = true;
                    break;
                }
            }
            if !any_inside {
                mesh.indices.push(i_prev as u32);
                mesh.indices.push(i_curr as u32);
                mesh.indices.push(i_next as u32);
                idx.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            // Degenerate/collinear vertex fallback: drop the flattest vertex to continue cleanly
            let mut best_i = 0usize;
            let mut best_abs = f64::INFINITY;
            for i in 0..m {
                let a = ring[idx[(i + m - 1) % m]];
                let b = ring[idx[i]];
                let c = ring[idx[(i + 1) % m]];
                let cr = cross2(a, b, c).abs();
                if cr < best_abs {
                    best_abs = cr;
                    best_i = i;
                }
            }
            let i_prev = idx[(best_i + m - 1) % m];
            let i_curr = idx[best_i];
            let i_next = idx[(best_i + 1) % m];
            if cross2(ring[i_prev], ring[i_curr], ring[i_next]) > 0.0 {
                mesh.indices.push(i_prev as u32);
                mesh.indices.push(i_curr as u32);
                mesh.indices.push(i_next as u32);
            }
            idx.remove(best_i);
        }
    }
    if idx.len() == 3 {
        mesh.indices.push(idx[0] as u32);
        mesh.indices.push(idx[1] as u32);
        mesh.indices.push(idx[2] as u32);
    }
    if !mesh.indices.is_empty() {
        painter.add(egui::Shape::mesh(mesh));
    }
}

fn draw_solid_polyline(painter: &egui::Painter, pl: &[[f64; 2]], ox: f32, oy: f32, stroke: Stroke) {
    if pl.len() < 2 {
        return;
    }
    let pts: Vec<Pos2> = pl
        .iter()
        .map(|p| Pos2::new(ox + p[0] as f32, oy + p[1] as f32))
        .collect();
    painter.add(egui::Shape::line(pts, stroke));
}

fn draw_dashed_polyline(
    painter: &egui::Painter,
    pl: &[[f64; 2]],
    ox: f32,
    oy: f32,
    stroke: Stroke,
    dash_len: f32,
    gap_len: f32,
) {
    for w in pl.windows(2) {
        let a = Pos2::new(ox + w[0][0] as f32, oy + w[0][1] as f32);
        let b = Pos2::new(ox + w[1][0] as f32, oy + w[1][1] as f32);
        let delta = b - a;
        let total = delta.length();
        if total < 0.5 {
            continue;
        }
        let dir = delta / total;
        let mut pos = 0.0_f32;
        while pos < total {
            let end = (pos + dash_len).min(total);
            painter.line_segment([a + dir * pos, a + dir * end], stroke);
            pos += dash_len + gap_len;
        }
    }
}

fn install_cjk_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let candidates = [
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\msyh.ttf",
        r"C:\Windows\Fonts\simhei.ttf",
        r"C:\Windows\Fonts\msyhbd.ttc",
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("cjk".to_owned(), FontData::from_owned(bytes));
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "cjk".to_owned());
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .push("cjk".to_owned());
            break;
        }
    }
    ctx.set_fonts(fonts);
}

fn display_preset_name(name: &str, zh: bool) -> String {
    if !zh {
        if let Some(rest) = name.strip_prefix("方案 ") {
            return format!("Preset {}", rest);
        }
        if let Some(rest) = name.strip_prefix("方案") {
            return format!("Preset {}", rest.trim());
        }
    } else if let Some(rest) = name.strip_prefix("Preset ") {
        return format!("方案 {}", rest);
    }
    name.to_string()
}

fn format_hex_rgb(c: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

fn parse_hex_color_flexible(raw: &str) -> Option<[u8; 3]> {
    let cleaned = raw
        .trim()
        .trim_matches(|ch: char| ch == '"' || ch == '\'' || ch == ';' || ch == ',');
    let h = cleaned.strip_prefix('#').unwrap_or(cleaned).trim();
    if h.len() == 3 && h.chars().all(|c| c.is_ascii_hexdigit()) {
        let b = h.as_bytes();
        let d = |ch: u8| -> Option<u8> {
            let v = u8::from_str_radix(std::str::from_utf8(&[ch]).ok()?, 16).ok()?;
            Some(v * 17)
        };
        return Some([d(b[0])?, d(b[1])?, d(b[2])?]);
    }
    if (h.len() == 6 || h.len() == 8) && h.chars().all(|c| c.is_ascii_hexdigit()) {
        let r = u8::from_str_radix(&h[0..2], 16).ok()?;
        let g = u8::from_str_radix(&h[2..4], 16).ok()?;
        let b = u8::from_str_radix(&h[4..6], 16).ok()?;
        return Some([r, g, b]);
    }
    None
}

#[cfg(windows)]
fn get_clipboard_text_win32() -> Option<String> {
    use std::ffi::c_void;
    const CF_UNICODETEXT: u32 = 13;
    #[link(name = "user32")]
    extern "system" {
        fn OpenClipboard(hWndNewOwner: *mut c_void) -> i32;
        fn GetClipboardData(uFormat: u32) -> *mut c_void;
        fn CloseClipboard() -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalLock(hMem: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(hMem: *mut c_void) -> i32;
    }
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return None;
        }
        let h = GetClipboardData(CF_UNICODETEXT);
        let result = if !h.is_null() {
            let ptr = GlobalLock(h) as *const u16;
            if !ptr.is_null() {
                let mut len = 0usize;
                while *ptr.add(len) != 0 && len < 4096 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                let s = String::from_utf16_lossy(slice);
                GlobalUnlock(h);
                Some(s)
            } else {
                None
            }
        } else {
            None
        };
        CloseClipboard();
        result
    }
}

#[cfg(not(windows))]
fn get_clipboard_text_win32() -> Option<String> {
    None
}

#[cfg(windows)]
fn set_clipboard_text_win32(text: &str) -> bool {
    use std::ffi::c_void;
    const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 0x0002;
    #[link(name = "user32")]
    extern "system" {
        fn OpenClipboard(hWndNewOwner: *mut c_void) -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(uFormat: u32, hMem: *mut c_void) -> *mut c_void;
        fn CloseClipboard() -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalAlloc(uFlags: u32, dwBytes: usize) -> *mut c_void;
        fn GlobalLock(hMem: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(hMem: *mut c_void) -> i32;
        fn GlobalFree(hMem: *mut c_void) -> *mut c_void;
    }
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = wide.len() * 2;
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return false;
        }
        EmptyClipboard();
        let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if hmem.is_null() {
            CloseClipboard();
            return false;
        }
        let dst = GlobalLock(hmem) as *mut u16;
        if dst.is_null() {
            GlobalFree(hmem);
            CloseClipboard();
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
        GlobalUnlock(hmem);
        let ok = !SetClipboardData(CF_UNICODETEXT, hmem).is_null();
        if !ok {
            GlobalFree(hmem);
        }
        CloseClipboard();
        ok
    }
}

#[cfg(not(windows))]
fn set_clipboard_text_win32(_text: &str) -> bool {
    false
}

/// Detect Ctrl+C (copy HEX) / Ctrl+V (paste HEX) while the mouse hovers over any color swatch.
fn check_hover_copy_paste(ui: &egui::Ui, hovered: bool, current_rgb: [u8; 3]) -> (Option<String>, Option<[u8; 3]>) {
    if !hovered || ui.ctx().wants_keyboard_input() {
        return (None, None);
    }
    let mut do_copy = false;
    let mut pasted_text: Option<String> = None;
    let mut ctrl_v_pressed = false;
    ui.input(|i| {
        for ev in &i.events {
            match ev {
                egui::Event::Copy => do_copy = true,
                egui::Event::Paste(txt) => pasted_text = Some(txt.clone()),
                _ => {}
            }
        }
        if (i.modifiers.ctrl || i.modifiers.command) && i.key_pressed(egui::Key::C) {
            do_copy = true;
        }
        if (i.modifiers.ctrl || i.modifiers.command) && i.key_pressed(egui::Key::V) {
            ctrl_v_pressed = true;
        }
    });
    let copied = if do_copy {
        let hex = format_hex_rgb(current_rgb);
        set_clipboard_text_win32(&hex);
        ui.ctx().copy_text(hex.clone());
        Some(hex)
    } else {
        None
    };
    let pasted = if let Some(txt) = pasted_text {
        parse_hex_color_flexible(&txt)
    } else if ctrl_v_pressed {
        get_clipboard_text_win32().and_then(|t| parse_hex_color_flexible(&t))
    } else {
        None
    };
    (copied, pasted)
}

/// Compact inline HEX input box (#RRGGBB) synced with an RGB color array.
fn inline_hex_input(ui: &mut egui::Ui, id_salt: &str, col: &mut [u8; 3]) -> bool {
    let id = ui.make_persistent_id(id_salt);
    let synced_hex = format_hex_rgb(*col);
    let mut buf = ui.data_mut(|d| {
        d.get_temp::<(String, [u8; 3])>(id)
            .map(|(s, last)| if last == *col { s } else { synced_hex.clone() })
            .unwrap_or_else(|| synced_hex.clone())
    });
    let resp = ui.add(
        egui::TextEdit::singleline(&mut buf)
            .desired_width(64.0)
            .font(egui::FontId::monospace(10.5))
            .hint_text("#RRGGBB"),
    );
    let mut changed = false;
    if resp.changed() {
        if let Some(rgb) = parse_hex_color_flexible(&buf) {
            if rgb != *col {
                *col = rgb;
                changed = true;
            }
        }
    }
    if resp.lost_focus() {
        if let Some(rgb) = parse_hex_color_flexible(&buf) {
            if rgb != *col {
                *col = rgb;
                changed = true;
            }
            buf = format_hex_rgb(*col);
        } else {
            buf = format_hex_rgb(*col);
        }
    }
    ui.data_mut(|d| d.insert_temp(id, (buf, *col)));
    changed
}

/// Custom color swatch with:
/// 1) Hover Ctrl+C to copy #RRGGBB and Ctrl+V to paste HEX from clipboard;
/// 2) Click popup with full color wheel + HEX input + Copy/Paste buttons.
fn color_swatch_with_hex_popup(
    ui: &mut egui::Ui,
    id_salt: String,
    col: &mut [u8; 3],
    size: Vec2,
    zh: bool,
) -> (bool, Option<String>) {
    let popup_id = ui.make_persistent_id(&id_salt);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(4.5), Color32::from_rgb(col[0], col[1], col[2]));
    let border = if resp.hovered() || ui.memory(|m| m.is_popup_open(popup_id)) {
        Stroke::new(1.8_f32, ACCENT_AMBER)
    } else {
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(150, 158, 175, 140))
    };
    p.rect_stroke(rect, Rounding::same(4.5), border);

    let tip = if zh {
        format!("{} · 点击选色/输 HEX · 悬停 Ctrl+C 复制 / Ctrl+V 粘贴", format_hex_rgb(*col))
    } else {
        format!("{} · Click for picker/HEX · Hover Ctrl+C copy / Ctrl+V paste", format_hex_rgb(*col))
    };
    let resp = resp.on_hover_text(tip);

    let mut changed = false;
    let mut notice: Option<String> = None;

    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }

    let (copied, pasted) = check_hover_copy_paste(ui, resp.hovered(), *col);
    if let Some(hx) = copied {
        notice = Some(if zh { format!("已复制颜色 {}", hx) } else { format!("Copied {}", hx) });
    }
    if let Some(rgb) = pasted {
        if rgb != *col {
            *col = rgb;
            changed = true;
        }
        notice = Some(if zh {
            format!("已粘贴颜色 {}", format_hex_rgb(rgb))
        } else {
            format!("Pasted {}", format_hex_rgb(rgb))
        });
    }

    egui::popup_below_widget(
        ui,
        popup_id,
        &resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(220.0);
            let mut c32 = Color32::from_rgb(col[0], col[1], col[2]);
            if egui::color_picker::color_picker_color32(ui, &mut c32, egui::color_picker::Alpha::Opaque) {
                let next = [c32.r(), c32.g(), c32.b()];
                if next != *col {
                    *col = next;
                    changed = true;
                }
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("HEX").size(10.5).strong());
                if inline_hex_input(ui, &format!("{}_popup_hex", id_salt), col) {
                    changed = true;
                }
                if ui.small_button(tr(zh, "复制", "Copy")).clicked() {
                    let hx = format_hex_rgb(*col);
                    set_clipboard_text_win32(&hx);
                    ui.ctx().copy_text(hx.clone());
                    notice = Some(if zh { format!("已复制颜色 {}", hx) } else { format!("Copied {}", hx) });
                }
                if ui.small_button(tr(zh, "粘贴", "Paste")).clicked() {
                    if let Some(rgb) = get_clipboard_text_win32().and_then(|t| parse_hex_color_flexible(&t)) {
                        *col = rgb;
                        changed = true;
                        notice = Some(if zh {
                            format!("已粘贴颜色 {}", format_hex_rgb(rgb))
                        } else {
                            format!("Pasted {}", format_hex_rgb(rgb))
                        });
                    }
                }
            });
        },
    );

    (changed, notice)
}

fn apply_ui_theme(ctx: &egui::Context, light: bool) {
    let pal = if light { UiPalette::light() } else { UiPalette::dark() };
    let mut visuals = if light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    visuals.window_fill = pal.app;
    visuals.panel_fill = pal.app;
    visuals.extreme_bg_color = pal.well;
    visuals.widgets.inactive.bg_fill = pal.well;
    visuals.widgets.hovered.bg_fill = pal.pill_active;
    visuals.widgets.active.bg_fill = pal.pill_active;
    visuals.selection.bg_fill = ACCENT_AMBER;
    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        // Slim non-overlapping scrollbar so it NEVER covers right-edge switches or color swatches
        let mut sc = egui::style::ScrollStyle::solid();
        sc.bar_width = 5.0;
        sc.bar_inner_margin = 6.0;
        sc.bar_outer_margin = 2.0;
        sc.handle_min_length = 28.0;
        sc.foreground_color = false;
        style.spacing.scroll = sc;
    });
}

fn load_app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/icon_256.png");
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes.as_slice()));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    if info.color_type != png::ColorType::Rgba {
        return None;
    }
    buf.truncate(info.buffer_size());
    Some(egui::IconData {
        rgba: buf,
        width: info.width,
        height: info.height,
    })
}

fn main() {
    let log_path = std::env::temp_dir().join("plastiline_boot.log");
    let _ = std::fs::write(&log_path, "main() start\n");
    std::panic::set_hook(Box::new(|info| {
        let p = std::env::temp_dir().join("plastiline_crash.log");
        let _ = std::fs::write(&p, format!("PANIC: {}\n", info));
    }));
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("PLASTILINE — Plasticity → Affinity 线稿工作台")
        .with_inner_size([1160.0, 740.0])
        .with_min_inner_size([560.0, 380.0])
        .with_resizable(true)
        .with_position([160.0, 120.0])
        .with_decorations(false)
        .with_transparent(false);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let res = eframe::run_native(
        "PLASTILINE",
        options,
        Box::new(|cc| {
            let _ = std::fs::OpenOptions::new()
                .append(true)
                .open(std::env::temp_dir().join("plastiline_boot.log"))
                .and_then(|mut f| std::io::Write::write_all(&mut f, b"PlastiLineApp::new()\n"));
            Ok(Box::new(PlastiLineApp::new(cc)))
        }),
    );
    if let Err(e) = res {
        let _ = std::fs::OpenOptions::new()
            .append(true)
            .open(&log_path)
            .and_then(|mut f| std::io::Write::write_all(&mut f, format!("eframe error: {:?}\n", e).as_bytes()));
    }
}
