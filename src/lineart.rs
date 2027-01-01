use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;

pub type Pt2 = [f64; 2];
pub type Seg2 = [f64; 4];

pub fn parse_hex_rgb(s: &str) -> Option<[u8; 3]> {
    let h = s.trim().strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&h[0..2], 16).ok()?;
    let g = u8::from_str_radix(&h[2..4], 16).ok()?;
    let b = u8::from_str_radix(&h[4..6], 16).ok()?;
    Some([r, g, b])
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HiddenLineOptions {
    pub view_mode: String, // "current" when selected_views is empty, else "multi"
    #[serde(default)]
    pub selected_views: Vec<String>, // Multi-select subset of 9 standard views: top_left, top, top_right, left, front, right, bottom_left, bottom, bottom_right
    // STYLE
    pub visible_stroke: f32,
    pub silhouette_stroke: f32,
    pub smooth_stroke: f32,
    pub use_colors: bool,
    #[serde(default = "default_visible_color")]
    pub visible_color: [u8; 3],
    #[serde(default = "default_silhouette_color")]
    pub silhouette_color: [u8; 3],
    #[serde(default = "default_smooth_color")]
    pub smooth_color: [u8; 3],
    #[serde(default = "default_dark_visible_color")]
    pub dark_visible_color: [u8; 3],
    #[serde(default = "default_dark_silhouette_color")]
    pub dark_silhouette_color: [u8; 3],
    #[serde(default = "default_dark_smooth_color")]
    pub dark_smooth_color: [u8; 3],
    #[serde(default)]
    pub silhouette_fill_enabled: bool,
    #[serde(default = "default_silhouette_fill_color")]
    pub silhouette_fill_color: [u8; 3],
    #[serde(default = "default_recent_fill_colors")]
    pub recent_fill_colors: Vec<[u8; 3]>,
    #[serde(default = "default_favorite_fill_colors")]
    pub favorite_fill_colors: Vec<[u8; 3]>,
    #[serde(default)]
    pub custom_presets: Vec<CustomColorPreset>,
    // SHADED BACKGROUND
    pub shaded_enabled: bool,
    pub pixel_scale: f32,
    // HIDDEN LINES
    pub hidden_enabled: bool,
    pub hidden_stroke: f32,
    pub dash_length: f32,
    pub dash_gap: f32,
    // PLANAR HATCHING
    pub planar_enabled: bool,
    pub planar_spacing: f32,
    pub planar_axis: [f32; 3],
    // RADIAL HATCHING
    pub radial_enabled: bool,
    pub radial_around_on: bool,
    pub radial_around: f32,
    pub radial_along_on: bool,
    pub radial_along: f32,
    pub radial_about_on: bool,
    pub radial_about: f32,
    // PARAMETRIC HATCHING
    pub param_enabled: bool,
    pub param_u_on: bool,
    pub param_u: f32,
    pub param_v_on: bool,
    pub param_v: f32,
    // TOLERANCE
    pub curve_chord_tolerance: f32,
    pub curve_chord_angle: f32,
}

pub fn default_visible_color() -> [u8; 3] {
    [24, 24, 27] // #18181B
}

pub fn default_silhouette_color() -> [u8; 3] {
    [9, 9, 11] // #09090B
}

pub fn default_smooth_color() -> [u8; 3] {
    [24, 24, 27] // #18181B
}

pub fn default_dark_visible_color() -> [u8; 3] {
    [212, 218, 228] // #D4DAE4
}

pub fn default_dark_silhouette_color() -> [u8; 3] {
    [245, 247, 252] // #F5F7FC
}

pub fn default_dark_smooth_color() -> [u8; 3] {
    [212, 218, 228] // #D4DAE4
}

fn default_silhouette_fill_color() -> [u8; 3] {
    [147, 197, 253] // Soft sky blue #93C5FD
}

fn default_recent_fill_colors() -> Vec<[u8; 3]> {
    vec![
        [147, 197, 253], // Sky blue
        [242, 184, 216], // Soft pink
        [166, 227, 197], // Mint green
        [247, 176, 158], // Warm coral
        [253, 224, 71],  // Soft yellow
        [226, 232, 240], // Soft gray
    ]
}

fn default_favorite_fill_colors() -> Vec<[u8; 3]> {
    vec![
        [147, 197, 253], // Sky blue
        [242, 184, 216], // Soft pink
        [166, 227, 197], // Mint green
        [247, 176, 158], // Warm coral
        [196, 181, 253], // Soft lavender
        [226, 232, 240], // Soft gray
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CustomColorPreset {
    pub name: String,
    pub light_bg: bool,
    #[serde(default)]
    pub canvas_bg_mode: Option<u8>,
    pub visible_color: [u8; 3],
    pub silhouette_color: [u8; 3],
    pub smooth_color: [u8; 3],
    pub silhouette_fill_enabled: bool,
    pub silhouette_fill_color: [u8; 3],
}

impl CustomColorPreset {
    pub fn bg_mode(&self) -> u8 {
        self.canvas_bg_mode.unwrap_or(if self.light_bg { 1 } else { 0 })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StyleColorPrefs {
    #[serde(default = "default_visible_color")]
    pub visible_color: [u8; 3],
    #[serde(default = "default_silhouette_color")]
    pub silhouette_color: [u8; 3],
    #[serde(default = "default_smooth_color")]
    pub smooth_color: [u8; 3],
    #[serde(default = "default_dark_visible_color")]
    pub dark_visible_color: [u8; 3],
    #[serde(default = "default_dark_silhouette_color")]
    pub dark_silhouette_color: [u8; 3],
    #[serde(default = "default_dark_smooth_color")]
    pub dark_smooth_color: [u8; 3],
    #[serde(default)]
    pub silhouette_fill_enabled: bool,
    #[serde(default = "default_silhouette_fill_color")]
    pub silhouette_fill_color: [u8; 3],
    #[serde(default = "default_recent_fill_colors")]
    pub recent_fill_colors: Vec<[u8; 3]>,
    #[serde(default = "default_favorite_fill_colors")]
    pub favorite_fill_colors: Vec<[u8; 3]>,
    #[serde(default)]
    pub custom_presets: Vec<CustomColorPreset>,
}

impl Default for StyleColorPrefs {
    fn default() -> Self {
        Self {
            visible_color: default_visible_color(),
            silhouette_color: default_silhouette_color(),
            smooth_color: default_smooth_color(),
            dark_visible_color: default_dark_visible_color(),
            dark_silhouette_color: default_dark_silhouette_color(),
            dark_smooth_color: default_dark_smooth_color(),
            silhouette_fill_enabled: false,
            silhouette_fill_color: default_silhouette_fill_color(),
            recent_fill_colors: default_recent_fill_colors(),
            favorite_fill_colors: default_favorite_fill_colors(),
            custom_presets: Vec::new(),
        }
    }
}

impl HiddenLineOptions {
    pub fn apply_style_prefs(&mut self, p: &StyleColorPrefs) {
        self.visible_color = p.visible_color;
        self.silhouette_color = p.silhouette_color;
        self.smooth_color = p.smooth_color;
        self.dark_visible_color = p.dark_visible_color;
        self.dark_silhouette_color = p.dark_silhouette_color;
        self.dark_smooth_color = p.dark_smooth_color;
        self.silhouette_fill_enabled = p.silhouette_fill_enabled;
        self.silhouette_fill_color = p.silhouette_fill_color;
        if !p.recent_fill_colors.is_empty() {
            self.recent_fill_colors = p.recent_fill_colors.iter().copied().take(6).collect();
        }
        self.favorite_fill_colors = p.favorite_fill_colors.iter().copied().take(6).collect();
        self.custom_presets = p.custom_presets.iter().cloned().take(12).collect();
    }

    pub fn to_style_prefs(&self) -> StyleColorPrefs {
        StyleColorPrefs {
            visible_color: self.visible_color,
            silhouette_color: self.silhouette_color,
            smooth_color: self.smooth_color,
            dark_visible_color: self.dark_visible_color,
            dark_silhouette_color: self.dark_silhouette_color,
            dark_smooth_color: self.dark_smooth_color,
            silhouette_fill_enabled: self.silhouette_fill_enabled,
            silhouette_fill_color: self.silhouette_fill_color,
            recent_fill_colors: self.recent_fill_colors.iter().copied().take(6).collect(),
            favorite_fill_colors: self.favorite_fill_colors.iter().copied().take(6).collect(),
            custom_presets: self.custom_presets.iter().cloned().take(12).collect(),
        }
    }

    pub fn push_recent_fill_color(&mut self, col: [u8; 3]) {
        self.recent_fill_colors.retain(|&c| c != col);
        self.recent_fill_colors.insert(0, col);
        self.recent_fill_colors.truncate(6);
    }

    pub fn toggle_favorite_fill_color(&mut self, col: [u8; 3]) -> bool {
        if let Some(pos) = self.favorite_fill_colors.iter().position(|&c| c == col) {
            self.favorite_fill_colors.remove(pos);
            false
        } else {
            self.favorite_fill_colors.insert(0, col);
            self.favorite_fill_colors.truncate(6);
            true
        }
    }

    pub fn save_custom_preset(&mut self, name: String, bg_mode: u8) {
        let light_bg = bg_mode != 0;
        let (vis_c, sil_c, sm_c) = if light_bg {
            (self.visible_color, self.silhouette_color, self.smooth_color)
        } else {
            (self.dark_visible_color, self.dark_silhouette_color, self.dark_smooth_color)
        };
        let preset = CustomColorPreset {
            name: name.clone(),
            light_bg,
            canvas_bg_mode: Some(bg_mode),
            visible_color: vis_c,
            silhouette_color: sil_c,
            smooth_color: sm_c,
            silhouette_fill_enabled: self.silhouette_fill_enabled,
            silhouette_fill_color: self.silhouette_fill_color,
        };
        if let Some(existing) = self.custom_presets.iter_mut().find(|p| p.name == name) {
            *existing = preset;
        } else {
            self.custom_presets.push(preset);
            if self.custom_presets.len() > 12 {
                self.custom_presets.remove(0);
            }
        }
    }

    pub fn apply_custom_preset(&mut self, idx: usize) -> Option<u8> {
        let p = self.custom_presets.get(idx)?.clone();
        let mode = p.bg_mode();
        if mode != 0 {
            self.visible_color = p.visible_color;
            self.silhouette_color = p.silhouette_color;
            self.smooth_color = p.smooth_color;
        } else {
            self.dark_visible_color = p.visible_color;
            self.dark_silhouette_color = p.silhouette_color;
            self.dark_smooth_color = p.smooth_color;
        }
        self.silhouette_fill_enabled = p.silhouette_fill_enabled;
        self.silhouette_fill_color = p.silhouette_fill_color;
        Some(mode)
    }
}

impl Default for HiddenLineOptions {
    fn default() -> Self {
        Self {
            view_mode: "current".to_string(),
            selected_views: Vec::new(),
            visible_stroke: 0.5,
            silhouette_stroke: 0.5,
            smooth_stroke: 0.25,
            use_colors: true,
            visible_color: default_visible_color(),
            silhouette_color: default_silhouette_color(),
            smooth_color: default_smooth_color(),
            dark_visible_color: default_dark_visible_color(),
            dark_silhouette_color: default_dark_silhouette_color(),
            dark_smooth_color: default_dark_smooth_color(),
            silhouette_fill_enabled: false,
            silhouette_fill_color: default_silhouette_fill_color(),
            recent_fill_colors: default_recent_fill_colors(),
            favorite_fill_colors: default_favorite_fill_colors(),
            custom_presets: Vec::new(),
            shaded_enabled: false,
            pixel_scale: 2.0,
            hidden_enabled: false,
            hidden_stroke: 0.25,
            dash_length: 3.0,
            dash_gap: 1.5,
            planar_enabled: false,
            planar_spacing: 0.10,
            planar_axis: [0.0, 0.0, 1.0],
            radial_enabled: false,
            radial_around_on: false,
            radial_around: 0.0,
            radial_along_on: false,
            radial_along: 0.0,
            radial_about_on: false,
            radial_about: 0.0,
            param_enabled: false,
            param_u_on: false,
            param_u: 0.0,
            param_v_on: false,
            param_v: 0.0,
            curve_chord_tolerance: 0.00020,
            curve_chord_angle: 5.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CameraState {
    pub direction: [f64; 3],
    pub up: [f64; 3],
    pub target: [f64; 3],
    pub height: f64,
    #[serde(default = "default_proj")]
    pub projection: String,
}

fn default_proj() -> String {
    "orthographic".to_string()
}

impl Default for CameraState {
    fn default() -> Self {
        Self {
            direction: [0.57735027, -0.57735027, 0.57735027],
            up: [-0.40824829, 0.40824829, 0.81649658],
            target: [0.0, 0.0, 0.0],
            height: 0.25,
            projection: "orthographic".to_string(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LineLayers {
    pub silhouette: Vec<Vec<Pt2>>,
    pub sharp: Vec<Vec<Pt2>>,
    pub smooth: Vec<Vec<Pt2>>,
    pub hidden: Vec<Vec<Pt2>>,
    #[serde(default)]
    pub silhouette_colors: Vec<Option<[u8; 3]>>,
    #[serde(default)]
    pub sharp_colors: Vec<Option<[u8; 3]>>,
    #[serde(default)]
    pub smooth_colors: Vec<Option<[u8; 3]>>,
    #[serde(default)]
    pub hidden_colors: Vec<Option<[u8; 3]>>,
}

impl LineLayers {
    pub fn total_polylines(&self) -> usize {
        self.silhouette.len() + self.sharp.len() + self.smooth.len() + self.hidden.len()
    }

    pub fn bounds(&self) -> Option<(f64, f64, f64, f64)> {
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        let mut any = false;
        for group in [&self.silhouette, &self.sharp, &self.smooth, &self.hidden] {
            for pl in group {
                for p in pl {
                    any = true;
                    min_x = min_x.min(p[0]);
                    max_x = max_x.max(p[0]);
                    min_y = min_y.min(p[1]);
                    max_y = max_y.max(p[1]);
                }
            }
        }
        if any {
            Some((min_x, max_x, min_y, max_y))
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShadedOverlay {
    pub png_b64: String,
    /// Bounding box in the same Y-up preview coordinate space as `layers`: [min_x, max_x, min_y, max_y]
    pub bounds: [f64; 4],
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SubViewLayers {
    pub name: String,
    pub layers: LineLayers,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SnapshotColorStyle {
    pub light_bg: bool,
    #[serde(default)]
    pub canvas_bg_mode: Option<u8>,
    pub use_colors: bool,
    pub visible_color: [u8; 3],
    pub silhouette_color: [u8; 3],
    pub smooth_color: [u8; 3],
    #[serde(default = "default_dark_visible_color")]
    pub dark_visible_color: [u8; 3],
    #[serde(default = "default_dark_silhouette_color")]
    pub dark_silhouette_color: [u8; 3],
    #[serde(default = "default_dark_smooth_color")]
    pub dark_smooth_color: [u8; 3],
    pub silhouette_fill_enabled: bool,
    pub silhouette_fill_color: [u8; 3],
}

impl SnapshotColorStyle {
    pub fn bg_mode(&self) -> u8 {
        self.canvas_bg_mode.unwrap_or(if self.light_bg { 1 } else { 0 })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LineArtSnapshot {
    pub id: String,
    pub name: String,
    pub view_mode: String,
    pub created_at: String,
    pub camera: CameraState,
    pub bbox_mm: [f64; 3],
    pub body_count: usize,
    pub edge_count: usize,
    #[serde(default)]
    pub selection_mode: String,
    #[serde(default)]
    pub raw_native_svg: Option<String>,
    #[serde(default)]
    pub shaded_overlays: Vec<ShadedOverlay>,
    #[serde(default)]
    pub sub_views: Vec<SubViewLayers>,
    #[serde(default)]
    pub color_style: Option<SnapshotColorStyle>,
    #[serde(default)]
    pub px_per_mm: Option<f64>,
    pub layers: LineLayers,
}

impl LineArtSnapshot {
    /// Exact preview-coordinate pixels per physical millimeter (mm), so batch exports
    /// can normalize Current View (live viewport zoom) and Standard Views to a true 1:1 3D mm scale.
    pub fn effective_px_per_mm(&self) -> Option<f64> {
        if let Some(ppm) = self.px_per_mm {
            if ppm.is_finite() && ppm > 1e-9 {
                return Some(ppm);
            }
        }
        let diag_mm = (self.bbox_mm[0].powi(2) + self.bbox_mm[1].powi(2) + self.bbox_mm[2].powi(2)).sqrt();
        if !diag_mm.is_finite() || diag_mm <= 1e-3 {
            return None;
        }
        let is_current = self.name.contains("当前视角") || self.name.contains("Current");
        if is_current {
            let h_mm = self.camera.height * 1000.0;
            if h_mm.is_finite() && h_mm > 1e-3 {
                return Some(1080.0 / h_mm);
            }
        } else if self.sub_views.is_empty() && !self.id.starts_with("sheet_") {
            // Standard single-view capture in NATIVE_HLR_SCRIPT_BODY:
            // cellH = 1080 - 2*64 = 952, pxScale = 952 * 0.42, S = (diag_mm / 1000) * 0.65
            return Some((952.0 * 0.42) / (diag_mm * 0.65));
        }
        None
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct RawViewExtraction {
    #[allow(dead_code)]
    pub view: String,
    #[serde(default)]
    pub silhouette: Vec<Seg2>,
    #[serde(default)]
    pub sharp: Vec<Seg2>,
    #[serde(default)]
    pub smooth: Vec<Seg2>,
    #[serde(default)]
    pub hidden: Vec<Seg2>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RawExtractionMeta {
    #[serde(rename = "bodyCount")]
    pub body_count: usize,
    #[serde(rename = "edgeCount")]
    pub edge_count: usize,
    #[serde(rename = "selectionMode", default)]
    pub selection_mode: String,
    #[serde(rename = "bboxMm")]
    pub bbox_mm: [f64; 3],
}

#[derive(Debug, Clone, Deserialize)]
pub struct RawExtractionResult {
    pub meta: RawExtractionMeta,
    pub views: Vec<RawViewExtraction>,
}

fn qkey(x: f64, y: f64, eps: f64) -> (i64, i64) {
    ((x / eps).round() as i64, (y / eps).round() as i64)
}

fn seg_key(s: &Seg2, eps: f64) -> ((i64, i64), (i64, i64)) {
    let a = qkey(s[0], s[1], eps);
    let b = qkey(s[2], s[3], eps);
    if a <= b { (a, b) } else { (b, a) }
}

fn stitch_segments(segs: &[Seg2], eps: f64) -> Vec<Vec<Pt2>> {
    if segs.is_empty() {
        return Vec::new();
    }
    let mut adj: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    let mut used = vec![false; segs.len()];

    for (idx, s) in segs.iter().enumerate() {
        if (s[2] - s[0]).hypot(s[3] - s[1]) < eps * 0.25 {
            used[idx] = true;
            continue;
        }
        let k0 = qkey(s[0], s[1], eps);
        let k1 = qkey(s[2], s[3], eps);
        adj.entry(k0).or_default().push(idx);
        adj.entry(k1).or_default().push(idx);
    }

    let mut out = Vec::new();
    for i in 0..segs.len() {
        if used[i] {
            continue;
        }
        used[i] = true;
        let s = segs[i];
        let mut chain = vec![[s[0], s[1]], [s[2], s[3]]];

        // Extend forward with tangent-aligned continuation at junctions so curves stay unbroken
        loop {
            let last = *chain.last().unwrap();
            let prev = chain[chain.len() - 2];
            let dir_x = last[0] - prev[0];
            let dir_y = last[1] - prev[1];
            let dl = dir_x.hypot(dir_y).max(1e-12);
            let ux = dir_x / dl;
            let uy = dir_y / dl;
            let cur_k = qkey(last[0], last[1], eps);
            let next_idx = adj.get(&cur_k).and_then(|list| {
                let mut best: Option<(usize, f64)> = None;
                for &c in list {
                    if used[c] {
                        continue;
                    }
                    let ns = segs[c];
                    let (nx, ny) = if qkey(ns[0], ns[1], eps) == cur_k {
                        (ns[2] - ns[0], ns[3] - ns[1])
                    } else {
                        (ns[0] - ns[2], ns[1] - ns[3])
                    };
                    let nl = nx.hypot(ny).max(1e-12);
                    let dot = (ux * nx + uy * ny) / nl;
                    if best.map_or(true, |(_, bd)| dot > bd) {
                        best = Some((c, dot));
                    }
                }
                best.map(|(c, _)| c)
            });
            let Some(ni) = next_idx else { break };
            used[ni] = true;
            let ns = segs[ni];
            if qkey(ns[0], ns[1], eps) == cur_k {
                chain.push([ns[2], ns[3]]);
            } else {
                chain.push([ns[0], ns[1]]);
            }
        }

        // Extend backward with tangent-aligned continuation
        loop {
            let first = chain[0];
            let next_pt = chain[1];
            let dir_x = first[0] - next_pt[0];
            let dir_y = first[1] - next_pt[1];
            let dl = dir_x.hypot(dir_y).max(1e-12);
            let ux = dir_x / dl;
            let uy = dir_y / dl;
            let cur_k = qkey(first[0], first[1], eps);
            let next_idx = adj.get(&cur_k).and_then(|list| {
                let mut best: Option<(usize, f64)> = None;
                for &c in list {
                    if used[c] {
                        continue;
                    }
                    let ns = segs[c];
                    let (nx, ny) = if qkey(ns[2], ns[3], eps) == cur_k {
                        (ns[0] - ns[2], ns[1] - ns[3])
                    } else {
                        (ns[2] - ns[0], ns[3] - ns[1])
                    };
                    let nl = nx.hypot(ny).max(1e-12);
                    let dot = (ux * nx + uy * ny) / nl;
                    if best.map_or(true, |(_, bd)| dot > bd) {
                        best = Some((c, dot));
                    }
                }
                best.map(|(c, _)| c)
            });
            let Some(ni) = next_idx else { break };
            used[ni] = true;
            let ns = segs[ni];
            if qkey(ns[2], ns[3], eps) == cur_k {
                chain.insert(0, [ns[0], ns[1]]);
            } else {
                chain.insert(0, [ns[2], ns[3]]);
            }
        }

        out.push(chain);
    }
    out
}

fn rdp_simplify(pts: &[Pt2], tol: f64) -> Vec<Pt2> {
    if pts.len() <= 2 || tol <= 0.0 {
        return pts.to_vec();
    }
    let a = pts[0];
    let b = *pts.last().unwrap();
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let denom = dx.hypot(dy);
    let mut max_d = -1.0_f64;
    let mut max_i = 0usize;
    for (i, p) in pts.iter().enumerate().skip(1).take(pts.len() - 2) {
        let d = if denom < 1e-12 {
            (p[0] - a[0]).hypot(p[1] - a[1])
        } else {
            (dy * p[0] - dx * p[1] + b[0] * a[1] - b[1] * a[0]).abs() / denom
        };
        if d > max_d {
            max_d = d;
            max_i = i;
        }
    }
    if max_d > tol {
        let mut left = rdp_simplify(&pts[..=max_i], tol);
        let right = rdp_simplify(&pts[max_i..], tol);
        left.pop();
        left.extend(right);
        left
    } else {
        vec![a, b]
    }
}

pub fn process_raw_view(v: &RawViewExtraction) -> LineLayers {
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for list in [&v.silhouette, &v.sharp, &v.smooth, &v.hidden] {
        for s in list {
            min_x = min_x.min(s[0]).min(s[2]);
            max_x = max_x.max(s[0]).max(s[2]);
            min_y = min_y.min(s[1]).min(s[3]);
            max_y = max_y.max(s[1]).max(s[3]);
        }
    }
    let span = (max_x - min_x).max(max_y - min_y).max(1e-4);
    // Ultra-fine tolerance: 15x tighter than before so small holes & fillets keep full smooth curvature
    let eps = span * 8.0e-5;
    let collinear_tol = span * 1.5e-5;

    let mut seen: HashSet<((i64, i64), (i64, i64))> = HashSet::new();
    let mut dedup = |segs: &[Seg2]| -> Vec<Seg2> {
        let mut out = Vec::new();
        for s in segs {
            let k = seg_key(s, eps);
            if seen.insert(k) {
                out.push(*s);
            }
        }
        out
    };

    let sil_clean = dedup(&v.silhouette);
    let sharp_clean = dedup(&v.sharp);
    let smooth_clean = dedup(&v.smooth);
    let hidden_clean = dedup(&v.hidden);

    let finish = |segs: &[Seg2]| -> Vec<Vec<Pt2>> {
        stitch_segments(segs, eps)
            .into_iter()
            .map(|pl| rdp_simplify(&pl, collinear_tol))
            .filter(|pl| pl.len() >= 2)
            .collect()
    };

    LineLayers {
        silhouette: finish(&sil_clean),
        sharp: finish(&sharp_clean),
        smooth: finish(&smooth_clean),
        hidden: finish(&hidden_clean),
        ..Default::default()
    }
}

/// 2-pass integer Chamfer (3, 4) distance transform (`3 == 1.0` grid cell, `4 == sqrt(2)` diagonal).
/// Strictly bounded O(W*H) integer loops with zero floats and zero risk of non-termination.
fn chamfer_dist_34(mask: &[u8], gw: usize, gh: usize) -> Vec<i32> {
    const INF: i32 = 1_000_000;
    let mut dist = vec![INF; gw * gh];
    for y in 0..gh {
        let row = y * gw;
        for x in 0..gw {
            let idx = row + x;
            if mask[idx] != 0 {
                dist[idx] = 0;
                continue;
            }
            let mut d = INF;
            if y > 0 {
                let prow = idx - gw;
                d = d.min(dist[prow] + 3);
                if x > 0 {
                    d = d.min(dist[prow - 1] + 4);
                }
                if x + 1 < gw {
                    d = d.min(dist[prow + 1] + 4);
                }
            }
            if x > 0 {
                d = d.min(dist[idx - 1] + 3);
            }
            dist[idx] = d;
        }
    }
    for y in (0..gh).rev() {
        let row = y * gw;
        for x in (0..gw).rev() {
            let idx = row + x;
            let mut d = dist[idx];
            if d == 0 {
                continue;
            }
            if y + 1 < gh {
                let nrow = idx + gw;
                d = d.min(dist[nrow] + 3);
                if x + 1 < gw {
                    d = d.min(dist[nrow + 1] + 4);
                }
                if x > 0 {
                    d = d.min(dist[nrow - 1] + 4);
                }
            }
            if x + 1 < gw {
                d = d.min(dist[idx + 1] + 3);
            }
            dist[idx] = d;
        }
    }
    dist
}

/// Collapse intermediate collinear subdivision points on a straight run while keeping curve vertices intact.
fn collapse_collinear_run(pts: &[Pt2]) -> Vec<Pt2> {
    if pts.len() <= 2 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(pts.len());
    out.push(pts[0]);
    for i in 1..(pts.len() - 1) {
        let a = *out.last().unwrap();
        let b = pts[i];
        let c = pts[i + 1];
        let dx = c[0] - a[0];
        let dy = c[1] - a[1];
        let len = dx.hypot(dy);
        if len > 1e-6 {
            let cross = ((b[0] - a[0]) * dy - (b[1] - a[1]) * dx).abs() / len;
            let dot = (b[0] - a[0]) * dx + (b[1] - a[1]) * dy;
            if cross < 1e-3 && dot >= 0.0 && dot <= len * len {
                continue;
            }
        }
        out.push(b);
    }
    out.push(*pts.last().unwrap());
    out
}

/// Continuity verification report for the `01_Silhouette` outer contour layer alone.
#[derive(Debug, Clone)]
pub struct SilhouetteContinuityReport {
    pub sil_polylines: usize,
    pub open_breaks: usize,
    pub break_points: Vec<Pt2>,
    pub tol_world: f64,
}

fn pt_to_seg_dist_sq(p: Pt2, a: Pt2, b: Pt2) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let l2 = dx * dx + dy * dy;
    if l2 < 1e-12 {
        let ex = p[0] - a[0];
        let ey = p[1] - a[1];
        return ex * ex + ey * ey;
    }
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0);
    let ex = p[0] - (a[0] + dx * t);
    let ey = p[1] - (a[1] + dy * t);
    ex * ex + ey * ey
}

/// Measure whether `layers.silhouette` forms a continuous unbroken outer contour loop when rendered alone.
/// An endpoint is counted as an open break iff no other silhouette segment passes within `~0.18%` of model span.
pub fn measure_silhouette_continuity(layers: &LineLayers) -> SilhouetteContinuityReport {
    let Some((bx0, bx1, by0, by1)) = layers.bounds() else {
        return SilhouetteContinuityReport {
            sil_polylines: 0,
            open_breaks: 0,
            break_points: Vec::new(),
            tol_world: 0.0,
        };
    };
    let span = (bx1 - bx0).max(by1 - by0).max(1e-6);
    let tol = span * 0.0022;
    let tol_sq = tol * tol;

    // Flatten into individual segments with owning polyline index & segment index
    let mut segs: Vec<(usize, usize, Pt2, Pt2)> = Vec::new();
    for (pi, pl) in layers.silhouette.iter().enumerate() {
        for (si, w) in pl.windows(2).enumerate() {
            if (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]) > 1e-7 {
                segs.push((pi, si, w[0], w[1]));
            }
        }
    }

    let mut break_points: Vec<Pt2> = Vec::new();
    for (pi, pl) in layers.silhouette.iter().enumerate() {
        if pl.len() < 2 {
            continue;
        }
        let first = pl[0];
        let last = *pl.last().unwrap();
        if (first[0] - last[0]).hypot(first[1] - last[1]) <= tol {
            continue; // Closed polyline loop
        }
        let last_seg_idx = pl.len() - 2;
        for &(ep, skip_si) in &[(first, 0usize), (last, last_seg_idx)] {
            let mut connected = false;
            for &(opi, osi, a, b) in &segs {
                if opi == pi && osi == skip_si {
                    continue;
                }
                // Skip immediately adjacent segment on the same polyline only if it shares this endpoint
                if opi == pi && (osi + 1 == skip_si || skip_si + 1 == osi) {
                    continue;
                }
                if pt_to_seg_dist_sq(ep, a, b) <= tol_sq {
                    connected = true;
                    break;
                }
            }
            if !connected {
                break_points.push(ep);
            }
        }
    }

    SilhouetteContinuityReport {
        sil_polylines: layers.silhouette.len(),
        open_breaks: break_points.len(),
        break_points,
        tol_world: tol,
    }
}

/// Reclassify visible curves so STRICTLY ONLY the outermost contour wrapping the entire model
/// remains in `layers.silhouette`, AND heal any small boundary gaps (fine serrated edges, concave
/// corners, transition chamfers) using outermost boundary-hugging graph paths so the outer loop
/// stays continuous with zero breaks when displayed alone.
pub fn reclassify_whole_model_outer_silhouette(layers: &mut LineLayers) {
    use std::cmp::Ordering;
    use std::collections::{BinaryHeap, HashMap};

    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut vis_count = 0usize;

    for group in [&layers.silhouette, &layers.sharp, &layers.smooth] {
        for pl in group {
            if pl.len() >= 2 {
                vis_count += 1;
            }
            for p in pl {
                min_x = min_x.min(p[0]);
                max_x = max_x.max(p[0]);
                min_y = min_y.min(p[1]);
                max_y = max_y.max(p[1]);
            }
        }
    }
    let span_x = max_x - min_x;
    let span_y = max_y - min_y;
    if vis_count == 0 || !span_x.is_finite() || !span_y.is_finite() || span_x < 1e-6 || span_y < 1e-6 {
        return;
    }

    const MAX_G: usize = 2000;
    const PAD: f64 = 48.0;
    let scale = ((MAX_G as f64) - PAD * 2.0) / span_x.max(span_y);
    let gw = (((span_x * scale).ceil() as usize) + (PAD as usize) * 2 + 1).clamp(80, MAX_G);
    let gh = (((span_y * scale).ceil() as usize) + (PAD as usize) * 2 + 1).clamp(80, MAX_G);
    let total_cells = gw * gh;

    // 1. Paint all visible curves onto a tight watertight 2x2-thick wall grid (preserves fine serrated teeth & concave corners)
    let mut wall = vec![0u8; total_cells];
    for group in [&layers.silhouette, &layers.sharp, &layers.smooth] {
        for pl in group {
            for w in pl.windows(2) {
                let x0 = (w[0][0] - min_x) * scale + PAD;
                let y0 = (w[0][1] - min_y) * scale + PAD;
                let x1 = (w[1][0] - min_x) * scale + PAD;
                let y1 = (w[1][1] - min_y) * scale + PAD;
                let dx = x1 - x0;
                let dy = y1 - y0;
                let steps = ((dx.hypot(dy) * 2.4).ceil() as usize).max(1);
                for s in 0..=steps {
                    let t = (s as f64) / (steps as f64);
                    let fx = (x0 + dx * t).floor() as isize;
                    let fy = (y0 + dy * t).floor() as isize;
                    for oy in 0..=1 {
                        let yy = fy + oy;
                        if yy < 0 || yy >= gh as isize {
                            continue;
                        }
                        let row = (yy as usize) * gw;
                        for ox in 0..=1 {
                            let xx = fx + ox;
                            if xx >= 0 && xx < gw as isize {
                                wall[row + (xx as usize)] = 1;
                            }
                        }
                    }
                }
            }
        }
    }

    // 2. Seal narrow open inter-part slits (< ~0.8% of whole model span) via Chamfer (3,4) dilation
    let model_span_cells = span_x.max(span_y) * scale;
    let r_close = ((model_span_cells * 0.004).round() as i32).max(5);
    let dist_wall = chamfer_dist_34(&wall, gw, gh);
    let r_close_c34 = r_close * 3;
    let mut wall_dil = vec![0u8; total_cells];
    for i in 0..total_cells {
        if dist_wall[i] <= r_close_c34 {
            wall_dil[i] = 1;
        }
    }

    // 3. Multi-border 4-connected BFS flood-fill of true global exterior sky (`ext_dil`)
    let mut ext_dil = vec![0u8; total_cells];
    let mut queue = vec![0usize; total_cells];
    let mut qh = 0usize;
    let mut qt = 0usize;
    for x in 0..gw {
        let top = x;
        let bot = (gh - 1) * gw + x;
        if wall_dil[top] == 0 && ext_dil[top] == 0 {
            ext_dil[top] = 1;
            queue[qt] = top;
            qt += 1;
        }
        if wall_dil[bot] == 0 && ext_dil[bot] == 0 {
            ext_dil[bot] = 1;
            queue[qt] = bot;
            qt += 1;
        }
    }
    for y in 1..(gh - 1) {
        let left = y * gw;
        let right = y * gw + (gw - 1);
        if wall_dil[left] == 0 && ext_dil[left] == 0 {
            ext_dil[left] = 1;
            queue[qt] = left;
            qt += 1;
        }
        if wall_dil[right] == 0 && ext_dil[right] == 0 {
            ext_dil[right] = 1;
            queue[qt] = right;
            qt += 1;
        }
    }
    while qh < qt {
        let idx = queue[qh];
        qh += 1;
        let gx = idx % gw;
        let gy = idx / gw;
        if gx > 0 && wall_dil[idx - 1] == 0 && ext_dil[idx - 1] == 0 {
            ext_dil[idx - 1] = 1;
            queue[qt] = idx - 1;
            qt += 1;
        }
        if gx + 1 < gw && wall_dil[idx + 1] == 0 && ext_dil[idx + 1] == 0 {
            ext_dil[idx + 1] = 1;
            queue[qt] = idx + 1;
            qt += 1;
        }
        if gy > 0 && wall_dil[idx - gw] == 0 && ext_dil[idx - gw] == 0 {
            ext_dil[idx - gw] = 1;
            queue[qt] = idx - gw;
            qt += 1;
        }
        if gy + 1 < gh && wall_dil[idx + gw] == 0 && ext_dil[idx + gw] == 0 {
            ext_dil[idx + gw] = 1;
            queue[qt] = idx + gw;
            qt += 1;
        }
    }

    // 4. Geodesic 4-connected BFS recovery from `ext_dil` right up to `wall`
    let max_steps = ((r_close as f64) * 3.0).ceil() as u16;
    let mut ext = ext_dil;
    let mut step_buf = vec![0u16; total_cells];
    qh = 0;
    qt = 0;
    for i in 0..total_cells {
        if ext[i] != 0 {
            queue[qt] = i;
            qt += 1;
        }
    }
    while qh < qt {
        let idx = queue[qh];
        qh += 1;
        let ns = step_buf[idx] + 1;
        if ns > max_steps {
            continue;
        }
        let gx = idx % gw;
        let gy = idx / gw;
        if gx > 0 && wall[idx - 1] == 0 && ext[idx - 1] == 0 {
            ext[idx - 1] = 1;
            step_buf[idx - 1] = ns;
            queue[qt] = idx - 1;
            qt += 1;
        }
        if gx + 1 < gw && wall[idx + 1] == 0 && ext[idx + 1] == 0 {
            ext[idx + 1] = 1;
            step_buf[idx + 1] = ns;
            queue[qt] = idx + 1;
            qt += 1;
        }
        if gy > 0 && wall[idx - gw] == 0 && ext[idx - gw] == 0 {
            ext[idx - gw] = 1;
            step_buf[idx - gw] = ns;
            queue[qt] = idx - gw;
            qt += 1;
        }
        if gy + 1 < gh && wall[idx + gw] == 0 && ext[idx + gw] == 0 {
            ext[idx + gw] = 1;
            step_buf[idx + gw] = ns;
            queue[qt] = idx + gw;
            qt += 1;
        }
    }

    let dist_ext = chamfer_dist_34(&ext, gw, gh);
    let is_ext_at = |gx: f64, gy: f64| -> bool {
        let ix = gx.round() as isize;
        let iy = gy.round() as isize;
        if ix < 0 || ix >= gw as isize || iy < 0 || iy >= gh as isize {
            return true;
        }
        ext[(iy as usize) * gw + (ix as usize)] != 0
    };
    let dist_ext_at = |gx: f64, gy: f64| -> i32 {
        let ix = gx.round() as isize;
        let iy = gy.round() as isize;
        if ix < 0 || ix >= gw as isize || iy < 0 || iy >= gh as isize {
            return 0;
        }
        dist_ext[(iy as usize) * gw + (ix as usize)]
    };

    let is_subseg_exterior = |ax: f64, ay: f64, bx: f64, by: f64| -> bool {
        let tx = bx - ax;
        let ty = by - ay;
        let tl = tx.hypot(ty);
        if tl < 1e-7 {
            return false;
        }
        let nx = -ty / tl;
        let ny = tx / tl;
        let ux = tx / tl;
        let uy = ty / tl;
        let d1 = 2.0;
        let d2 = 3.8;
        let seg_cells = tl * scale;
        let fracs: &[f64] = if seg_cells > 4.0 {
            &[0.25, 0.5, 0.75]
        } else {
            &[0.5]
        };
        let mut hits = 0usize;
        for &f in fracs {
            let mx = (ax + tx * f - min_x) * scale + PAD;
            let my = (ay + ty * f - min_y) * scale + PAD;
            let de = dist_ext_at(mx, my);
            if de > 7 {
                continue;
            }
            let p1 = is_ext_at(mx + nx * d1, my + ny * d1);
            let m1 = is_ext_at(mx - nx * d1, my - ny * d1);
            let p_air = p1
                && (is_ext_at(mx + nx * d2, my + ny * d2)
                    || is_ext_at(mx + (nx * 0.866 + ux * 0.5) * d2, my + (ny * 0.866 + uy * 0.5) * d2)
                    || is_ext_at(mx + (nx * 0.866 - ux * 0.5) * d2, my + (ny * 0.866 - uy * 0.5) * d2));
            let m_air = m1
                && (is_ext_at(mx - nx * d2, my - ny * d2)
                    || is_ext_at(mx + (-nx * 0.866 + ux * 0.5) * d2, my + (-ny * 0.866 + uy * 0.5) * d2)
                    || is_ext_at(mx + (-nx * 0.866 - ux * 0.5) * d2, my + (-ny * 0.866 - uy * 0.5) * d2));
            // Also accept short fine-feature segments (e.g. serrated teeth) whose midpoint directly touches `ext`
            let tight_touch = seg_cells <= 8.0 && de <= 4 && (p1 || m1);
            if p_air || m_air || tight_touch {
                hits += 1;
            }
        }
        hits * 2 >= fracs.len()
    };

    let old_sil = std::mem::take(&mut layers.silhouette);
    let old_sharp = std::mem::take(&mut layers.sharp);
    let old_smooth = std::mem::take(&mut layers.smooth);
    let old_sil_cols = std::mem::take(&mut layers.silhouette_colors);
    let old_sharp_cols = std::mem::take(&mut layers.sharp_colors);
    let old_smooth_cols = std::mem::take(&mut layers.smooth_colors);

    // Track every subdivided atomic segment so Stage 3 topological gap-healing can promote exact outer bridge segments
    struct SegItem {
        a: Pt2,
        b: Pt2,
        origin_smooth: bool,
        is_sil: bool,
        len_cells: f64,
        mid_dist_ext: i32,
        color: Option<[u8; 3]>,
    }
    let mut all_segs: Vec<SegItem> = Vec::with_capacity((old_sil.len() + old_sharp.len() + old_smooth.len()) * 3);
    let mut direct_sil: Vec<Vec<Pt2>> = Vec::new();
    let mut direct_sharp: Vec<Vec<Pt2>> = Vec::new();
    let mut direct_smooth: Vec<Vec<Pt2>> = Vec::new();
    let mut direct_sharp_cols: Vec<Option<[u8; 3]>> = Vec::new();
    let mut direct_smooth_cols: Vec<Option<[u8; 3]>> = Vec::new();

    // Pass 1: Classify every polyline; keep pure non-boundary internal polylines intact for speed,
    // and feed all boundary-band polylines (`min_dist_ext <= 36`) into the atomic segment graph!
    let mut ingest_polyline = |pl: Vec<Pt2>, origin_smooth: bool, color: Option<[u8; 3]>| {
        if pl.len() < 2 {
            return;
        }
        let mut near_boundary = false;
        for p in &pl {
            let gx = (p[0] - min_x) * scale + PAD;
            let gy = (p[1] - min_y) * scale + PAD;
            if dist_ext_at(gx, gy) <= 36 {
                near_boundary = true;
                break;
            }
        }
        if !near_boundary {
            // Deep interior polyline: check segment midpoints for very long chords just in case
            for w in pl.windows(2) {
                let mx = ((w[0][0] + w[1][0]) * 0.5 - min_x) * scale + PAD;
                let my = ((w[0][1] + w[1][1]) * 0.5 - min_y) * scale + PAD;
                if dist_ext_at(mx, my) <= 36 {
                    near_boundary = true;
                    break;
                }
            }
        }
        if !near_boundary {
            if origin_smooth {
                direct_smooth.push(pl);
                direct_smooth_cols.push(color);
            } else {
                direct_sharp.push(pl);
                direct_sharp_cols.push(color);
            }
            return;
        }

        // Subdivide long boundary-band segments (> 6.5 cells) into ~4.5-cell atomic segments
        let mut dense: Vec<Pt2> = Vec::with_capacity(pl.len() + 8);
        dense.push(pl[0]);
        for w in pl.windows(2) {
            let dx = w[1][0] - w[0][0];
            let dy = w[1][1] - w[0][1];
            let seg_cells = dx.hypot(dy) * scale;
            let n_sub = if seg_cells > 6.5 {
                ((seg_cells / 4.5).ceil() as usize).min(256)
            } else {
                1
            };
            for s in 1..=n_sub {
                let t = (s as f64) / (n_sub as f64);
                dense.push([w[0][0] + dx * t, w[0][1] + dy * t]);
            }
        }

        let n_seg = dense.len() - 1;
        let mut flags = vec![0u8; n_seg];
        let mut seg_lens = vec![0.0_f64; n_seg];
        let mut seg_dists = vec![0i32; n_seg];
        let mut ext_count = 0usize;
        for k in 0..n_seg {
            let a = dense[k];
            let b = dense[k + 1];
            let lc = (b[0] - a[0]).hypot(b[1] - a[1]) * scale;
            seg_lens[k] = lc;
            let mx = ((a[0] + b[0]) * 0.5 - min_x) * scale + PAD;
            let my = ((a[1] + b[1]) * 0.5 - min_y) * scale + PAD;
            seg_dists[k] = dist_ext_at(mx, my);
            if is_subseg_exterior(a[0], a[1], b[0], b[1]) {
                flags[k] = 1;
                ext_count += 1;
            }
        }

        // Bridge short (< 8.0 cells) interior dips sandwiched between two exterior runs on the same curve
        if ext_count > 0 && ext_count < n_seg {
            let mut i = 0usize;
            while i < n_seg {
                if flags[i] == 0 {
                    let mut j = i + 1;
                    let mut run_cells = seg_lens[i];
                    while j < n_seg && flags[j] == 0 {
                        run_cells += seg_lens[j];
                        j += 1;
                    }
                    if i > 0 && j < n_seg && flags[i - 1] == 1 && flags[j] == 1 && run_cells < 8.0 {
                        for f in &mut flags[i..j] {
                            *f = 1;
                        }
                    }
                    i = j;
                } else {
                    i += 1;
                }
            }
            // Only suppress ultra-tiny (< 2.2 cells) isolated specks on mixed curves
            i = 0;
            while i < n_seg {
                if flags[i] == 1 {
                    let mut j = i + 1;
                    let mut run_cells = seg_lens[i];
                    while j < n_seg && flags[j] == 1 {
                        run_cells += seg_lens[j];
                        j += 1;
                    }
                    if (i > 0 || j < n_seg) && run_cells < 2.2 {
                        for f in &mut flags[i..j] {
                            *f = 0;
                        }
                    }
                    i = j;
                } else {
                    i += 1;
                }
            }
        }

        // Collapse contiguous uniform runs on this curve, keeping atomic segments near boundary for Stage 3 healing
        let mut run_start = 0usize;
        while run_start < n_seg {
            let fv = flags[run_start];
            let mut run_end = run_start + 1;
            while run_end < n_seg && flags[run_end] == fv {
                run_end += 1;
            }
            let sub = collapse_collinear_run(&dense[run_start..=run_end]);
            // If this run is completely inside (`fv == 0`) AND far from boundary (`min dist > 30`), emit directly
            let min_d = seg_dists[run_start..run_end].iter().copied().min().unwrap_or(999);
            if fv == 0 && min_d > 30 {
                if sub.len() >= 2 {
                    if origin_smooth {
                        direct_smooth.push(sub);
                        direct_smooth_cols.push(color);
                    } else {
                        direct_sharp.push(sub);
                        direct_sharp_cols.push(color);
                    }
                }
            } else {
                for k in run_start..run_end {
                    if seg_lens[k] > 1e-5 {
                        all_segs.push(SegItem {
                            a: dense[k],
                            b: dense[k + 1],
                            origin_smooth,
                            is_sil: fv == 1,
                            len_cells: seg_lens[k],
                            mid_dist_ext: seg_dists[k],
                            color,
                        });
                    }
                }
            }
            run_start = run_end;
        }
    };

    for (idx, pl) in old_sil.into_iter().enumerate() {
        let col = old_sil_cols.get(idx).copied().flatten();
        ingest_polyline(pl, false, col);
    }
    for (idx, pl) in old_sharp.into_iter().enumerate() {
        let col = old_sharp_cols.get(idx).copied().flatten();
        ingest_polyline(pl, false, col);
    }
    for (idx, pl) in old_smooth.into_iter().enumerate() {
        let col = old_smooth_cols.get(idx).copied().flatten();
        ingest_polyline(pl, true, col);
    }

    // Pass 2 (Stage 3): Topological Closed-Loop Gap-Healing on boundary-band segment graph!
    // Cluster near-coincident endpoints within `snap_tol = 1.6 / scale` into shared graph vertices.
    let snap_tol = 1.6 / scale;
    let snap_tol_sq = snap_tol * snap_tol;
    let bucket_size = snap_tol.max(1e-6);
    let mut node_pts: Vec<Pt2> = Vec::new();
    let mut buckets: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    let mut get_or_add_node = |p: Pt2| -> usize {
        let bx = (p[0] / bucket_size).floor() as i64;
        let by = (p[1] / bucket_size).floor() as i64;
        let mut best: Option<(usize, f64)> = None;
        for dx in -1..=1 {
            for dy in -1..=1 {
                if let Some(list) = buckets.get(&(bx + dx, by + dy)) {
                    for &nid in list {
                        let q = node_pts[nid];
                        let d2 = (p[0] - q[0]) * (p[0] - q[0]) + (p[1] - q[1]) * (p[1] - q[1]);
                        if d2 <= snap_tol_sq {
                            if best.map_or(true, |(_, bd)| d2 < bd) {
                                best = Some((nid, d2));
                            }
                        }
                    }
                }
            }
        }
        if let Some((nid, _)) = best {
            return nid;
        }
        let nid = node_pts.len();
        node_pts.push(p);
        buckets.entry((bx, by)).or_default().push(nid);
        nid
    };

    let mut seg_nodes: Vec<(usize, usize)> = Vec::with_capacity(all_segs.len());
    let mut adj: Vec<Vec<(usize, usize)>> = Vec::new(); // node -> [(neighbor_node, seg_idx)]
    for (si, seg) in all_segs.iter().enumerate() {
        let u = get_or_add_node(seg.a);
        let v = get_or_add_node(seg.b);
        seg_nodes.push((u, v));
        let needed = u.max(v) + 1;
        if adj.len() < needed {
            adj.resize_with(needed, Vec::new);
        }
        if u != v {
            adj[u].push((v, si));
            adj[v].push((u, si));
        }
    }
    drop(get_or_add_node);
    let n_nodes = node_pts.len();

    // Helper: compute silhouette degree of every node
    let compute_sil_deg = |segs: &[SegItem], sn: &[(usize, usize)]| -> Vec<usize> {
        let mut deg = vec![0usize; n_nodes];
        for (i, s) in segs.iter().enumerate() {
            if s.is_sil {
                let (u, v) = sn[i];
                if u != v {
                    deg[u] += 1;
                    deg[v] += 1;
                }
            }
        }
        deg
    };

    // Iteratively heal open silhouette endpoints (degree == 1) via boundary-hugging Dijkstra over internal edges
    #[derive(Copy, Clone)]
    struct DState {
        cost: f64,
        len_cells: f64,
        node: usize,
    }
    impl PartialEq for DState {
        fn eq(&self, other: &Self) -> bool {
            self.cost.to_bits() == other.cost.to_bits() && self.node == other.node
        }
    }
    impl Eq for DState {}
    impl Ord for DState {
        fn cmp(&self, other: &Self) -> Ordering {
            other
                .cost
                .partial_cmp(&self.cost)
                .unwrap_or(Ordering::Equal)
                .then_with(|| self.node.cmp(&other.node))
        }
    }
    impl PartialOrd for DState {
        fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
            Some(self.cmp(other))
        }
    }

    let max_bridge_len_cells = (model_span_cells * 0.11).clamp(60.0, 260.0);
    let max_bridge_dist_ext = 30; // <= 10 grid cells from true global exterior `ext == 1`

    for _round in 0..3 {
        let sil_deg = compute_sil_deg(&all_segs, &seg_nodes);
        let dangling: Vec<usize> = (0..n_nodes).filter(|&nid| sil_deg[nid] == 1).collect();
        if dangling.is_empty() {
            break;
        }
        let mut healed_any = false;
        let mut resolved = vec![false; n_nodes];

        for &start in &dangling {
            if resolved[start] {
                continue;
            }
            // Verify still degree 1
            let cur_deg = adj[start].iter().filter(|&&(_, si)| all_segs[si].is_sil).count();
            if cur_deg != 1 {
                continue;
            }

            // Collect immediate silhouette neighbor(s) within 2 hops along silhouette so we don't shortcut our own edge
            let mut self_near = vec![false; n_nodes];
            self_near[start] = true;
            for &(nb, si) in &adj[start] {
                if all_segs[si].is_sil {
                    self_near[nb] = true;
                    for &(nb2, si2) in &adj[nb] {
                        if all_segs[si2].is_sil {
                            self_near[nb2] = true;
                        }
                    }
                }
            }

            let mut best_cost: HashMap<usize, f64> = HashMap::new();
            let mut parent: HashMap<usize, (usize, usize)> = HashMap::new();
            let mut heap: BinaryHeap<DState> = BinaryHeap::new();
            best_cost.insert(start, 0.0);
            heap.push(DState {
                cost: 0.0,
                len_cells: 0.0,
                node: start,
            });

            let mut found_target: Option<usize> = None;
            let mut visited_count = 0usize;

            while let Some(st) = heap.pop() {
                if let Some(&bc) = best_cost.get(&st.node) {
                    if st.cost > bc + 1e-9 {
                        continue;
                    }
                }
                visited_count += 1;
                if visited_count > 1800 {
                    break;
                }
                if st.node != start && !self_near[st.node] {
                    let t_deg = adj[st.node].iter().filter(|&&(_, si)| all_segs[si].is_sil).count();
                    if t_deg == 1 || (t_deg >= 2 && st.len_cells >= 2.0 && st.len_cells <= 45.0) {
                        found_target = Some(st.node);
                        break;
                    }
                }
                for &(nb, si) in &adj[st.node] {
                    let seg = &all_segs[si];
                    if seg.is_sil {
                        continue;
                    }
                    if seg.mid_dist_ext > max_bridge_dist_ext {
                        continue;
                    }
                    let next_len = st.len_cells + seg.len_cells;
                    if next_len > max_bridge_len_cells {
                        continue;
                    }
                    // Strongly prefer segments hugging the true global exterior (`mid_dist_ext` near 0)
                    let penalty = 1.0 + 0.65 * (seg.mid_dist_ext as f64);
                    let next_cost = st.cost + seg.len_cells.max(0.25) * penalty;
                    if best_cost.get(&nb).map_or(true, |&prev| next_cost < prev) {
                        best_cost.insert(nb, next_cost);
                        parent.insert(nb, (st.node, si));
                        heap.push(DState {
                            cost: next_cost,
                            len_cells: next_len,
                            node: nb,
                        });
                    }
                }
            }

            if let Some(target) = found_target {
                let mut cur = target;
                while cur != start {
                    if let Some(&(prev, si)) = parent.get(&cur) {
                        all_segs[si].is_sil = true;
                        cur = prev;
                    } else {
                        break;
                    }
                }
                resolved[start] = true;
                resolved[target] = true;
                healed_any = true;
            }
        }
        if !healed_any {
            break;
        }
    }

    // Pass 3: Prune tiny inward dead-end spurs (length < 8 cells) branching off a closed loop (deg >= 3 -> deg == 1)
    let mut pruned = true;
    while pruned {
        pruned = false;
        let sil_deg = compute_sil_deg(&all_segs, &seg_nodes);
        for nid in 0..n_nodes {
            if sil_deg[nid] != 1 {
                continue;
            }
            // Walk chain from degree-1 tip until hitting a junction (deg >= 3) or another dead end
            let mut chain_segs: Vec<usize> = Vec::new();
            let mut chain_len = 0.0_f64;
            let mut cur = nid;
            let mut prev_seg = usize::MAX;
            let mut hit_junction = false;
            while chain_len < 9.0 {
                let next_opt = adj[cur]
                    .iter()
                    .copied()
                    .find(|&(_, si)| all_segs[si].is_sil && si != prev_seg);
                let Some((nb, si)) = next_opt else { break };
                chain_segs.push(si);
                chain_len += all_segs[si].len_cells;
                prev_seg = si;
                cur = nb;
                if sil_deg[cur] >= 3 {
                    hit_junction = true;
                    break;
                }
                if sil_deg[cur] != 2 {
                    break;
                }
            }
            if hit_junction && chain_len < 8.5 {
                for si in chain_segs {
                    all_segs[si].is_sil = false;
                }
                pruned = true;
            }
        }
    }

    // Pass 3.5: Seal remaining tiny mouth gaps between facing open endpoints across narrow inter-part
    // assembly slits that Stage 1 (`r_close`) intentionally bridged (so `01_Silhouette` is 100% watertight closed!).
    {
        let max_mouth_dist = ((r_close as f64) * 2.5 + 3.0) / scale;
        let max_mouth_dist_sq = max_mouth_dist * max_mouth_dist;
        let sil_deg = compute_sil_deg(&all_segs, &seg_nodes);
        let mut open_nodes: Vec<usize> = (0..n_nodes).filter(|&nid| sil_deg[nid] == 1).collect();
        let mut paired = vec![false; n_nodes];
        // Build candidate pairs sorted by shortest Euclidean gap distance
        let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
        for i in 0..open_nodes.len() {
            let u = open_nodes[i];
            for j in (i + 1)..open_nodes.len() {
                let v = open_nodes[j];
                let d2 = (node_pts[u][0] - node_pts[v][0]).powi(2) + (node_pts[u][1] - node_pts[v][1]).powi(2);
                if d2 > 1e-10 && d2 <= max_mouth_dist_sq {
                    pairs.push((d2, u, v));
                }
            }
        }
        pairs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(Ordering::Equal));
        for (d2, u, v) in pairs {
            if paired[u] || paired[v] {
                continue;
            }
            let len_cells = d2.sqrt() * scale;
            let pa = node_pts[u];
            let pb = node_pts[v];
            let mx = ((pa[0] + pb[0]) * 0.5 - min_x) * scale + PAD;
            let my = ((pa[1] + pb[1]) * 0.5 - min_y) * scale + PAD;
            let new_si = all_segs.len();
            all_segs.push(SegItem {
                a: pa,
                b: pb,
                origin_smooth: false,
                is_sil: true,
                len_cells,
                mid_dist_ext: dist_ext_at(mx, my),
                color: None,
            });
            seg_nodes.push((u, v));
            adj[u].push((v, new_si));
            adj[v].push((u, new_si));
            paired[u] = true;
            paired[v] = true;
        }
        // Any single remaining open endpoint sitting within `max_mouth_dist` of another silhouette vertex (T-corner)
        open_nodes.retain(|&nid| !paired[nid]);
        for u in open_nodes {
            let mut best: Option<(f64, usize)> = None;
            let mut self_adj = vec![false; n_nodes];
            self_adj[u] = true;
            for &(nb, si) in &adj[u] {
                if all_segs[si].is_sil {
                    self_adj[nb] = true;
                }
            }
            for v in 0..n_nodes {
                if self_adj[v] || sil_deg[v] < 2 {
                    continue;
                }
                let d2 = (node_pts[u][0] - node_pts[v][0]).powi(2) + (node_pts[u][1] - node_pts[v][1]).powi(2);
                if d2 > 1e-10 && d2 <= max_mouth_dist_sq {
                    if best.map_or(true, |(bd, _)| d2 < bd) {
                        best = Some((d2, v));
                    }
                }
            }
            if let Some((d2, v)) = best {
                let pa = node_pts[u];
                let pb = node_pts[v];
                let new_si = all_segs.len();
                all_segs.push(SegItem {
                    a: pa,
                    b: pb,
                    origin_smooth: false,
                    is_sil: true,
                    len_cells: d2.sqrt() * scale,
                    mid_dist_ext: 0,
                    color: None,
                });
                seg_nodes.push((u, v));
                adj[u].push((v, new_si));
                adj[v].push((u, new_si));
            }
        }
    }

    // Pass 4: Extract TRUE single closed outer boundary loop(s) via planar outer-face walk!
    // Deduplicate silhouette edges, split any 2D X-crossings or T-junctions so the silhouette
    // graph is strictly planar, then walk the unbounded outer face clockwise (keeping exterior
    // sky on the left). Every disconnected island becomes EXACTLY ONE closed vector loop
    // (`pts.first() == pts.last()`), while any redundant internal chords return to `sharp`/`smooth`.
    let extract_closed_outer_loops = |segs: &mut [SegItem], sn: &[(usize, usize)]| -> Vec<Vec<Pt2>> {
        // 1. Collect unique undirected silhouette segments
        let mut sil_raw: Vec<(Pt2, Pt2)> = Vec::new();
        let mut seen_pair: HashMap<(usize, usize), usize> = HashMap::new();
        let mut redundant_indices: Vec<usize> = Vec::new();
        for (si, s) in segs.iter().enumerate() {
            if !s.is_sil {
                continue;
            }
            let (u, v) = sn[si];
            if u == v || (s.a[0] - s.b[0]).hypot(s.a[1] - s.b[1]) < 1e-6 {
                redundant_indices.push(si);
                continue;
            }
            let key = if u < v { (u, v) } else { (v, u) };
            if seen_pair.contains_key(&key) {
                redundant_indices.push(si);
            } else {
                seen_pair.insert(key, si);
                sil_raw.push((node_pts[u], node_pts[v]));
            }
        }
        for si in redundant_indices {
            segs[si].is_sil = false;
        }
        if sil_raw.is_empty() {
            return Vec::new();
        }

        // 2. Planarize `sil_raw`: split at any strict 2D segment-segment intersection or near-touching T-junction
        let k = sil_raw.len();
        let mut split_ts: Vec<Vec<f64>> = vec![Vec::new(); k];
        let mut bboxes: Vec<(f64, f64, f64, f64)> = Vec::with_capacity(k);
        let t_tol = (3.2 / scale).max(1e-6);
        let t_tol_sq = t_tol * t_tol;
        for &(a, b) in &sil_raw {
            bboxes.push((a[0].min(b[0]), a[0].max(b[0]), a[1].min(b[1]), a[1].max(b[1])));
        }
        for i in 0..k {
            let (a0, a1) = sil_raw[i];
            let (ax0, ax1, ay0, ay1) = bboxes[i];
            let adx = a1[0] - a0[0];
            let ady = a1[1] - a0[1];
            let al2 = adx * adx + ady * ady;
            for j in (i + 1)..k {
                let (bx0, bx1, by0, by1) = bboxes[j];
                if ax1 + t_tol < bx0 || bx1 + t_tol < ax0 || ay1 + t_tol < by0 || by1 + t_tol < ay0 {
                    continue;
                }
                let (b0, b1) = sil_raw[j];
                let bdx = b1[0] - b0[0];
                let bdy = b1[1] - b0[1];
                let denom = adx * bdy - ady * bdx;
                if denom.abs() > 1e-9 {
                    let rx = b0[0] - a0[0];
                    let ry = b0[1] - a0[1];
                    let t = (rx * bdy - ry * bdx) / denom;
                    let u = (rx * ady - ry * adx) / denom;
                    if t > 1e-4 && t < 1.0 - 1e-4 && u > 1e-4 && u < 1.0 - 1e-4 {
                        split_ts[i].push(t);
                        split_ts[j].push(u);
                    }
                }
                // Check T-junctions: endpoints of j onto interior of i, and endpoints of i onto interior of j
                if al2 > 1e-10 {
                    for &ep in &[b0, b1] {
                        let t = ((ep[0] - a0[0]) * adx + (ep[1] - a0[1]) * ady) / al2;
                        if t > 1e-3 && t < 1.0 - 1e-3 {
                            let px = a0[0] + adx * t - ep[0];
                            let py = a0[1] + ady * t - ep[1];
                            if px * px + py * py <= t_tol_sq {
                                split_ts[i].push(t);
                            }
                        }
                    }
                }
                let bl2 = bdx * bdx + bdy * bdy;
                if bl2 > 1e-10 {
                    for &ep in &[a0, a1] {
                        let u = ((ep[0] - b0[0]) * bdx + (ep[1] - b0[1]) * bdy) / bl2;
                        if u > 1e-3 && u < 1.0 - 1e-3 {
                            let px = b0[0] + bdx * u - ep[0];
                            let py = b0[1] + bdy * u - ep[1];
                            if px * px + py * py <= t_tol_sq {
                                split_ts[j].push(u);
                            }
                        }
                    }
                }
            }
        }

        // Rebuild planarized vertex + undirected edge graph (using p_tol >= snap_tol so connected vertices stay joined!)
        let mut p_pts: Vec<Pt2> = Vec::new();
        let mut p_buckets: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        let p_tol = (2.2 / scale).max(1e-6);
        let p_tol_sq = p_tol * p_tol;
        let mut get_pnode = |p: Pt2| -> usize {
            let bx = (p[0] / p_tol).floor() as i64;
            let by = (p[1] / p_tol).floor() as i64;
            let mut best: Option<(usize, f64)> = None;
            for dx in -1..=1 {
                for dy in -1..=1 {
                    if let Some(list) = p_buckets.get(&(bx + dx, by + dy)) {
                        for &nid in list {
                            let q = p_pts[nid];
                            let d2 = (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2);
                            if d2 <= p_tol_sq && best.map_or(true, |(_, bd)| d2 < bd) {
                                best = Some((nid, d2));
                            }
                        }
                    }
                }
            }
            if let Some((nid, _)) = best {
                return nid;
            }
            let nid = p_pts.len();
            p_pts.push(p);
            p_buckets.entry((bx, by)).or_default().push(nid);
            nid
        };

        let mut p_adj: Vec<Vec<usize>> = Vec::new();
        let mut p_edge_set: HashSet<(usize, usize)> = HashSet::new();
        for i in 0..k {
            let (a, b) = sil_raw[i];
            let mut ts = std::mem::take(&mut split_ts[i]);
            ts.push(0.0);
            ts.push(1.0);
            ts.sort_by(|x, y| x.partial_cmp(y).unwrap_or(Ordering::Equal));
            let mut prev_t = ts[0];
            let mut prev_n = get_pnode(a);
            for &t in &ts[1..] {
                if t - prev_t < 1e-4 {
                    continue;
                }
                let pt = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                let cur_n = get_pnode(pt);
                let needed = prev_n.max(cur_n) + 1;
                if p_adj.len() < needed {
                    p_adj.resize_with(needed, Vec::new);
                }
                if prev_n != cur_n {
                    let ek = if prev_n < cur_n { (prev_n, cur_n) } else { (cur_n, prev_n) };
                    if p_edge_set.insert(ek) {
                        p_adj[prev_n].push(cur_n);
                        p_adj[cur_n].push(prev_n);
                    }
                }
                prev_t = t;
                prev_n = cur_n;
            }
        }
        drop(get_pnode);

        let pn = p_pts.len();
        if p_adj.len() < pn {
            p_adj.resize_with(pn, Vec::new);
        }

        // Before trimming whiskers, close any remaining sub-gap open endpoints in `p_adj`
        // so the outer perimeter is strictly closed into a 2-connected cycle!
        let max_close_dist = ((r_close as f64) * 3.2 + 8.0) / scale;
        let max_close_dist_sq = max_close_dist * max_close_dist;
        for _pass in 0..3 {
            let open_u: Vec<usize> = (0..pn).filter(|&u| p_adj[u].len() == 1).collect();
            if open_u.is_empty() {
                break;
            }
            let mut closed_any = false;
            // 1) Prefer pairing open deg-1 endpoints with each other (shortest first)
            let mut pair_cands: Vec<(f64, usize, usize)> = Vec::new();
            for i in 0..open_u.len() {
                let u = open_u[i];
                for j in (i + 1)..open_u.len() {
                    let v = open_u[j];
                    let ek = if u < v { (u, v) } else { (v, u) };
                    if p_edge_set.contains(&ek) {
                        continue;
                    }
                    let d2 = (p_pts[u][0] - p_pts[v][0]).powi(2) + (p_pts[u][1] - p_pts[v][1]).powi(2);
                    if d2 > 1e-10 && d2 <= max_close_dist_sq {
                        pair_cands.push((d2, u, v));
                    }
                }
            }
            pair_cands.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(Ordering::Equal));
            for (_, u, v) in pair_cands {
                if p_adj[u].len() != 1 || p_adj[v].len() != 1 {
                    continue;
                }
                let ek = if u < v { (u, v) } else { (v, u) };
                if p_edge_set.insert(ek) {
                    p_adj[u].push(v);
                    p_adj[v].push(u);
                    closed_any = true;
                }
            }
            // 2) Any remaining deg-1 endpoint near an existing deg>=2 silhouette node (not within 2 hops)
            for u in open_u {
                if p_adj[u].len() != 1 {
                    continue;
                }
                let nb1 = p_adj[u][0];
                let mut best: Option<(f64, usize)> = None;
                for v in 0..pn {
                    if v == u || v == nb1 || p_adj[v].len() < 2 {
                        continue;
                    }
                    if p_adj[nb1].contains(&v) {
                        continue;
                    }
                    let d2 = (p_pts[u][0] - p_pts[v][0]).powi(2) + (p_pts[u][1] - p_pts[v][1]).powi(2);
                    if d2 > 1e-10 && d2 <= max_close_dist_sq {
                        if best.map_or(true, |(bd, _)| d2 < bd) {
                            best = Some((d2, v));
                        }
                    }
                }
                if let Some((_, v)) = best {
                    let ek = if u < v { (u, v) } else { (v, u) };
                    if p_edge_set.insert(ek) {
                        p_adj[u].push(v);
                        p_adj[v].push(u);
                        closed_any = true;
                    }
                }
            }
            if !closed_any {
                break;
            }
        }

        // Iteratively trim only true dead-end whiskers (deg <= 1) after closure
        let mut active_node = vec![true; pn];
        loop {
            let mut trimmed = false;
            for u in 0..pn {
                if !active_node[u] {
                    continue;
                }
                p_adj[u].retain(|&v| active_node[v]);
                if p_adj[u].len() <= 1 {
                    active_node[u] = false;
                    trimmed = true;
                }
            }
            if !trimmed {
                break;
            }
        }

        // Exact world area of the whole-model solid silhouette (`!ext`) to validate cycle completeness
        let solid_cells = ext.iter().filter(|&&v| v == 0).count() as f64;
        let expected_solid_area = solid_cells / (scale * scale);
        let shoelace_area = |pts: &[Pt2]| -> f64 {
            let mut acc = 0.0_f64;
            for w in pts.windows(2) {
                acc += w[0][0] * w[1][1] - w[1][0] * w[0][1];
            }
            acc.abs() * 0.5
        };

        // Find connected components of the remaining closed-cycle core and trace each component's
        // exact clockwise unbounded outer face loop!
        let mut comp_vis = vec![false; pn];
        let mut loops: Vec<Vec<Pt2>> = Vec::new();
        let tau = std::f64::consts::TAU;
        let min_comp_span = span_x.max(span_y) * 0.015;

        for seed in 0..pn {
            if !active_node[seed] || comp_vis[seed] || p_adj[seed].len() < 2 {
                continue;
            }
            let mut comp_nodes: Vec<usize> = Vec::new();
            let mut stack = vec![seed];
            comp_vis[seed] = true;
            let mut cmin_x = f64::INFINITY;
            let mut cmax_x = f64::NEG_INFINITY;
            let mut cmin_y = f64::INFINITY;
            let mut cmax_y = f64::NEG_INFINITY;
            while let Some(u) = stack.pop() {
                comp_nodes.push(u);
                let pt = p_pts[u];
                cmin_x = cmin_x.min(pt[0]);
                cmax_x = cmax_x.max(pt[0]);
                cmin_y = cmin_y.min(pt[1]);
                cmax_y = cmax_y.max(pt[1]);
                for &v in &p_adj[u] {
                    if active_node[v] && !comp_vis[v] {
                        comp_vis[v] = true;
                        stack.push(v);
                    }
                }
            }
            if (cmax_x - cmin_x).max(cmax_y - cmin_y) < min_comp_span {
                continue;
            }

            // Extreme leftmost (tie-break: lowest y) vertex is GUARANTEED on the unbounded outer face
            let v0 = *comp_nodes
                .iter()
                .min_by(|&&a, &&b| {
                    p_pts[a][0]
                        .partial_cmp(&p_pts[b][0])
                        .unwrap_or(Ordering::Equal)
                        .then_with(|| p_pts[a][1].partial_cmp(&p_pts[b][1]).unwrap_or(Ordering::Equal))
                })
                .unwrap();

            // First clockwise half-edge from leftmost vertex v0: maximum angle in [-PI/2, +PI/2] (going upward!)
            let p0 = p_pts[v0];
            let Some(&v1) = p_adj[v0].iter().max_by(|&&a, &&b| {
                let ang_a = (p_pts[a][1] - p0[1]).atan2(p_pts[a][0] - p0[0]);
                let ang_b = (p_pts[b][1] - p0[1]).atan2(p_pts[b][0] - p0[0]);
                ang_a.partial_cmp(&ang_b).unwrap_or(Ordering::Equal)
            }) else {
                continue;
            };

            let mut cycle_nodes: Vec<usize> = vec![v0, v1];
            let mut prev = v0;
            let mut cur = v1;
            let max_walk = (comp_nodes.len() * 6 + 64).max(256);
            let mut visited_dir: HashSet<(usize, usize)> = HashSet::new();
            visited_dir.insert((v0, v1));

            for _ in 0..max_walk {
                let pc = p_pts[cur];
                let pp = p_pts[prev];
                let back_ang = (pp[1] - pc[1]).atan2(pp[0] - pc[0]);
                // Clockwise walk (exterior sky on left): pick neighbor with SMALLEST clockwise sweep from `back_ang`
                let mut best_nb: Option<(usize, f64)> = None;
                for &nb in &p_adj[cur] {
                    if nb == prev && p_adj[cur].len() > 1 {
                        continue;
                    }
                    let pn_pt = p_pts[nb];
                    let out_ang = (pn_pt[1] - pc[1]).atan2(pn_pt[0] - pc[0]);
                    let mut cw_delta = (back_ang - out_ang).rem_euclid(tau);
                    if cw_delta < 1e-9 {
                        cw_delta = tau;
                    }
                    if best_nb.map_or(true, |(_, bd)| cw_delta < bd) {
                        best_nb = Some((nb, cw_delta));
                    }
                }
                let Some((next, _)) = best_nb else { break };
                if cur == v0 && next == v1 {
                    break;
                }
                if !visited_dir.insert((cur, next)) {
                    break;
                }
                cycle_nodes.push(next);
                prev = cur;
                cur = next;
            }

            // Strip any back-and-forth hairpin spikes (A -> B -> A) from the closed vertex ring
            let mut ring: Vec<usize> = Vec::with_capacity(cycle_nodes.len());
            for nid in cycle_nodes {
                if ring.len() >= 2 && ring[ring.len() - 2] == nid {
                    ring.pop();
                } else {
                    ring.push(nid);
                }
            }
            if ring.len() >= 2 && *ring.last().unwrap() == ring[0] {
                ring.pop();
            }
            if ring.len() >= 3 {
                let mut raw_pts: Vec<Pt2> = ring.iter().map(|&nid| p_pts[nid]).collect();
                raw_pts.push(raw_pts[0]);
                let mut clean = collapse_collinear_run(&raw_pts);
                if clean.len() >= 4 {
                    let first = clean[0];
                    if let Some(last) = clean.last_mut() {
                        *last = first;
                    }
                    if shoelace_area(&clean) > expected_solid_area * 0.002 {
                        loops.push(clean);
                    }
                }
            }
        }

        // Sanity verify total enclosed loop area against `!ext` solid area; if a wild 3D modeling gap caused
        // the vector graph to lose > 25% of the silhouette area, trace the exact watertight `!ext` boundary!
        let total_loop_area: f64 = loops.iter().map(|l| shoelace_area(l)).sum();
        if total_loop_area >= expected_solid_area * 0.72 && !loops.is_empty() {
            return loops;
        }

        // Exact Marching-Contour boundary trace of `!ext` (guaranteed 100% closed, positive area, zero leaks)
        // Collect directed grid boundary edges keeping `ext == 1` on the left (clockwise around `!ext`)
        let mut g_next: HashMap<(usize, usize), Vec<(usize, usize)>> = HashMap::new();
        for y in 1..(gh - 1) {
            let row = y * gw;
            for x in 1..(gw - 1) {
                if ext[row + x] != 0 {
                    continue; // solid pixel has ext == 0
                }
                // Top edge (x, y) -> (x+1, y) if (x, y-1) is exterior sky
                if ext[row - gw + x] != 0 {
                    g_next.entry((x, y)).or_default().push((x + 1, y));
                }
                // Right edge (x+1, y) -> (x+1, y+1) if (x+1, y) is exterior sky
                if ext[row + x + 1] != 0 {
                    g_next.entry((x + 1, y)).or_default().push((x + 1, y + 1));
                }
                // Bottom edge (x+1, y+1) -> (x, y+1) if (x, y+1) is exterior sky
                if ext[row + gw + x] != 0 {
                    g_next.entry((x + 1, y + 1)).or_default().push((x, y + 1));
                }
                // Left edge (x, y+1) -> (x, y) if (x-1, y) is exterior sky
                if ext[row + x - 1] != 0 {
                    g_next.entry((x, y + 1)).or_default().push((x, y));
                }
            }
        }
        let mut mask_loops: Vec<Vec<Pt2>> = Vec::new();
        let all_starts: Vec<(usize, usize)> = g_next.keys().copied().collect();
        for st in all_starts {
            loop {
                let next_opt = g_next.get_mut(&st).and_then(|v| v.pop());
                let Some(mut cur) = next_opt else { break };
                let mut gpts: Vec<Pt2> = vec![
                    [min_x + (st.0 as f64 - PAD) / scale, min_y + (st.1 as f64 - PAD) / scale],
                    [min_x + (cur.0 as f64 - PAD) / scale, min_y + (cur.1 as f64 - PAD) / scale],
                ];
                let mut guard = 0usize;
                while cur != st && guard < total_cells {
                    guard += 1;
                    let nxt = g_next.get_mut(&cur).and_then(|v| v.pop());
                    let Some(npt) = nxt else { break };
                    gpts.push([
                        min_x + (npt.0 as f64 - PAD) / scale,
                        min_y + (npt.1 as f64 - PAD) / scale,
                    ]);
                    cur = npt;
                }
                if cur == st && gpts.len() >= 8 {
                    let simp = rdp_simplify(&gpts, 0.9 / scale);
                    if simp.len() >= 4 && shoelace_area(&simp) > expected_solid_area * 0.005 {
                        let mut closed = simp;
                        let first = closed[0];
                        if let Some(last) = closed.last_mut() {
                            *last = first;
                        }
                        mask_loops.push(closed);
                    }
                }
            }
        }
        if !mask_loops.is_empty() {
            mask_loops
        } else {
            loops
        }
    };

    let closed_loops = extract_closed_outer_loops(&mut all_segs, &seg_nodes);

    // Stitch contiguous internal segments cleanly back into minimal polylines while preserving per-body Plasticity colors
    let stitch_layer = |want_sil: bool, want_smooth: bool| -> (Vec<Vec<Pt2>>, Vec<Option<[u8; 3]>>) {
        let mut used = vec![false; all_segs.len()];
        let mut bucket_adj: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n_nodes];
        for (si, s) in all_segs.iter().enumerate() {
            let matches = if want_sil {
                s.is_sil
            } else {
                !s.is_sil && s.origin_smooth == want_smooth
            };
            if matches {
                let (u, v) = seg_nodes[si];
                if u != v {
                    bucket_adj[u].push((v, si));
                    bucket_adj[v].push((u, si));
                }
            } else {
                used[si] = true;
            }
        }

        let mut out: Vec<Vec<Pt2>> = Vec::new();
        let mut out_cols: Vec<Option<[u8; 3]>> = Vec::new();
        let mut starts: Vec<usize> = (0..n_nodes)
            .filter(|&n| !bucket_adj[n].is_empty() && bucket_adj[n].len() != 2)
            .collect();
        for n in 0..n_nodes {
            if bucket_adj[n].len() == 2 {
                starts.push(n);
            }
        }

        for start_node in starts {
            for idx_in_adj in 0..bucket_adj[start_node].len() {
                let (first_nb, first_si) = bucket_adj[start_node][idx_in_adj];
                if used[first_si] {
                    continue;
                }
                used[first_si] = true;
                let s0 = &all_segs[first_si];
                let chain_col = s0.color;
                let (u0, _) = seg_nodes[first_si];
                let mut pts = if u0 == start_node {
                    vec![s0.a, s0.b]
                } else {
                    vec![s0.b, s0.a]
                };
                let mut cur = first_nb;
                while cur != start_node {
                    if bucket_adj[cur].len() > 2 {
                        break;
                    }
                    let next_opt = bucket_adj[cur]
                        .iter()
                        .copied()
                        .find(|&(_, si)| !used[si] && (want_sil || all_segs[si].color == chain_col));
                    let Some((nb, si)) = next_opt else { break };
                    used[si] = true;
                    let s = &all_segs[si];
                    let (su, _) = seg_nodes[si];
                    let next_pt = if su == cur { s.b } else { s.a };
                    pts.push(next_pt);
                    cur = nb;
                }
                let clean = collapse_collinear_run(&pts);
                if clean.len() >= 2 {
                    out.push(clean);
                    out_cols.push(chain_col);
                }
            }
        }
        (out, out_cols)
    };

    if !closed_loops.is_empty() {
        direct_sil.extend(closed_loops);
    } else {
        // Fallback only for open 2D wire sketches that have no closed region at all
        let (sil_stitched, _) = stitch_layer(true, false);
        direct_sil.extend(sil_stitched);
    }
    let (sharp_stitched, sharp_stitched_cols) = stitch_layer(false, false);
    let (smooth_stitched, smooth_stitched_cols) = stitch_layer(false, true);
    direct_sharp.extend(sharp_stitched);
    direct_sharp_cols.extend(sharp_stitched_cols);
    direct_smooth.extend(smooth_stitched);
    direct_smooth_cols.extend(smooth_stitched_cols);

    layers.silhouette_colors = vec![None; direct_sil.len()];
    layers.silhouette = direct_sil;
    layers.sharp = direct_sharp;
    layers.sharp_colors = direct_sharp_cols;
    layers.smooth = direct_smooth;
    layers.smooth_colors = direct_smooth_cols;
}

/// Upgrade any cached or newly loaded snapshot to whole-model outermost silhouette classification.
pub fn upgrade_snapshot_outer_silhouette(snap: &mut LineArtSnapshot) -> bool {
    if snap.id.starts_with("sheet_") {
        return false;
    }
    let already_v4 = snap
        .raw_native_svg
        .as_deref()
        .map_or(false, |s| s.contains("<!-- PLASTILINE_OUTER_V4 -->"));
    if already_v4 {
        return false;
    }
    if !snap.sub_views.is_empty() {
        let mut combined = LineLayers {
            silhouette: Vec::new(),
            sharp: Vec::new(),
            smooth: Vec::new(),
            hidden: snap.layers.hidden.clone(),
            silhouette_colors: Vec::new(),
            sharp_colors: Vec::new(),
            smooth_colors: Vec::new(),
            hidden_colors: snap.layers.hidden_colors.clone(),
        };
        for sv in &mut snap.sub_views {
            reclassify_whole_model_outer_silhouette(&mut sv.layers);
            combined.silhouette.extend(sv.layers.silhouette.iter().cloned());
            combined.sharp.extend(sv.layers.sharp.iter().cloned());
            combined.smooth.extend(sv.layers.smooth.iter().cloned());
            combined.silhouette_colors.extend(sv.layers.silhouette_colors.iter().copied());
            combined.sharp_colors.extend(sv.layers.sharp_colors.iter().copied());
            combined.smooth_colors.extend(sv.layers.smooth_colors.iter().copied());
        }
        snap.layers = combined;
    } else {
        reclassify_whole_model_outer_silhouette(&mut snap.layers);
    }
    // If raw_native_svg was generated by older HLR without shaded raster overlays, drop stale SVG
    // so SVG export uses the clean whole-model outermost silhouette layers too.
    if snap.shaded_overlays.is_empty() {
        if let Some(ref raw) = snap.raw_native_svg {
            if !raw.contains("00_Shaded_Background") && !raw.contains("00_Sheet_Frame") {
                snap.raw_native_svg = None;
            }
        }
    }
    true
}

#[derive(Debug, Clone)]
pub struct LayerVisibility {
    pub silhouette: bool,
    pub sharp: bool,
    pub smooth: bool,
    pub hidden: bool,
    pub silhouette_fill: Option<[u8; 3]>,
    pub visible_color: [u8; 3],
    pub silhouette_color: [u8; 3],
    pub smooth_color: [u8; 3],
    pub visible_stroke: f64,
    pub silhouette_stroke: f64,
    pub hidden_stroke: f64,
}

impl Default for LayerVisibility {
    fn default() -> Self {
        Self {
            silhouette: true,
            sharp: true,
            smooth: true,
            hidden: true,
            silhouette_fill: None,
            visible_color: default_visible_color(),
            silhouette_color: default_silhouette_color(),
            smooth_color: default_smooth_color(),
            visible_stroke: 0.5,
            silhouette_stroke: 0.5,
            hidden_stroke: 0.25,
        }
    }
}

impl LayerVisibility {
    pub fn export_weights(&self, weight_scale: f64, grid_scale: f64) -> (f64, f64, f64) {
        let s = (weight_scale * grid_scale).max(0.1);
        let w_sil = (self.silhouette_stroke * 3.2 * s).clamp(0.25, 20.0);
        let w_inner = (self.visible_stroke * 2.4 * s).clamp(0.18, 16.0);
        let w_hid = (self.hidden_stroke * 2.4 * s).clamp(0.15, 12.0);
        (w_sil, w_inner, w_hid)
    }
}

/// Map world-space 2D polylines into canvas pixel space (Y-down).
pub fn map_to_canvas(
    layers: &LineLayers,
    width: f64,
    height: f64,
    margin: f64,
) -> LineLayers {
    let Some((bx0, bx1, by0, by1)) = layers.bounds() else {
        return LineLayers::default();
    };
    let span_x = (bx1 - bx0).max(1e-6);
    let span_y = (by1 - by0).max(1e-6);
    let usable_w = (width - margin * 2.0).max(10.0);
    let usable_h = (height - margin * 2.0).max(10.0);
    let scale = (usable_w / span_x).min(usable_h / span_y) * 0.92;
    let mx = (bx0 + bx1) * 0.5;
    let my = (by0 + by1) * 0.5;
    let cx = width * 0.5;
    let cy = height * 0.5;

    let map_group = |g: &[Vec<Pt2>]| -> Vec<Vec<Pt2>> {
        g.iter()
            .map(|pl| {
                pl.iter()
                    .map(|p| {
                        [
                            ((cx + (p[0] - mx) * scale) * 100.0).round() / 100.0,
                            ((cy - (p[1] - my) * scale) * 100.0).round() / 100.0,
                        ]
                    })
                    .collect()
            })
            .collect()
    };

    LineLayers {
        silhouette: map_group(&layers.silhouette),
        sharp: map_group(&layers.sharp),
        smooth: map_group(&layers.smooth),
        hidden: map_group(&layers.hidden),
        silhouette_colors: layers.silhouette_colors.clone(),
        sharp_colors: layers.sharp_colors.clone(),
        smooth_colors: layers.smooth_colors.clone(),
        hidden_colors: layers.hidden_colors.clone(),
    }
}

/// Convert a canvas-space polyline into a silky-smooth SVG path string (`M ... L ... C ... Z`).
/// - Sharp corners (turning angle > 20°) stay crisp straight `L` segments.
/// - Smooth curved runs (circles, ellipses, spheres, fillets) are fitted with clamped Catmull-Rom
///   cubic Bézier `C` segments, with seamless C1 closure on closed loops.
pub fn polyline_to_smooth_svg_path(pts: &[Pt2]) -> String {
    if pts.len() < 2 {
        return String::new();
    }
    let closed = pts.len() >= 4
        && (pts[0][0] - pts.last().unwrap()[0]).hypot(pts[0][1] - pts.last().unwrap()[1]) < 0.75;
    let n = pts.len();

    // Detect sharp corners (turning angle > 20 deg => cos < 0.9397)
    let mut is_corner = vec![false; n];
    is_corner[0] = !closed;
    is_corner[n - 1] = !closed;

    let check_corner = |prev: Pt2, curr: Pt2, next: Pt2| -> bool {
        let v1x = curr[0] - prev[0];
        let v1y = curr[1] - prev[1];
        let v2x = next[0] - curr[0];
        let v2y = next[1] - curr[1];
        let l1 = v1x.hypot(v1y);
        let l2 = v2x.hypot(v2y);
        if l1 < 1e-6 || l2 < 1e-6 {
            return true;
        }
        let cos_a = (v1x * v2x + v1y * v2y) / (l1 * l2);
        // Also treat abrupt length jump into a long straight edge as a corner so straight edges stay dead-straight
        let ratio = l1.max(l2) / l1.min(l2);
        cos_a < 0.9397 || (cos_a < 0.996 && ratio > 5.0)
    };

    for i in 1..(n - 1) {
        is_corner[i] = check_corner(pts[i - 1], pts[i], pts[i + 1]);
    }
    if closed {
        let seam_corner = check_corner(pts[n - 2], pts[0], pts[1]);
        is_corner[0] = seam_corner;
        is_corner[n - 1] = seam_corner;
    }

    let mut d = format!("M{:.2} {:.2}", pts[0][0], pts[0][1]);
    let all_smooth_closed = closed && !is_corner.iter().any(|&c| c);

    if all_smooth_closed {
        let m = n - 1; // unique points in closed loop
        for i in 0..m {
            let p_prev = pts[(i + m - 1) % m];
            let p0 = pts[i];
            let p1 = pts[(i + 1) % m];
            let p_next = pts[(i + 2) % m];
            emit_clamped_cubic(&mut d, p_prev, p0, p1, p_next);
        }
        d.push('Z');
        return d;
    }

    let mut seg_start = 0usize;
    while seg_start < n - 1 {
        let mut seg_end = seg_start + 1;
        while seg_end < n - 1 && !is_corner[seg_end] {
            seg_end += 1;
        }
        let run = &pts[seg_start..=seg_end];
        if run.len() == 2 {
            d.push_str(&format!(" L{:.2} {:.2}", run[1][0], run[1][1]));
        } else {
            let rlen = run.len();
            for j in 0..(rlen - 1) {
                let p_prev = if j == 0 { run[0] } else { run[j - 1] };
                let p0 = run[j];
                let p1 = run[j + 1];
                let p_next = if j + 2 < rlen { run[j + 2] } else { run[rlen - 1] };
                emit_clamped_cubic(&mut d, p_prev, p0, p1, p_next);
            }
        }
        seg_start = seg_end;
    }
    if closed {
        d.push('Z');
    }
    d
}

fn emit_clamped_cubic(out: &mut String, p_prev: Pt2, p0: Pt2, p1: Pt2, p_next: Pt2) {
    let chord = (p1[0] - p0[0]).hypot(p1[1] - p0[1]);
    if chord < 1e-6 {
        return;
    }
    let max_t = chord * 0.42;
    let mut t0x = (p1[0] - p_prev[0]) / 6.0;
    let mut t0y = (p1[1] - p_prev[1]) / 6.0;
    let l0 = t0x.hypot(t0y);
    if l0 > max_t && l0 > 1e-9 {
        let s = max_t / l0;
        t0x *= s;
        t0y *= s;
    }
    let mut t1x = (p_next[0] - p0[0]) / 6.0;
    let mut t1y = (p_next[1] - p0[1]) / 6.0;
    let l1 = t1x.hypot(t1y);
    if l1 > max_t && l1 > 1e-9 {
        let s = max_t / l1;
        t1x *= s;
        t1y *= s;
    }
    let c1x = p0[0] + t0x;
    let c1y = p0[1] + t0y;
    let c2x = p1[0] - t1x;
    let c2y = p1[1] - t1y;
    out.push_str(&format!(
        " C{:.2} {:.2} {:.2} {:.2} {:.2} {:.2}",
        c1x, c1y, c2x, c2y, p1[0], p1[1]
    ));
}

fn apply_sheet_color_toggle(raw: &str, use_colors: bool) -> String {
    if !raw.contains(" data-pcol=\"") {
        return raw.to_string();
    }
    if use_colors {
        raw.replace(" data-pcol=\"", " stroke=\"")
    } else {
        let mut out = String::with_capacity(raw.len());
        let mut rest = raw;
        while let Some(idx) = rest.find(" data-pcol=\"") {
            out.push_str(&rest[..idx]);
            let after = &rest[idx + 12..];
            if let Some(end_q) = after.find('"') {
                rest = &after[end_q + 1..];
            } else {
                rest = after;
                break;
            }
        }
        out.push_str(rest);
        out
    }
}

fn hex_rgb(c: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

fn replace_group_stroke_svg(raw: &str, group_id: &str, stroke_hex: &str) -> String {
    let needle = format!("id=\"{}\"", group_id);
    let mut out = String::with_capacity(raw.len() + 64);
    let mut rest = raw;
    while let Some(idx) = rest.find(&needle) {
        out.push_str(&rest[..idx]);
        let after = &rest[idx..];
        if let Some(tag_end) = after.find('>') {
            let tag = &after[..=tag_end];
            if let Some(s_pos) = tag.find("stroke=\"") {
                let s_val = &tag[s_pos + 8..];
                if let Some(q_end) = s_val.find('"') {
                    out.push_str(&tag[..s_pos + 8]);
                    out.push_str(stroke_hex);
                    out.push_str(&s_val[q_end..]);
                } else {
                    out.push_str(tag);
                }
            } else {
                out.push_str(tag);
            }
            rest = &after[tag_end + 1..];
        } else {
            out.push_str(after);
            rest = "";
            break;
        }
    }
    out.push_str(rest);
    out
}

fn apply_custom_line_colors_svg(raw: &str, vis: &LayerVisibility) -> String {
    let mut out = raw.to_string();
    if vis.silhouette_color != default_silhouette_color() {
        out = replace_group_stroke_svg(&out, "01_Silhouette", &hex_rgb(vis.silhouette_color));
    }
    if vis.visible_color != default_visible_color() {
        out = replace_group_stroke_svg(&out, "02_Sharp_Edges", &hex_rgb(vis.visible_color));
    }
    if vis.smooth_color != default_smooth_color() {
        out = replace_group_stroke_svg(&out, "03_Smooth_Tangent", &hex_rgb(vis.smooth_color));
    }
    out
}

fn apply_silhouette_fill_svg(raw: &str, fill: Option<[u8; 3]>) -> String {
    let Some([r, g, b]) = fill else {
        return raw.to_string();
    };
    let fill_attr = format!("id=\"01_Silhouette\" fill=\"#{:02X}{:02X}{:02X}\"", r, g, b);
    if raw.contains("id=\"01_Silhouette\" fill=\"none\"") {
        raw.replace("id=\"01_Silhouette\" fill=\"none\"", &fill_attr)
    } else {
        raw.replace("id=\"01_Silhouette\"", &fill_attr)
    }
}

pub fn resolve_snapshot_export_style(
    snap: &LineArtSnapshot,
    fallback_vis: &LayerVisibility,
    fallback_use_colors: bool,
) -> (LayerVisibility, bool) {
    if let Some(ref st) = snap.color_style {
        (
            LayerVisibility {
                silhouette: fallback_vis.silhouette,
                sharp: fallback_vis.sharp,
                smooth: fallback_vis.smooth,
                hidden: fallback_vis.hidden,
                silhouette_fill: if st.silhouette_fill_enabled {
                    Some(st.silhouette_fill_color)
                } else {
                    None
                },
                visible_color: st.visible_color,
                silhouette_color: st.silhouette_color,
                smooth_color: st.smooth_color,
                visible_stroke: fallback_vis.visible_stroke,
                silhouette_stroke: fallback_vis.silhouette_stroke,
                hidden_stroke: fallback_vis.hidden_stroke,
            },
            st.use_colors,
        )
    } else {
        (fallback_vis.clone(), fallback_use_colors)
    }
}

pub fn build_svg(
    snap: &LineArtSnapshot,
    vis: &LayerVisibility,
    weight_scale: f64,
    width: f64,
    height: f64,
    use_colors: bool,
) -> String {
    let (eff_vis, eff_use_colors) = resolve_snapshot_export_style(snap, vis, use_colors);
    let vis = &eff_vis;
    let use_colors = eff_use_colors;
    if let Some(ref raw) = snap.raw_native_svg {
        if raw.contains("<!-- PLASTILINE_NATIVE_HLR -->")
            && (raw.contains("00_Shaded_Background")
                || raw.contains("00_Sheet_Frame")
                || raw.contains("05_Hatching"))
        {
            let toggled = apply_sheet_color_toggle(raw, use_colors);
            let styled = apply_custom_line_colors_svg(&toggled, vis);
            return apply_silhouette_fill_svg(&styled, vis.silhouette_fill);
        }
        if !raw.contains("<!-- PLASTILINE_NATIVE_HLR -->") {
            return crate::plasticity_native_svg::build_styled_native_svg(raw, vis, weight_scale);
        }
    }
    let mapped = map_to_canvas(&snap.layers, width, height, 64.0);
    let mut s = String::new();
    s.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" width=\"{}\" height=\"{}\">\n",
        width, height, width, height
    ));
    s.push_str(&format!(
        "  <rect id=\"Canvas_Background\" x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"#FFFFFF\"/>\n",
        width, height
    ));

    let sil_hex = hex_rgb(vis.silhouette_color);
    let vis_hex = hex_rgb(vis.visible_color);
    let sm_hex = hex_rgb(vis.smooth_color);
    let (w_sil, w_inner, w_hid) = vis.export_weights(weight_scale, 1.0);
    // Bottom-to-top in SVG / Affinity: 01_Silhouette at the very bottom; 02 & 03 share identical inner weight
    let specs: [(&str, &Vec<Vec<Pt2>>, &[Option<[u8; 3]>], bool, &str, f64, Option<&str>, f64, bool); 4] = [
        ("01_Silhouette", &mapped.silhouette, &[], vis.silhouette, sil_hex.as_str(), w_sil, None, 1.0, false),
        ("04_Hidden_Dashed", &mapped.hidden, &mapped.hidden_colors, vis.hidden, "#9CA3AF", w_hid, Some("6 5"), 0.75, true),
        ("03_Smooth_Tangent", &mapped.smooth, &mapped.smooth_colors, vis.smooth, sm_hex.as_str(), w_inner, None, 1.0, true),
        ("02_Sharp_Edges", &mapped.sharp, &mapped.sharp_colors, vis.sharp, vis_hex.as_str(), w_inner, None, 1.0, true),
    ];

    for (name, pls, cols, enabled, color, w, dash, op, allow_per_path_col) in specs {
        if !enabled || pls.is_empty() {
            continue;
        }
        let dash_attr = dash
            .map(|d| format!(" stroke-dasharray=\"{}\"", d))
            .unwrap_or_default();
        let op_attr = if op < 1.0 {
            format!(" stroke-opacity=\"{:.2}\"", op)
        } else {
            String::new()
        };
        let fill_attr = if name == "01_Silhouette" {
            match vis.silhouette_fill {
                Some([r, g, b]) => format!("#{:02X}{:02X}{:02X}", r, g, b),
                None => "none".to_string(),
            }
        } else {
            "none".to_string()
        };
        s.push_str(&format!(
            "  <g id=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"{}{}>\n",
            name, fill_attr, color, w, dash_attr, op_attr
        ));
        for (idx, pl) in pls.iter().enumerate() {
            let d = polyline_to_smooth_svg_path(pl);
            if !d.is_empty() {
                let p_col = if use_colors && allow_per_path_col {
                    cols.get(idx)
                        .copied()
                        .flatten()
                        .map(|[r, g, b]| format!(" stroke=\"#{:02X}{:02X}{:02X}\"", r, g, b))
                        .unwrap_or_default()
                } else {
                    String::new()
                };
                s.push_str(&format!("    <path d=\"{}\"{}/>\n", d, p_col));
            }
        }
        s.push_str("  </g>\n");
    }
    s.push_str("</svg>\n");
    s
}

pub fn build_svg_batch(
    snaps: &[LineArtSnapshot],
    vis: &LayerVisibility,
    weight_scale: f64,
    width: f64,
    height: f64,
    use_colors: bool,
) -> String {
    if snaps.len() == 1 {
        return build_svg(&snaps[0], vis, weight_scale, width, height, use_colors);
    }
    let n = snaps.len();
    let cols = if n <= 1 { 1 } else if n <= 4 { 2 } else { 3 };
    let rows = (n + cols - 1) / cols;
    let margin = (width.min(height) * 0.055).max(48.0);
    let cell_w = ((width - margin * (cols as f64 + 1.0)) / cols as f64).max(80.0);
    let cell_h = ((height - margin * (rows as f64 + 1.0)) / rows as f64).max(80.0);

    // True 1:1 physical millimeter scale across all selected snapshots
    let mut max_mm_x = 1e-6_f64;
    let mut max_mm_y = 1e-6_f64;
    let mut boxes = Vec::with_capacity(n);
    let mut ppms = Vec::with_capacity(n);
    for snap in snaps {
        let ppm = snap.effective_px_per_mm().unwrap_or(1.0);
        ppms.push(ppm);
        if let Some((bx0, bx1, by0, by1)) = snap.layers.bounds() {
            max_mm_x = max_mm_x.max((bx1 - bx0) / ppm);
            max_mm_y = max_mm_y.max((by1 - by0) / ppm);
            boxes.push((bx0, bx1, by0, by1));
        } else {
            boxes.push((0.0, 0.0, 0.0, 0.0));
        }
    }
    let px_per_mm_out = (cell_w / max_mm_x).min(cell_h / max_mm_y) * 0.90;

    let mut s = String::new();
    s.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" width=\"{}\" height=\"{}\">\n",
        width, height, width, height
    ));
    s.push_str(&format!(
        "  <rect id=\"Canvas_Background\" x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"#FFFFFF\"/>\n",
        width, height
    ));

    for (idx, ((snap, (bx0, bx1, by0, by1)), &ppm)) in snaps.iter().zip(boxes.iter()).zip(ppms.iter()).enumerate() {
        let scale = px_per_mm_out / ppm;
        let col = idx % cols;
        let row = idx / cols;
        let cx = margin + col as f64 * (cell_w + margin) + cell_w * 0.5;
        let cy = margin + row as f64 * (cell_h + margin) + cell_h * 0.5;
        let mx = (bx0 + bx1) * 0.5;
        let my = (by0 + by1) * 0.5;
        let safe_id = format!("View_{}_{}", idx + 1, snap.view_mode);
        s.push_str(&format!("  <g id=\"{}\">\n", safe_id));

        let (snap_vis, snap_use_colors) = resolve_snapshot_export_style(snap, vis, use_colors);
        let grid_scale = if cols >= 3 { 0.55 } else if cols == 2 { 0.68 } else { 1.0 };
        let (w_sil, w_inner, w_hid) = snap_vis.export_weights(weight_scale, grid_scale);
        let sil_hex = hex_rgb(snap_vis.silhouette_color);
        let vis_hex = hex_rgb(snap_vis.visible_color);
        let sm_hex = hex_rgb(snap_vis.smooth_color);
        let specs: [(&str, &Vec<Vec<Pt2>>, &[Option<[u8; 3]>], bool, &str, f64, Option<&str>, f64, bool); 4] = [
            ("01_Silhouette", &snap.layers.silhouette, &[], snap_vis.silhouette, sil_hex.as_str(), w_sil, None, 1.0, false),
            ("04_Hidden_Dashed", &snap.layers.hidden, &snap.layers.hidden_colors, snap_vis.hidden, "#9CA3AF", w_hid, Some("6 5"), 0.75, true),
            ("03_Smooth_Tangent", &snap.layers.smooth, &snap.layers.smooth_colors, snap_vis.smooth, sm_hex.as_str(), w_inner, None, 1.0, true),
            ("02_Sharp_Edges", &snap.layers.sharp, &snap.layers.sharp_colors, snap_vis.sharp, vis_hex.as_str(), w_inner, None, 1.0, true),
        ];

        for (name, pls, pcols, enabled, color, w, dash, op, allow_per_path_col) in specs {
            if !enabled || pls.is_empty() {
                continue;
            }
            let dash_attr = dash
                .map(|d| format!(" stroke-dasharray=\"{}\"", d))
                .unwrap_or_default();
            let op_attr = if op < 1.0 {
                format!(" stroke-opacity=\"{:.2}\"", op)
            } else {
                String::new()
            };
            let fill_attr = if name == "01_Silhouette" {
                match snap_vis.silhouette_fill {
                    Some([r, g, b]) => format!("#{:02X}{:02X}{:02X}", r, g, b),
                    None => "none".to_string(),
                }
            } else {
                "none".to_string()
            };
            s.push_str(&format!(
                "    <g id=\"{}_{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"{}{}>\n",
                safe_id, name, fill_attr, color, w, dash_attr, op_attr
            ));
            for (pidx, pl) in pls.iter().enumerate() {
                let mapped_pts: Vec<Pt2> = pl
                    .iter()
                    .map(|p| [cx + (p[0] - mx) * scale, cy - (p[1] - my) * scale])
                    .collect();
                let d = polyline_to_smooth_svg_path(&mapped_pts);
                if !d.is_empty() {
                    let p_col = if snap_use_colors && allow_per_path_col {
                        pcols
                            .get(pidx)
                            .copied()
                            .flatten()
                            .map(|[r, g, b]| format!(" stroke=\"#{:02X}{:02X}{:02X}\"", r, g, b))
                            .unwrap_or_default()
                    } else {
                        String::new()
                    };
                    s.push_str(&format!("      <path d=\"{}\"{}/>\n", d, p_col));
                }
            }
            s.push_str("    </g>\n");
        }
        s.push_str("  </g>\n");
    }

    s.push_str("</svg>\n");
    s
}

fn encode_affinity_colors(cols: &[Option<[u8; 3]>], len: usize, enabled: bool, use_colors: bool) -> serde_json::Value {
    if !use_colors || !enabled || cols.is_empty() {
        return serde_json::Value::Null;
    }
    let has_any = cols.iter().take(len).any(|c| c.is_some());
    if !has_any {
        return serde_json::Value::Null;
    }
    let arr: Vec<serde_json::Value> = (0..len)
        .map(|i| match cols.get(i).copied().flatten() {
            Some([r, g, b]) => serde_json::json!([r, g, b, 255]),
            None => serde_json::Value::Null,
        })
        .collect();
    serde_json::Value::Array(arr)
}

pub fn build_affinity_js(
    snap: &LineArtSnapshot,
    vis: &LayerVisibility,
    weight_scale: f64,
    target_w: f64,
    target_h: f64,
    doc_uuid: Option<&str>,
    use_colors: bool,
) -> String {
    let (eff_vis, eff_use_colors) = resolve_snapshot_export_style(snap, vis, use_colors);
    let vis = &eff_vis;
    let use_colors = eff_use_colors;
    let margin = (target_w.min(target_h) * 0.085).max(60.0);
    let empty: Vec<Vec<Pt2>> = Vec::new();

    // Build list of sub-views (1 for single view, N for multi-view) mapped with unified snapshot bounds
    let view_entries: Vec<serde_json::Value> = if snap.sub_views.len() > 1 {
        let (bx0, bx1, by0, by1) = snap.layers.bounds().unwrap_or((0.0, 1.0, 0.0, 1.0));
        let span_x = (bx1 - bx0).max(1e-6);
        let span_y = (by1 - by0).max(1e-6);
        let avail_w = (target_w - 2.0 * margin).max(1.0);
        let avail_h = (target_h - 2.0 * margin).max(1.0);
        let scale = (avail_w / span_x).min(avail_h / span_y) * 0.92;
        let mx = (bx0 + bx1) * 0.5;
        let my = (by0 + by1) * 0.5;
        let cx = target_w * 0.5;
        let cy = target_h * 0.5;
        let map_pls = |g: &[Vec<Pt2>], enabled: bool| -> Vec<Vec<Pt2>> {
            if !enabled {
                return Vec::new();
            }
            g.iter()
                .map(|pl| {
                    pl.iter()
                        .map(|p| {
                            [
                                ((cx + (p[0] - mx) * scale) * 100.0).round() / 100.0,
                                ((cy - (p[1] - my) * scale) * 100.0).round() / 100.0,
                            ]
                        })
                        .collect()
                })
                .collect()
        };
        let grid_scale = if snap.sub_views.len() >= 5 { 0.55 } else { 0.72 };
        let (w_sil, w_inner, w_hid) = vis.export_weights(weight_scale, grid_scale);
        snap.sub_views
            .iter()
            .map(|sv| {
                let hid_pls = map_pls(&sv.layers.hidden, vis.hidden);
                let sm_pls = map_pls(&sv.layers.smooth, vis.smooth);
                let sh_pls = map_pls(&sv.layers.sharp, vis.sharp);
                let sil_pls = map_pls(&sv.layers.silhouette, vis.silhouette);
                serde_json::json!({
                    "viewName": sv.name,
                    "layers": {
                        "hidden": { "name": "04_Hidden_Dashed", "rgba": [156, 163, 175, 255], "weight": w_hid, "dash": [6, 5], "colors": encode_affinity_colors(&sv.layers.hidden_colors, hid_pls.len(), vis.hidden, use_colors), "polylines": hid_pls },
                        "smooth": { "name": "03_Smooth_Tangent", "rgba": [vis.smooth_color[0], vis.smooth_color[1], vis.smooth_color[2], 255], "weight": w_inner, "dash": serde_json::Value::Null, "colors": encode_affinity_colors(&sv.layers.smooth_colors, sm_pls.len(), vis.smooth, use_colors), "polylines": sm_pls },
                        "sharp": { "name": "02_Sharp_Edges", "rgba": [vis.visible_color[0], vis.visible_color[1], vis.visible_color[2], 255], "weight": w_inner, "dash": serde_json::Value::Null, "colors": encode_affinity_colors(&sv.layers.sharp_colors, sh_pls.len(), vis.sharp, use_colors), "polylines": sh_pls },
                        "silhouette": { "name": "01_Silhouette", "rgba": [vis.silhouette_color[0], vis.silhouette_color[1], vis.silhouette_color[2], 255], "fillRgba": vis.silhouette_fill.map(|[r, g, b]| serde_json::json!([r, g, b, 255])).unwrap_or(serde_json::Value::Null), "weight": w_sil, "dash": serde_json::Value::Null, "colors": serde_json::Value::Null, "polylines": sil_pls }
                    }
                })
            })
            .collect()
    } else {
        let mapped = map_to_canvas(&snap.layers, target_w, target_h, margin);
        let (w_sil, w_inner, w_hid) = vis.export_weights(weight_scale, 1.0);
        vec![serde_json::json!({
            "viewName": "",
            "layers": {
                "hidden": { "name": "04_Hidden_Dashed", "rgba": [156, 163, 175, 255], "weight": w_hid, "dash": [6, 5], "colors": encode_affinity_colors(&mapped.hidden_colors, mapped.hidden.len(), vis.hidden, use_colors), "polylines": if vis.hidden { &mapped.hidden } else { &empty } },
                "smooth": { "name": "03_Smooth_Tangent", "rgba": [vis.smooth_color[0], vis.smooth_color[1], vis.smooth_color[2], 255], "weight": w_inner, "dash": serde_json::Value::Null, "colors": encode_affinity_colors(&mapped.smooth_colors, mapped.smooth.len(), vis.smooth, use_colors), "polylines": if vis.smooth { &mapped.smooth } else { &empty } },
                "sharp": { "name": "02_Sharp_Edges", "rgba": [vis.visible_color[0], vis.visible_color[1], vis.visible_color[2], 255], "weight": w_inner, "dash": serde_json::Value::Null, "colors": encode_affinity_colors(&mapped.sharp_colors, mapped.sharp.len(), vis.sharp, use_colors), "polylines": if vis.sharp { &mapped.sharp } else { &empty } },
                "silhouette": { "name": "01_Silhouette", "rgba": [vis.silhouette_color[0], vis.silhouette_color[1], vis.silhouette_color[2], 255], "fillRgba": vis.silhouette_fill.map(|[r, g, b]| serde_json::json!([r, g, b, 255])).unwrap_or(serde_json::Value::Null), "weight": w_sil, "dash": serde_json::Value::Null, "colors": serde_json::Value::Null, "polylines": if vis.silhouette { &mapped.silhouette } else { &empty } }
            }
        })]
    };

    let views_payload = serde_json::Value::Array(view_entries);
    let group_label = format!("Plasticity_{}", snap.name.replace('"', "").replace('\'', ""));
    let doc_lookup = match doc_uuid {
        Some(u) => format!("Document.all.find(d => d.sessionUuid === '{}') || Document.current", u),
        None => "Document.current".to_string(),
    };

    format!(
        r#"const {{ Document, NewDocumentOptions, UnitType }} = require('/document.js');
const {{ AddChildNodesCommandBuilder, NodeChildType }} = require('/commands.js');
const {{ CurveBuilder, PolyCurve }} = require('/geometry.js');
const {{ PolyCurveNodeDefinition }} = require('/nodes.js');
const {{ RGBA8 }} = require('/colours.js');
const {{ FillDescriptor, BlendMode }} = require('/fills.js');
const {{ LineStyle, LineStyleDescriptor, LineCap, LineJoin, LineType, StrokeAlignment }} = require('/linestyle.js');

const CANVAS_W = {target_w};
const CANVAS_H = {target_h};
const VIEWS = {views_payload};

let doc = {doc_lookup};
if (!doc) {{
  const o = NewDocumentOptions.createDefault();
  o.units = UnitType.Pixel;
  o.width = CANVAS_W;
  o.height = CANVAS_H;
  o.dpi = 300;
  o.isTransparentBackground = false;
  o.createArtboard = false;
  o.pageCount = 1;
  doc = Document.create(o);
}}

function addLayerGroup(spec, dpiScale) {{
  if (!spec.polylines || spec.polylines.length === 0) return null;
  const styleOpts = {{
    cap: LineCap.Round,
    join: LineJoin.Round,
    type: spec.dash ? LineType.Dash : LineType.Solid,
    weight: spec.weight * dpiScale,
    miterLimit: 4
  }};
  if (spec.dash) {{
    styleOpts.dashPattern = spec.dash;
    styleOpts.dashPhase = 0;
    styleOpts.balancedDashes = true;
  }}
  const lineStyle = LineStyleDescriptor.create(LineStyle.create(styleOpts), {{
    strokeAlignment: StrokeAlignment.Centre
  }});

  // Partition polylines by exact Plasticity stroke color (or default spec.rgba) while keeping identical lineStyle
  const buckets = new Map();
  for (let j = 0; j < spec.polylines.length; j++) {{
    const pl = spec.polylines[j];
    if (!pl || pl.length < 2) continue;
    const rgba = (spec.colors && spec.colors[j]) ? spec.colors[j] : spec.rgba;
    const key = `${{rgba[0]}},${{rgba[1]}},${{rgba[2]}},${{rgba[3]}}`;
    let b = buckets.get(key);
    if (!b) {{
      b = {{ rgba, indices: [] }};
      buckets.set(key, b);
    }}
    b.indices.push(j);
  }}

  const shapeFill = spec.fillRgba
    ? FillDescriptor.createSolid(RGBA8(spec.fillRgba[0], spec.fillRgba[1], spec.fillRgba[2], spec.fillRgba[3]), BlendMode.Normal)
    : null;
  const builder = AddChildNodesCommandBuilder.create();
  let nodeCount = 0;
  for (const bucket of buckets.values()) {{
    const [r, g, b, a] = bucket.rgba;
    const strokeFill = FillDescriptor.createSolid(RGBA8(r, g, b, a), BlendMode.Normal);
    const idxs = bucket.indices;
    const chunkSize = idxs.length > 350 ? Math.ceil(idxs.length / 60) : 1;
    for (let start = 0; start < idxs.length; start += chunkSize) {{
      const poly = PolyCurve.create();
      const end = Math.min(idxs.length, start + chunkSize);
      let addedAny = false;
      for (let k = start; k < end; k++) {{
        const pl = spec.polylines[idxs[k]];
        const isClosed = pl.length >= 4 && Math.hypot(pl[0][0] - pl[pl.length - 1][0], pl[0][1] - pl[pl.length - 1][1]) < 0.75;
        const endIdx = isClosed ? pl.length - 1 : pl.length;
        const cb = CurveBuilder.create().beginXY(pl[0][0], pl[0][1]);
        for (let i = 1; i < endIdx; i++) cb.lineToXY(pl[i][0], pl[i][1]);
        if (isClosed) {{
          if (typeof cb.close === 'function') cb.close();
          else if (typeof cb.closeCurve === 'function') cb.closeCurve();
          else cb.lineToXY(pl[0][0], pl[0][1]);
        }}
        poly.addCurve(cb.createCurve());
        addedAny = true;
      }}
      if (addedAny) {{
        builder.addPolyCurveNode(PolyCurveNodeDefinition.create(poly, shapeFill, strokeFill, lineStyle, null));
        nodeCount++;
      }}
    }}
  }}
  if (nodeCount === 0) return null;
  doc.executeCommand(builder.createCommand(true, NodeChildType.Main));
  const sel = doc.selection;
  if (nodeCount > 1) {{
    doc.groupNodes(sel);
  }}
  const groupNode = doc.selection.firstNode;
  if (groupNode) {{
    doc.setLayerDescription(spec.name, groupNode);
  }}
  return groupNode;
}}

const dpiScale = Math.max(0.5, (doc.widthPixels || CANVAS_W) / 1920);
const topLevelNodes = [];
for (const vw of VIEWS) {{
  const layerGroups = [];
  // Bottom-to-top in Affinity Layers panel: 01_Silhouette at the very bottom, then 04, 03, 02 on top
  for (const key of ['silhouette', 'hidden', 'smooth', 'sharp']) {{
    const g = addLayerGroup(vw.layers[key], dpiScale);
    if (g) layerGroups.push(g);
  }}
  if (vw.viewName && layerGroups.length > 0) {{
    if (layerGroups.length > 1) {{
      doc.selection = layerGroups;
      doc.groupNodes(doc.selection);
    }} else {{
      doc.selection = layerGroups;
    }}
    const viewGroup = doc.selection.firstNode;
    if (viewGroup) {{
      doc.setLayerDescription(vw.viewName, viewGroup);
      topLevelNodes.push(viewGroup);
    }}
  }} else {{
    for (const g of layerGroups) topLevelNodes.push(g);
  }}
}}
if (topLevelNodes.length > 1) {{
  doc.selection = topLevelNodes;
  doc.groupNodes(doc.selection);
  const rootGroup = doc.selection.firstNode;
  if (rootGroup) doc.setLayerDescription({group_label:?}, rootGroup);
}} else if (topLevelNodes.length === 1) {{
  doc.setLayerDescription({group_label:?}, topLevelNodes[0]);
}}
console.log('IMPORTED_OK', topLevelNodes.length, doc.sessionUuid);
"#
    )
}

pub fn build_affinity_batch_js(
    snaps: &[LineArtSnapshot],
    vis: &LayerVisibility,
    weight_scale: f64,
    target_w: f64,
    target_h: f64,
    doc_uuid: Option<&str>,
    use_colors: bool,
) -> String {
    if snaps.len() == 1 {
        return build_affinity_js(&snaps[0], vis, weight_scale, target_w, target_h, doc_uuid, use_colors);
    }
    let n = snaps.len();
    let cols = if n <= 1 { 1 } else if n <= 4 { 2 } else { 3 };
    let rows = (n + cols - 1) / cols;
    let margin = (target_w.min(target_h) * 0.05).max(48.0);
    let cell_w = ((target_w - margin * (cols as f64 + 1.0)) / cols as f64).max(80.0);
    let cell_h = ((target_h - margin * (rows as f64 + 1.0)) / rows as f64).max(80.0);

    // True 1:1 physical millimeter scale across all selected snapshots:
    // Normalize each snapshot's preview coordinates by its exact px_per_mm so Current View
    // (live viewport zoom) and Standard Views export at identical 3D physical scale.
    let mut max_mm_x = 1e-6_f64;
    let mut max_mm_y = 1e-6_f64;
    let mut boxes = Vec::with_capacity(n);
    let mut ppms = Vec::with_capacity(n);
    for s in snaps {
        let ppm = s.effective_px_per_mm().unwrap_or(1.0);
        ppms.push(ppm);
        if let Some((bx0, bx1, by0, by1)) = s.layers.bounds() {
            max_mm_x = max_mm_x.max((bx1 - bx0) / ppm);
            max_mm_y = max_mm_y.max((by1 - by0) / ppm);
            boxes.push((bx0, bx1, by0, by1));
        } else {
            boxes.push((0.0, 0.0, 0.0, 0.0));
        }
    }
    let px_per_mm_out = (cell_w / max_mm_x).min(cell_h / max_mm_y) * 0.90;

    let mut items_json = Vec::with_capacity(n);
    for (idx, ((snap, (bx0, bx1, by0, by1)), &ppm)) in snaps.iter().zip(boxes.iter()).zip(ppms.iter()).enumerate() {
        let scale = px_per_mm_out / ppm;
        let col = idx % cols;
        let row = idx / cols;
        let cx = margin + col as f64 * (cell_w + margin) + cell_w * 0.5;
        let cy = margin + row as f64 * (cell_h + margin) + cell_h * 0.5;
        let mx = (bx0 + bx1) * 0.5;
        let my = (by0 + by1) * 0.5;

        let map_group = |g: &[Vec<Pt2>], enabled: bool| -> Vec<Vec<Pt2>> {
            if !enabled {
                return Vec::new();
            }
            g.iter()
                .map(|pl| {
                    pl.iter()
                        .map(|p| {
                            [
                                ((cx + (p[0] - mx) * scale) * 100.0).round() / 100.0,
                                ((cy - (p[1] - my) * scale) * 100.0).round() / 100.0,
                            ]
                        })
                        .collect()
                })
                .collect()
        };

        let (snap_vis, snap_use_colors) = resolve_snapshot_export_style(snap, vis, use_colors);
        let grid_scale = if cols >= 3 { 0.55 } else if cols == 2 { 0.68 } else { 1.0 };
        let (w_sil, w_inner, w_hid) = snap_vis.export_weights(weight_scale, grid_scale);
        let hid_pls = map_group(&snap.layers.hidden, snap_vis.hidden);
        let sm_pls = map_group(&snap.layers.smooth, snap_vis.smooth);
        let sh_pls = map_group(&snap.layers.sharp, snap_vis.sharp);
        let sil_pls = map_group(&snap.layers.silhouette, snap_vis.silhouette);

        items_json.push(serde_json::json!({
            "groupName": format!("Plasticity_{}", snap.name.replace('"', "").replace('\'', "")),
            "layers": {
                "hidden": { "name": "04_Hidden_Dashed", "rgba": [156,163,175,255], "weight": w_hid, "dash": [6,5], "colors": encode_affinity_colors(&snap.layers.hidden_colors, hid_pls.len(), snap_vis.hidden, snap_use_colors), "polylines": hid_pls },
                "smooth": { "name": "03_Smooth_Tangent", "rgba": [snap_vis.smooth_color[0], snap_vis.smooth_color[1], snap_vis.smooth_color[2], 255], "weight": w_inner, "dash": serde_json::Value::Null, "colors": encode_affinity_colors(&snap.layers.smooth_colors, sm_pls.len(), snap_vis.smooth, snap_use_colors), "polylines": sm_pls },
                "sharp": { "name": "02_Sharp_Edges", "rgba": [snap_vis.visible_color[0], snap_vis.visible_color[1], snap_vis.visible_color[2], 255], "weight": w_inner, "dash": serde_json::Value::Null, "colors": encode_affinity_colors(&snap.layers.sharp_colors, sh_pls.len(), snap_vis.sharp, snap_use_colors), "polylines": sh_pls },
                "silhouette": { "name": "01_Silhouette", "rgba": [snap_vis.silhouette_color[0], snap_vis.silhouette_color[1], snap_vis.silhouette_color[2], 255], "fillRgba": snap_vis.silhouette_fill.map(|[r, g, b]| serde_json::json!([r, g, b, 255])).unwrap_or(serde_json::Value::Null), "weight": w_sil, "dash": serde_json::Value::Null, "colors": serde_json::Value::Null, "polylines": sil_pls }
            }
        }));
    }

    let items_val = serde_json::Value::Array(items_json);
    let doc_lookup = match doc_uuid {
        Some(u) => format!("Document.all.find(d => d.sessionUuid === '{}') || Document.current", u),
        None => "Document.current".to_string(),
    };

    format!(
        r#"const {{ Document, NewDocumentOptions, UnitType }} = require('/document.js');
const {{ AddChildNodesCommandBuilder, NodeChildType }} = require('/commands.js');
const {{ CurveBuilder, PolyCurve }} = require('/geometry.js');
const {{ PolyCurveNodeDefinition }} = require('/nodes.js');
const {{ RGBA8 }} = require('/colours.js');
const {{ FillDescriptor, BlendMode }} = require('/fills.js');
const {{ LineStyle, LineStyleDescriptor, LineCap, LineJoin, LineType, StrokeAlignment }} = require('/linestyle.js');

const CANVAS_W = {target_w};
const CANVAS_H = {target_h};
const ITEMS = {items_val};

let doc = {doc_lookup};
if (!doc) {{
  const o = NewDocumentOptions.createDefault();
  o.units = UnitType.Pixel;
  o.width = CANVAS_W;
  o.height = CANVAS_H;
  o.dpi = 300;
  o.isTransparentBackground = false;
  o.createArtboard = false;
  o.pageCount = 1;
  doc = Document.create(o);
}}

const dpiScale = Math.max(0.5, (doc.widthPixels || CANVAS_W) / 1920);
const viewGroups = [];

for (const item of ITEMS) {{
  const created = [];
  // Bottom-to-top in Affinity Layers panel: 01_Silhouette at the very bottom, then 04, 03, 02 on top
  for (const key of ['silhouette', 'hidden', 'smooth', 'sharp']) {{
    const spec = item.layers[key];
    if (!spec.polylines || spec.polylines.length === 0) continue;
    const styleOpts = {{
      cap: LineCap.Round,
      join: LineJoin.Round,
      type: spec.dash ? LineType.Dash : LineType.Solid,
      weight: spec.weight * dpiScale,
      miterLimit: 4
    }};
    if (spec.dash) {{
      styleOpts.dashPattern = spec.dash;
      styleOpts.dashPhase = 0;
      styleOpts.balancedDashes = true;
    }}
    const lineStyle = LineStyleDescriptor.create(LineStyle.create(styleOpts), {{
      strokeAlignment: StrokeAlignment.Centre
    }});
    const buckets = new Map();
    for (let j = 0; j < spec.polylines.length; j++) {{
      const pl = spec.polylines[j];
      if (!pl || pl.length < 2) continue;
      const rgba = (spec.colors && spec.colors[j]) ? spec.colors[j] : spec.rgba;
      const ckey = `${{rgba[0]}},${{rgba[1]}},${{rgba[2]}},${{rgba[3]}}`;
      let b = buckets.get(ckey);
      if (!b) {{
        b = {{ rgba, indices: [] }};
        buckets.set(ckey, b);
      }}
      b.indices.push(j);
    }}
    const shapeFill = spec.fillRgba
      ? FillDescriptor.createSolid(RGBA8(spec.fillRgba[0], spec.fillRgba[1], spec.fillRgba[2], spec.fillRgba[3]), BlendMode.Normal)
      : null;
    const builder = AddChildNodesCommandBuilder.create();
    let nodeCount = 0;
    for (const bucket of buckets.values()) {{
      const [r, g, b, a] = bucket.rgba;
      const strokeFill = FillDescriptor.createSolid(RGBA8(r, g, b, a), BlendMode.Normal);
      const idxs = bucket.indices;
      const chunkSize = idxs.length > 350 ? Math.ceil(idxs.length / 60) : 1;
      for (let start = 0; start < idxs.length; start += chunkSize) {{
        const poly = PolyCurve.create();
        const end = Math.min(idxs.length, start + chunkSize);
        let addedAny = false;
        for (let k = start; k < end; k++) {{
          const pl = spec.polylines[idxs[k]];
          const isClosed = pl.length >= 4 && Math.hypot(pl[0][0] - pl[pl.length - 1][0], pl[0][1] - pl[pl.length - 1][1]) < 0.75;
          const endIdx = isClosed ? pl.length - 1 : pl.length;
          const cb = CurveBuilder.create().beginXY(pl[0][0], pl[0][1]);
          for (let i = 1; i < endIdx; i++) cb.lineToXY(pl[i][0], pl[i][1]);
          if (isClosed) {{
            if (typeof cb.close === 'function') cb.close();
            else if (typeof cb.closeCurve === 'function') cb.closeCurve();
            else cb.lineToXY(pl[0][0], pl[0][1]);
          }}
          poly.addCurve(cb.createCurve());
          addedAny = true;
        }}
        if (addedAny) {{
          builder.addPolyCurveNode(PolyCurveNodeDefinition.create(poly, shapeFill, strokeFill, lineStyle, null));
          nodeCount++;
        }}
      }}
    }}
    if (nodeCount === 0) continue;
    doc.executeCommand(builder.createCommand(true, NodeChildType.Main));
    if (nodeCount > 1) {{
      doc.groupNodes(doc.selection);
    }}
    const added = doc.selection.firstNode;
    if (added) {{
      doc.setLayerDescription(spec.name, added);
      created.push(added);
    }}
  }}
  if (created.length > 1) {{
    doc.selection = created;
    doc.groupNodes(doc.selection);
    const g = doc.selection.firstNode;
    if (g) {{
      doc.setLayerDescription(item.groupName, g);
      viewGroups.push(g);
    }}
  }} else if (created.length === 1) {{
    doc.setLayerDescription(item.groupName, created[0]);
    viewGroups.push(created[0]);
  }}
}}

if (viewGroups.length > 1) {{
  doc.selection = viewGroups;
  doc.groupNodes(doc.selection);
  const root = doc.selection.firstNode;
  if (root) doc.setLayerDescription('Plasticity_Batch_LineArt', root);
}}
console.log('BATCH_IMPORTED_OK', viewGroups.length, doc.sessionUuid);
"#
    )
}

pub fn storage_path() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    let dir = base.join("PlastiLine");
    let _ = fs::create_dir_all(&dir);
    dir.join("snapshots.json")
}

pub fn load_snapshots() -> Vec<LineArtSnapshot> {
    let p = storage_path();
    let mut list: Vec<LineArtSnapshot> = fs::read_to_string(&p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let mut changed = false;
    for snap in &mut list {
        if upgrade_snapshot_outer_silhouette(snap) {
            changed = true;
        }
    }
    if changed {
        save_snapshots(&list);
    }
    list
}

pub fn save_snapshots(list: &[LineArtSnapshot]) {
    let p = storage_path();
    if let Ok(s) = serde_json::to_string_pretty(list) {
        let _ = fs::write(p, s);
    }
}

fn style_prefs_path() -> PathBuf {
    let p = storage_path();
    p.parent()
        .map(|d| d.join("style_prefs.json"))
        .unwrap_or_else(|| PathBuf::from("style_prefs.json"))
}

pub fn load_style_prefs() -> StyleColorPrefs {
    let p = style_prefs_path();
    fs::read_to_string(&p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_style_prefs(prefs: &StyleColorPrefs) {
    let p = style_prefs_path();
    if let Ok(s) = serde_json::to_string_pretty(prefs) {
        let _ = fs::write(p, s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stitch_dedup_svg_and_affinity() {
        let raw = RawViewExtraction {
            view: "iso".to_string(),
            silhouette: vec![[0.0, 0.0, 1.0, 0.0], [1.0, 0.0, 1.0, 1.0]],
            sharp: vec![[0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.5, 0.5]],
            smooth: vec![],
            hidden: vec![[0.2, 0.2, 0.8, 0.8]],
        };
        let layers = process_raw_view(&raw);
        assert_eq!(layers.silhouette.len(), 1);
        assert_eq!(layers.silhouette[0].len(), 3);
        assert_eq!(layers.sharp.len(), 1); // duplicate with silhouette removed
        assert_eq!(layers.hidden.len(), 1);

        let snap = LineArtSnapshot {
            id: "test_1".to_string(),
            name: "线稿 #1".to_string(),
            view_mode: "iso".to_string(),
            created_at: "16:45:00".to_string(),
            camera: CameraState::default(),
            bbox_mm: [80.0, 40.0, 120.0],
            body_count: 1,
            edge_count: 12,
            selection_mode: "all".to_string(),
            raw_native_svg: None,
            shaded_overlays: Vec::new(),
            sub_views: Vec::new(),
            color_style: None,
            px_per_mm: None,
            layers,
        };
        let vis = LayerVisibility::default();
        let svg = build_svg(&snap, &vis, 1.0, 1600.0, 900.0, false);
        assert!(svg.contains("01_Silhouette"));
        assert!(svg.contains("04_Hidden_Dashed"));
        // Verify 01_Silhouette is at the bottom (appears before 02_Sharp_Edges in SVG)
        let pos_sil = svg.find("01_Silhouette").unwrap();
        let pos_sharp = svg.find("02_Sharp_Edges").unwrap();
        assert!(pos_sil < pos_sharp, "01_Silhouette must be emitted first (bottom layer)");

        let js = build_affinity_js(&snap, &vis, 1.0, 2480.0, 3508.0, None, false);
        assert!(js.contains("PolyCurveNodeDefinition"));
        assert!(js.contains("01_Silhouette"));
        assert!(js.contains("['silhouette', 'hidden', 'smooth', 'sharp']"));

        let batch_js = build_affinity_batch_js(&[snap.clone(), snap.clone()], &vis, 1.0, 2480.0, 3508.0, None, false);
        assert!(batch_js.contains("Plasticity_Batch_LineArt"));
        assert!(batch_js.contains("BATCH_IMPORTED_OK"));

        let batch_svg = build_svg_batch(&[snap.clone(), snap], &vis, 1.0, 1920.0, 1080.0, false);
        assert!(batch_svg.contains("View_1_iso"));
        assert!(batch_svg.contains("View_2_iso"));

        // Verify oblique bottom-right view (#5: 20 deg off -Z) maps to 3D isoBR instead of flat 2D bottom
        let snap5_cam = CameraState {
            direction: [0.178015, -0.292042, -0.939693],
            up: [0.489092, -0.802379, 0.342020],
            target: [0.0, 0.0, 0.0],
            height: 0.11,
            projection: "orthographic".to_string(),
        };
        let (k5, _, _) = crate::plasticity_mcp::resolve_named_view("current", &snap5_cam);
        assert_eq!(k5, "isoBR");

        // Verify genuinely axial top view (#4: 1.5 deg off +Z) maps to top
        let snap4_cam = CameraState {
            direction: [0.017429, -0.020772, 0.999632],
            up: [-0.642549, 0.765764, 0.027115],
            target: [0.0, 0.0, 0.0],
            height: 0.11,
            projection: "orthographic".to_string(),
        };
        let (k4, _, _) = crate::plasticity_mcp::resolve_named_view("current", &snap4_cam);
        assert_eq!(k4, "top");

        // Verify smooth cubic Bezier path generation on a closed circle vs sharp L on a 90-deg corner
        let circle: Vec<Pt2> = (0..=36)
            .map(|i| {
                let a = (i as f64) * std::f64::consts::TAU / 36.0;
                [100.0 + 50.0 * a.cos(), 100.0 + 50.0 * a.sin()]
            })
            .collect();
        let d_circle = polyline_to_smooth_svg_path(&circle);
        assert!(d_circle.contains(" C"), "expected cubic Bezier C on circle: {}", d_circle);
        assert!(d_circle.ends_with('Z'), "expected closed Z on circle");

        let corner = vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0]];
        let d_corner = polyline_to_smooth_svg_path(&corner);
        assert!(d_corner.contains(" L"), "expected sharp L on 90-deg corner: {}", d_corner);
        assert!(!d_corner.contains(" C"), "should not curve a 90-deg corner: {}", d_corner);

        // Verify Plasticity native Export Hidden Line SVG parser (with A arcs, C Beziers & semantic <g> layers)
        let sample_native = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1000 1000">
<g id="Drawing">
<g id="SilhouetteLine-Visible">
<path d="M 100 100 L 200 100 A 50 50 0 0 1 250 150" stroke="black" stroke-width="1" fill="none"/>
</g>
<g id="Edge-Visible-NotSmooth">
<path d="M 100 100 L 100 200" stroke="black" stroke-width="0.75" fill="none"/>
</g>
<g id="Edge-Visible-Smooth">
<path d="M 120 120 C 140 120 160 140 160 160" stroke="black" stroke-width="0.5" fill="none"/>
</g>
<g id="Edge-Hidden-NotSmooth" stroke-dasharray="3,1.5">
<path d="M 150 150 L 220 150" stroke="black" stroke-width="0.25" fill="none"/>
</g>
</g>
</svg>"#;
        let parsed = crate::plasticity_native_svg::parse_plasticity_svg(sample_native).expect("parse native svg failed");
        assert_eq!(parsed.silhouette.len(), 1);
        assert!(parsed.silhouette[0].len() >= 6, "arc should be smoothly tessellated");
        assert_eq!(parsed.sharp.len(), 1);
        assert_eq!(parsed.smooth.len(), 1);
        assert_eq!(parsed.hidden.len(), 1);

        let vis_no_hid = LayerVisibility { silhouette: true, sharp: true, smooth: true, hidden: false, ..LayerVisibility::default() };
        let styled = crate::plasticity_native_svg::build_styled_native_svg(sample_native, &vis_no_hid, 2.0);
        assert!(styled.contains("A 50 50 0 0 1 250 150"), "native A arc must be preserved losslessly");
        assert!(!styled.contains("Edge-Hidden-NotSmooth"), "disabled hidden layer should be omitted");
        assert!(styled.contains("stroke-width=\"2.00\""), "stroke-width should scale by weight_scale");
    }

    #[test]
    fn test_whole_model_outer_silhouette_excludes_internal_gaps_and_holes() {
        // Multi-part assembly with outer frame, internal lens circle, and enclosed through-gap between left pod & main body
        let mut syn = LineLayers {
            silhouette: vec![
                vec![[100.0, 100.0], [800.0, 100.0], [800.0, 850.0], [240.0, 850.0], [240.0, 720.0], [80.0, 720.0], [80.0, 350.0], [100.0, 350.0], [100.0, 100.0]],
                vec![[180.0, 350.0], [240.0, 350.0], [240.0, 680.0], [180.0, 680.0], [180.0, 350.0]],
                (0..=32).map(|i| {
                    let a = (i as f64) * std::f64::consts::TAU / 32.0;
                    [500.0 + 60.0 * a.cos(), 700.0 + 60.0 * a.sin()]
                }).collect(),
            ],
            sharp: vec![
                vec![[340.0, 260.0], [660.0, 260.0], [660.0, 560.0], [340.0, 560.0], [340.0, 260.0]],
            ],
            smooth: vec![
                vec![[380.0, 300.0], [620.0, 300.0]],
            ],
            hidden: vec![],
            silhouette_colors: vec![None, Some([17, 77, 0]), Some([56, 101, 204])],
            sharp_colors: vec![Some([17, 77, 0])],
            smooth_colors: vec![Some([56, 101, 204])],
            hidden_colors: vec![],
        };
        reclassify_whole_model_outer_silhouette(&mut syn);
        assert_eq!(syn.silhouette.len(), 1, "outermost perimeter must be merged into 1 single closed curve");
        let p0 = syn.silhouette[0][0];
        let pn = *syn.silhouette[0].last().unwrap();
        assert!((p0[0] - pn[0]).hypot(p0[1] - pn[1]) < 1e-6, "single silhouette curve must be exactly closed");
        let rep = measure_silhouette_continuity(&syn);
        assert_eq!(rep.open_breaks, 0, "synthetic outer contour must have 0 breaks: {:?}", rep.break_points);
        assert!(syn.sharp.len() >= 3, "internal enclosed gap and internal lens circle must be grouped with internal sharp edges");
        assert!(syn.sharp_colors.contains(&Some([17, 77, 0])), "Plasticity sharp material color must survive reclassification");
        assert!(syn.smooth_colors.contains(&Some([56, 101, 204])), "Plasticity smooth material color must survive reclassification");

        let snap = LineArtSnapshot {
            id: "test_color".to_string(),
            name: "ColorTest".to_string(),
            view_mode: "front".to_string(),
            created_at: "00:00:00".to_string(),
            camera: CameraState::default(),
            bbox_mm: [100.0, 100.0, 100.0],
            body_count: 2,
            edge_count: 10,
            selection_mode: "all".to_string(),
            raw_native_svg: None,
            shaded_overlays: Vec::new(),
            sub_views: Vec::new(),
            color_style: None,
            px_per_mm: None,
            layers: syn,
        };
        let vis = LayerVisibility::default();
        // use_colors = false: 02 & 03 both dark #18181B / [24,24,27,255] with identical 1.8 weight; 01 at bottom
        let svg_mono = build_svg(&snap, &vis, 1.0, 1920.0, 1080.0, false);
        assert!(svg_mono.find("id=\"01_Silhouette\"").unwrap() < svg_mono.find("id=\"03_Smooth_Tangent\"").unwrap());
        assert!(svg_mono.find("id=\"03_Smooth_Tangent\"").unwrap() < svg_mono.find("id=\"02_Sharp_Edges\"").unwrap());
        assert!(svg_mono.contains("id=\"03_Smooth_Tangent\" fill=\"none\" stroke=\"#18181B\" stroke-width=\"1.20\""));
        assert!(svg_mono.contains("id=\"02_Sharp_Edges\" fill=\"none\" stroke=\"#18181B\" stroke-width=\"1.20\""));
        assert!(!svg_mono.contains("#114D00"), "mono mode must not emit Plasticity colors");

        // use_colors = true: 02 & 03 keep identical 1.8 weight and carry exact Plasticity colors
        let svg_col = build_svg(&snap, &vis, 1.0, 1920.0, 1080.0, true);
        assert!(svg_col.contains("stroke=\"#114D00\""), "color mode must emit sharp Plasticity color");
        assert!(svg_col.contains("stroke=\"#3865CC\""), "color mode must emit smooth Plasticity color");

        let js_mono = build_affinity_js(&snap, &vis, 1.0, 1920.0, 1080.0, None, false);
        assert!(js_mono.contains("['silhouette', 'hidden', 'smooth', 'sharp']"));
        assert!(!js_mono.contains("[17,77,0,255]"), "mono Affinity JS must not include Plasticity colors");

        let js_col = build_affinity_js(&snap, &vis, 1.0, 1920.0, 1080.0, None, true);
        assert!(js_col.contains("[17,77,0,255]"), "color Affinity JS must include sharp Plasticity RGBA");
        assert!(js_col.contains("[56,101,204,255]"), "color Affinity JS must include smooth Plasticity RGBA");

        // Verify 2D Engineering Sheet preserves 00_Sheet_Frame text & responds cleanly to use_colors toggle
        let sheet_raw = concat!(
            "<!-- PLASTILINE_NATIVE_HLR --><!-- PLASTILINE_OUTER_V2 -->\n",
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1188 840\">\n",
            "  <g id=\"00_Sheet_Frame\"><text x=\"10\" y=\"20\">ISO A4</text><text x=\"30\" y=\"40\">FRONT VIEW (1:10)</text></g>\n",
            "  <g id=\"01_Silhouette\" stroke=\"#09090B\" stroke-width=\"0.60\"><path d=\"M0 0 L10 0\"/></g>\n",
            "  <g id=\"03_Smooth_Tangent\" stroke=\"#18181B\" stroke-width=\"0.50\"><path d=\"M1 1 L9 1\" data-pcol=\"#3865CC\"/></g>\n",
            "  <g id=\"02_Sharp_Edges\" stroke=\"#18181B\" stroke-width=\"0.50\"><path d=\"M2 2 L8 2\" data-pcol=\"#A3FE8A\"/></g>\n",
            "</svg>"
        );
        let sheet_snap = LineArtSnapshot {
            id: "sheet_test_1".to_string(),
            name: "工程图 #1 · ISO A4".to_string(),
            view_mode: "iso".to_string(),
            created_at: "00:00:00".to_string(),
            camera: CameraState::default(),
            bbox_mm: [100.0, 100.0, 100.0],
            body_count: 2,
            edge_count: 3,
            selection_mode: "all".to_string(),
            raw_native_svg: Some(sheet_raw.to_string()),
            shaded_overlays: Vec::new(),
            sub_views: Vec::new(),
            color_style: None,
            px_per_mm: None,
            layers: LineLayers::default(),
        };
        let sheet_mono = build_svg(&sheet_snap, &vis, 1.0, 1920.0, 1080.0, false);
        assert!(sheet_mono.contains("id=\"00_Sheet_Frame\""));
        assert!(sheet_mono.contains(">ISO A4</text>"));
        assert!(sheet_mono.contains(">FRONT VIEW (1:10)</text>"));
        assert!(!sheet_mono.contains("data-pcol="));
        assert!(!sheet_mono.contains("#3865CC"));

        let sheet_col = build_svg(&sheet_snap, &vis, 1.0, 1920.0, 1080.0, true);
        assert!(sheet_col.contains("stroke=\"#3865CC\""));
        assert!(sheet_col.contains("stroke=\"#A3FE8A\""));
        assert!(sheet_col.find("id=\"01_Silhouette\"").unwrap() < sheet_col.find("id=\"02_Sharp_Edges\"").unwrap());

        // Verify optional outer silhouette solid fill & independent per-category custom line colors
        let mut vis_fill = LayerVisibility::default();
        vis_fill.silhouette_fill = Some([147, 197, 253]); // #93C5FD
        vis_fill.silhouette_color = [239, 68, 68]; // #EF4444
        vis_fill.visible_color = [37, 99, 235]; // #2563EB
        vis_fill.smooth_color = [16, 185, 129]; // #10B981
        let svg_filled = build_svg(&snap, &vis_fill, 1.0, 1920.0, 1080.0, false);
        assert!(svg_filled.contains("id=\"01_Silhouette\" fill=\"#93C5FD\" stroke=\"#EF4444\""), "regular SVG should apply silhouette fill + custom color");
        assert!(svg_filled.contains("id=\"02_Sharp_Edges\" fill=\"none\" stroke=\"#2563EB\""), "regular SVG should apply visible custom color");
        assert!(svg_filled.contains("id=\"03_Smooth_Tangent\" fill=\"none\" stroke=\"#10B981\""), "regular SVG should apply smooth custom color");
        let sheet_filled = build_svg(&sheet_snap, &vis_fill, 1.0, 1920.0, 1080.0, false);
        assert!(sheet_filled.contains("id=\"01_Silhouette\" fill=\"#93C5FD\""), "2D sheet SVG should apply silhouette fill");
        assert!(sheet_filled.contains("stroke=\"#EF4444\""), "2D sheet SVG should apply silhouette custom stroke color");
        assert!(sheet_filled.contains("stroke=\"#2563EB\""), "2D sheet SVG should apply visible custom stroke color");
        assert!(sheet_filled.contains("stroke=\"#10B981\""), "2D sheet SVG should apply smooth custom stroke color");
        let js_filled = build_affinity_js(&snap, &vis_fill, 1.0, 1920.0, 1080.0, None, false);
        assert!(js_filled.contains("\"fillRgba\":[147,197,253,255]"), "Affinity JS should include silhouette fillRgba");
        assert!(js_filled.contains("[239,68,68,255]"), "Affinity JS should include custom silhouette stroke color");
        assert!(js_filled.contains("[37,99,235,255]"), "Affinity JS should include custom visible stroke color");
        assert!(js_filled.contains("[16,185,129,255]"), "Affinity JS should include custom smooth stroke color");
        assert!(js_filled.contains("PolyCurveNodeDefinition.create(poly, shapeFill, strokeFill"));

        // Verify 6 recent + 6 favorite + custom preset save/apply + JSON round-trip
        let mut opts_p = HiddenLineOptions::default();
        for i in 0..8u8 {
            opts_p.push_recent_fill_color([i * 10, i * 12, i * 15]);
        }
        assert_eq!(opts_p.recent_fill_colors.len(), 6);
        assert_eq!(opts_p.recent_fill_colors[0], [70, 84, 105]);

        opts_p.favorite_fill_colors.clear();
        for i in 0..8u8 {
            assert!(opts_p.toggle_favorite_fill_color([i, i + 1, i + 2]));
        }
        assert_eq!(opts_p.favorite_fill_colors.len(), 6);
        assert!(!opts_p.toggle_favorite_fill_color([7, 8, 9]));
        assert_eq!(opts_p.favorite_fill_colors.len(), 5);

        opts_p.visible_color = [30, 60, 90];
        opts_p.silhouette_color = [15, 25, 35];
        opts_p.smooth_color = [80, 90, 100];
        opts_p.silhouette_fill_enabled = true;
        opts_p.silhouette_fill_color = [242, 184, 216];
        opts_p.save_custom_preset("说明书蓝".to_string(), 2);
        let prefs_json = serde_json::to_string(&opts_p.to_style_prefs()).unwrap();
        let restored: StyleColorPrefs = serde_json::from_str(&prefs_json).unwrap();
        let mut opts_r = HiddenLineOptions::default();
        opts_r.apply_style_prefs(&restored);
        assert_eq!(opts_r.custom_presets.len(), 1);
        opts_r.visible_color = [0, 0, 0];
        opts_r.silhouette_fill_enabled = false;
        assert_eq!(opts_r.apply_custom_preset(0), Some(2));
        assert_eq!(opts_r.visible_color, [30, 60, 90]);
        assert!(opts_r.silhouette_fill_enabled);
        assert_eq!(opts_r.silhouette_fill_color, [242, 184, 216]);

        // Verify per-snapshot independent color styles in batch SVG & batch Affinity JS
        let mut s1 = snap.clone();
        s1.id = "s1".to_string();
        s1.color_style = Some(SnapshotColorStyle {
            light_bg: true,
            canvas_bg_mode: Some(1),
            use_colors: false,
            visible_color: [20, 40, 60],
            silhouette_color: [200, 10, 20],
            smooth_color: [30, 50, 70],
            dark_visible_color: default_dark_visible_color(),
            dark_silhouette_color: default_dark_silhouette_color(),
            dark_smooth_color: default_dark_smooth_color(),
            silhouette_fill_enabled: true,
            silhouette_fill_color: [242, 184, 216], // #F2B8D8
        });
        let mut s2 = snap.clone();
        s2.id = "s2".to_string();
        s2.color_style = Some(SnapshotColorStyle {
            light_bg: true,
            canvas_bg_mode: Some(2),
            use_colors: false,
            visible_color: [10, 120, 30],
            silhouette_color: [15, 25, 210],
            smooth_color: [40, 80, 120],
            dark_visible_color: default_dark_visible_color(),
            dark_silhouette_color: default_dark_silhouette_color(),
            dark_smooth_color: default_dark_smooth_color(),
            silhouette_fill_enabled: true,
            silhouette_fill_color: [147, 197, 253], // #93C5FD
        });
        let batch_svg_ind = build_svg_batch(&[s1.clone(), s2.clone()], &LayerVisibility::default(), 1.0, 1920.0, 1080.0, false);
        assert!(batch_svg_ind.contains("fill=\"#F2B8D8\" stroke=\"#C80A14\""), "snapshot 1 should export its own pink fill + red silhouette");
        assert!(batch_svg_ind.contains("fill=\"#93C5FD\" stroke=\"#0F19D2\""), "snapshot 2 should export its own blue fill + blue silhouette");
        let batch_js_ind = build_affinity_batch_js(&[s1, s2], &LayerVisibility::default(), 1.0, 1920.0, 1080.0, None, false);
        assert!(batch_js_ind.contains("[242,184,216,255]"), "Affinity batch should preserve snapshot 1 fill");
        assert!(batch_js_ind.contains("[147,197,253,255]"), "Affinity batch should preserve snapshot 2 fill");
    }

    #[test]
    #[ignore]
    fn test_live_iso_a4_sheet_text_and_layers() {
        let mut p = crate::plasticity_mcp::PlasticityClient::new();
        let mut opts = HiddenLineOptions::default();
        opts.hidden_enabled = false;
        opts.use_colors = true;
        let t0 = std::time::Instant::now();
        let snap = p
            .capture_engineering_sheet(&opts, "ISO_A4", 1)
            .expect("capture_engineering_sheet ISO_A4 failed");
        let ms = t0.elapsed().as_millis();
        let vis = LayerVisibility::default();
        let svg_mono = build_svg(&snap, &vis, 1.0, 1920.0, 1080.0, false);
        let svg_col = build_svg(&snap, &vis, 1.0, 1920.0, 1080.0, true);

        let text_cnt = svg_mono.matches("<text ").count();
        let pos_frame = svg_mono.find("id=\"00_Sheet_Frame\"").expect("missing 00_Sheet_Frame");
        let pos_views = svg_mono.find("id=\"PLASTILINE_Sheet_Views\"").expect("missing PLASTILINE_Sheet_Views");
        assert!(pos_frame < pos_views, "expected 00_Sheet_Frame before PLASTILINE_Sheet_Views");
        assert_eq!(snap.sub_views.len(), 4, "expected 4 engineering sub_views, got {}", snap.sub_views.len());

        for expected_vid in ["View_Front", "View_Left", "View_Top", "View_Isometric"] {
            assert!(
                svg_mono.contains(&format!("id=\"{}\"", expected_vid)),
                "missing nested view group {}",
                expected_vid
            );
        }

        // Verify each sub-view has exactly 1 closed outer silhouette curve with 0 open breaks
        for sv in &snap.sub_views {
            let cont = measure_silhouette_continuity(&sv.layers);
            println!(
                "  SUB_VIEW {:<15} | sil={} sharp={} smooth={} | sil_polylines={} open_breaks={}",
                sv.name,
                sv.layers.silhouette.len(),
                sv.layers.sharp.len(),
                sv.layers.smooth.len(),
                cont.sil_polylines,
                cont.open_breaks
            );
            assert_eq!(
                sv.layers.silhouette.len(),
                1,
                "view {} should have 1 merged closed silhouette, got {}",
                sv.name,
                sv.layers.silhouette.len()
            );
            let ring = &sv.layers.silhouette[0];
            assert!(ring.len() >= 4, "view {} silhouette ring too short", sv.name);
            let first = ring.first().unwrap();
            let last = ring.last().unwrap();
            let close_dist = ((first[0] - last[0]).powi(2) + (first[1] - last[1]).powi(2)).sqrt();
            assert!(close_dist < 1e-3, "view {} silhouette ring not closed: dist={}", sv.name, close_dist);
            assert_eq!(cont.open_breaks, 0, "view {} has {} open breaks", sv.name, cont.open_breaks);
        }

        // Verify SVG structure: 4 01_Silhouette groups, each with 1 closed Z path, and 01 before 02
        let sil_groups: Vec<&str> = svg_mono.split("id=\"01_Silhouette\"").skip(1).collect();
        assert_eq!(sil_groups.len(), 4, "expected 4 01_Silhouette groups in SVG, got {}", sil_groups.len());
        for (idx, chunk) in sil_groups.iter().enumerate() {
            let end_g = chunk.find("</g>").expect("unclosed 01_Silhouette group");
            let body = &chunk[..end_g];
            let p_cnt = body.matches("<path ").count();
            let z_cnt = body.matches("Z\"").count();
            assert_eq!(p_cnt, 1, "view #{} 01_Silhouette expected 1 <path>, got {}", idx, p_cnt);
            assert_eq!(z_cnt, 1, "view #{} 01_Silhouette expected 1 closed Z path, got {}", idx, z_cnt);
            let next_sharp = chunk.find("id=\"02_Sharp_Edges\"").expect("missing 02_Sharp_Edges after 01_Silhouette");
            assert!(end_g < next_sharp, "view #{} expected 01_Silhouette before 02_Sharp_Edges", idx);
        }

        assert!(text_cnt >= 20, "expected >= 20 <text> labels in ISO A4 sheet, got {}", text_cnt);
        assert!(svg_mono.contains(">ISO A4</text>"));
        assert!(svg_mono.contains("TITLE / PART"));
        assert!(svg_mono.contains("PROJECTION"));
        assert!(svg_mono.contains("SCALE"));
        assert!(svg_mono.contains("BBOX:"));
        assert!(!svg_mono.contains("data-pcol="));

        let col_strokes = svg_col.matches(" stroke=\"#").count();
        let mono_strokes = svg_mono.matches(" stroke=\"#").count();
        println!(
            "ISO_A4 SHEET OK in {} ms | sub_views={} | <text> count={} | mono_strokes={} | col_strokes={} | bytes={}",
            ms, snap.sub_views.len(), text_cnt, mono_strokes, col_strokes, svg_mono.len()
        );
        if let Ok(out_dir) = std::env::var("PLASTILINE_TEST_OUT") {
            let dir = PathBuf::from(out_dir);
            let _ = fs::create_dir_all(&dir);
            fs::write(dir.join("iso_a4_mono.svg"), &svg_mono).unwrap();
            fs::write(dir.join("iso_a4_color.svg"), &svg_col).unwrap();
        }
    }

    #[test]
    #[ignore]
    fn test_live_isolate_mode_detection() {
        let mut p = crate::plasticity_mcp::PlasticityClient::new();
        let (cam, _, _, _, has_sel, vp_vis) = p.status_frame_info_full().expect("status failed");
        println!("STATUS: has_sel={} vp_vis={} proj={}", has_sel, vp_vis, cam.projection);
        // Force has_sel=false to test Isolate Mode detection directly even if a body is currently selected
        let t0 = std::time::Instant::now();
        let iso = p.detect_isolated_body_ids(&cam, false, vp_vis);
        let ms = t0.elapsed().as_millis();
        println!("DETECT_ISOLATED ({} ms): {:?}", ms, iso);

        let mut opts = HiddenLineOptions::default();
        opts.hidden_enabled = false;
        let t1 = std::time::Instant::now();
        let snap = p.capture_native_hidden_lines(&opts, 1).expect("capture failed");
        let ms1 = t1.elapsed().as_millis();
        println!(
            "CAPTURE ({} ms): mode={} bodies={} sil={} sharp={} smooth={}",
            ms1,
            snap.selection_mode,
            snap.body_count,
            snap.layers.silhouette.len(),
            snap.layers.sharp.len(),
            snap.layers.smooth.len()
        );
        if let Ok(out_dir) = std::env::var("PLASTILINE_TEST_OUT") {
            let dir = PathBuf::from(out_dir);
            let _ = fs::create_dir_all(&dir);
            let svg = build_svg(&snap, &LayerVisibility::default(), 1.0, 1920.0, 1080.0, false);
            fs::write(dir.join("live_isolated.svg"), &svg).unwrap();
        }
    }

    #[test]
    #[ignore]
    fn test_live_color_and_affinity_order() {
        let mut p = crate::plasticity_mcp::PlasticityClient::new();
        let mut opts = HiddenLineOptions::default();
        opts.hidden_enabled = false;
        opts.use_colors = true;
        let t0 = std::time::Instant::now();
        let snap = p
            .capture_native_hidden_lines(&opts, 1)
            .expect("live capture failed");
        let ms = t0.elapsed().as_millis();

        let mut sharp_hist: HashMap<String, usize> = HashMap::new();
        for c in &snap.layers.sharp_colors {
            let k = c.map(|[r, g, b]| format!("#{:02X}{:02X}{:02X}", r, g, b)).unwrap_or_else(|| "NONE".to_string());
            *sharp_hist.entry(k).or_insert(0) += 1;
        }
        let mut smooth_hist: HashMap<String, usize> = HashMap::new();
        for c in &snap.layers.smooth_colors {
            let k = c.map(|[r, g, b]| format!("#{:02X}{:02X}{:02X}", r, g, b)).unwrap_or_else(|| "NONE".to_string());
            *smooth_hist.entry(k).or_insert(0) += 1;
        }

        let vis = LayerVisibility { silhouette: true, sharp: true, smooth: true, hidden: false, ..LayerVisibility::default() };
        let svg_mono = build_svg(&snap, &vis, 1.0, 1920.0, 1080.0, false);
        let svg_col = build_svg(&snap, &vis, 1.0, 1920.0, 1080.0, true);
        let js_mono = build_affinity_js(&snap, &vis, 1.0, 1920.0, 1080.0, None, false);
        let js_col = build_affinity_js(&snap, &vis, 1.0, 1920.0, 1080.0, None, true);

        let pos_sil = svg_mono.find("id=\"01_Silhouette\"").expect("missing 01_Silhouette");
        let pos_sm = svg_mono.find("id=\"03_Smooth_Tangent\"").unwrap_or(usize::MAX);
        let pos_sh = svg_mono.find("id=\"02_Sharp_Edges\"").expect("missing 02_Sharp_Edges");
        assert!(pos_sil < pos_sh, "01_Silhouette must be emitted before 02_Sharp_Edges (bottom layer)");
        if pos_sm != usize::MAX {
            assert!(pos_sil < pos_sm && pos_sm < pos_sh, "expected bottom-to-top order 01 < 03 < 02");
        }
        assert!(svg_mono.contains("id=\"02_Sharp_Edges\" fill=\"none\" stroke=\"#18181B\" stroke-width=\"1.80\""));
        if !snap.layers.smooth.is_empty() {
            assert!(svg_mono.contains("id=\"03_Smooth_Tangent\" fill=\"none\" stroke=\"#18181B\" stroke-width=\"1.80\""));
        }
        assert!(js_mono.contains("['silhouette', 'hidden', 'smooth', 'sharp']"));
        assert!(js_col.contains("['silhouette', 'hidden', 'smooth', 'sharp']"));

        let col_paths_mono = svg_mono.matches(" stroke=\"#").count();
        let col_paths_col = svg_col.matches(" stroke=\"#").count();
        println!(
            "LIVE CAPTURE {} ms | sil={} sharp={} smooth={} | sharp_colors={:?} | smooth_colors={:?} | svg_stroke_attrs mono={} col={}",
            ms,
            snap.layers.silhouette.len(),
            snap.layers.sharp.len(),
            snap.layers.smooth.len(),
            sharp_hist,
            smooth_hist,
            col_paths_mono,
            col_paths_col
        );

        if let Ok(out_dir) = std::env::var("PLASTILINE_TEST_OUT") {
            let dir = PathBuf::from(out_dir);
            let _ = fs::create_dir_all(&dir);
            fs::write(dir.join("live_mono.svg"), &svg_mono).unwrap();
            fs::write(dir.join("live_color.svg"), &svg_col).unwrap();
            fs::write(dir.join("live_affinity_mono.js"), &js_mono).unwrap();
            fs::write(dir.join("live_affinity_color.js"), &js_col).unwrap();
            println!("Wrote verification outputs to {}", dir.display());
        }

        let aff = crate::affinity_mcp::AffinityClient::new();
        println!("AFFINITY_MCP_ONLINE={}", aff.is_mcp_online());
    }

    #[test]
    #[ignore]
    fn test_live_multiview_silhouette_continuity() {
        let mut p = crate::plasticity_mcp::PlasticityClient::new();
        for view in ["front", "top_left", "right", "top_right"] {
            let mut opts = HiddenLineOptions::default();
            opts.view_mode = "multi".to_string();
            opts.selected_views = vec![view.to_string()];
            opts.hidden_enabled = false;
            let t0 = std::time::Instant::now();
            let snap = p
                .capture_native_hidden_lines(&opts, 1)
                .expect(&format!("capture {} failed", view));
            let ms = t0.elapsed().as_millis();
            let rep = measure_silhouette_continuity(&snap.layers);
            let closed_loops = snap.layers.silhouette.iter().filter(|pl| {
                pl.len() >= 4
                    && (pl[0][0] - pl.last().unwrap()[0]).hypot(pl[0][1] - pl.last().unwrap()[1]) < 1e-4
            }).count();
            let svg = build_svg(&snap, &LayerVisibility::default(), 1.0, 1920.0, 1080.0, false);
            let sil_svg_section = svg.split("id=\"01_Silhouette\"").nth(1).unwrap_or("");
            let sil_svg_paths = sil_svg_section.split("</g>").next().unwrap_or("");
            let svg_path_cnt = sil_svg_paths.matches("<path d=\"").count();
            let svg_z_cnt = sil_svg_paths.matches("Z\"/>").count();
            println!(
                "VIEW={:10} | {:5} ms | sil_curves={} (closed={}) | svg_paths={} (Z_closed={}) | OPEN_BREAKS={}",
                view, ms, snap.layers.silhouette.len(), closed_loops, svg_path_cnt, svg_z_cnt, rep.open_breaks,
            );
            assert_eq!(rep.open_breaks, 0, "view {} has open breaks: {:?}", view, rep.break_points);
            assert!(closed_loops >= 1 && closed_loops == snap.layers.silhouette.len(), "view {} outer silhouette must be closed curves", view);
            assert_eq!(svg_z_cnt, svg_path_cnt, "view {} SVG silhouette paths must all end with Z", view);
        }
    }

    #[test]
    fn test_live_plasticity_and_affinity() {
        let mut p = crate::plasticity_mcp::PlasticityClient::new();
        println!("Testing Plasticity ping...");
        let cam = p.ping_and_camera().expect("plasticity ping failed");
        println!("Camera: {:?}", cam);
        println!("Testing Plasticity capture_lineart (current view, 0.05mm smooth precision, read-only preview)...");
        let snap = p.capture_lineart("current", true, true, true, 0.05, 99)
            .expect("capture_lineart failed");
        let b = snap.layers.bounds().expect("lineart bounds empty");
        println!(
            "Captured: {} mode={} bodies={} edges={} polylines={} (sil={}, sharp={}, smooth={}, hid={}) bbox_mm={:?} 2d_span=({:.4}, {:.4})",
            snap.name,
            snap.selection_mode,
            snap.body_count,
            snap.edge_count,
            snap.layers.total_polylines(),
            snap.layers.silhouette.len(),
            snap.layers.sharp.len(),
            snap.layers.smooth.len(),
            snap.layers.hidden.len(),
            snap.bbox_mm,
            b.1 - b.0,
            b.3 - b.2
        );
        assert!(snap.body_count >= 1);
        assert!(snap.layers.total_polylines() >= 4);
        println!("Testing Affinity ping...");
        let mut a = crate::affinity_mcp::AffinityClient::new();
        let ping_res = a.ping();
        println!("Affinity ping result: {:?}", ping_res);
    }

    #[test]
    fn test_live_camera_sync_multi_angles() {
        let mut p = crate::plasticity_mcp::PlasticityClient::new();
        let test_cases: &[(&str, [f64; 3], [f64; 3])] = &[
            ("Snap #10 (front-left-top)", [-0.4018, -0.7645, 0.5040], [0.2345, 0.4461, 0.8637]),
            ("Snap #4 (rotated top)", [0.017429, -0.020772, 0.999632], [-0.642549, 0.765764, 0.027115]),
            ("Snap #5 (bottom-oblique)", [0.178015, -0.292042, -0.939693], [0.489092, -0.802379, 0.342020]),
            ("Back-Right-Top", [0.62, 0.68, 0.39], [-0.262, -0.288, 0.921]),
            ("Back-Right-Bottom", [0.55, 0.72, -0.42], [0.254, 0.333, 0.908]),
            ("Back-Left-Bottom", [-0.71, 0.52, -0.47], [-0.379, 0.278, 0.883]),
            ("Steep Top-Right (82 deg)", [0.11, 0.08, 0.9907], [-0.801, -0.583, 0.136]),
            ("Snap #13 (back-left-top)", [-0.2856, 0.9146, 0.2862], [0.0853, -0.2731, 0.9582]),
        ];
        for &(label, dir, up) in test_cases {
            let t0 = std::time::Instant::now();
            let target = CameraState {
                direction: dir,
                up,
                target: [0.0, 0.0, 0.0],
                height: 0.25,
                projection: "orthographic".to_string(),
            };
            let msg = p.sync_camera("current", &target).expect("sync_camera failed");
            let ms = t0.elapsed().as_millis();
            let actual = p.ping_and_camera().expect("ping after sync failed");
            let d_err = crate::plasticity_mcp::angle_between_deg(actual.direction, dir);
            let u_err = crate::plasticity_mcp::angle_between_deg(actual.up, up);
            println!(
                "{:26} | {:4}ms | dir_err={:5.2}° | up_err={:5.2}° | {}",
                label, ms, d_err, u_err, msg
            );
            assert!(
                d_err < 1.2,
                "{} direction error too high: {:.2}° (got {:?})",
                label, d_err, actual.direction
            );
            assert!(
                u_err < 2.5,
                "{} up-vector error too high: {:.2}° (got {:?})",
                label, u_err, actual.up
            );
        }
    }

    #[test]
    #[ignore]
    fn capture_live_snapshot_and_svg() {
        let mut p = crate::plasticity_mcp::PlasticityClient::new();
        let mut list = load_snapshots();
        let idx = list.len() + 1;
        let snap = p
            .capture_lineart("current", true, true, true, 0.05, idx)
            .expect("live capture failed");
        let vis_no_hidden = LayerVisibility {
            silhouette: true,
            sharp: true,
            smooth: true,
            hidden: false,
            ..LayerVisibility::default()
        };
        let svg_clean = build_svg(&snap, &vis_no_hidden, 1.0, 1600.0, 900.0, false);
        let svg_full = build_svg(&snap, &LayerVisibility::default(), 1.0, 1600.0, 900.0, false);
        let out_clean = PathBuf::from(r"C:\Users\iwang\.gemini\antigravity\scratch\plastiline-rs\screenshots\live_smooth_bezier_v10.svg");
        let out_full = PathBuf::from(r"C:\Users\iwang\.gemini\antigravity\scratch\plastiline-rs\screenshots\live_smooth_bezier_full_v10.svg");
        if let Some(parent) = out_clean.parent() {
            let _ = fs::create_dir_all(parent);
        }
        fs::write(&out_clean, &svg_clean).expect("write clean svg failed");
        fs::write(&out_full, &svg_full).expect("write full svg failed");
        let cubic_count = svg_clean.matches(" C").count();
        println!(
            "Saved smooth Bezier SVGs + prepended {}: mode={} bodies={} edges={} polylines={} cubic_segments={}",
            snap.name,
            snap.selection_mode,
            snap.body_count,
            snap.edge_count,
            snap.layers.total_polylines(),
            cubic_count
        );
        list.insert(0, snap);
        save_snapshots(&list);
    }

    #[test]
    #[ignore]
    fn test_live_native_export_hidden_line() {
        let mut p = crate::plasticity_mcp::PlasticityClient::new();
        let t0 = std::time::Instant::now();
        let snap = p
            .capture_lineart_native("current", 999)
            .expect("capture_lineart_native failed");
        let ms = t0.elapsed().as_millis();
        let raw_len = snap.raw_native_svg.as_ref().map(|s| s.len()).unwrap_or(0);
        println!(
            "NATIVE EXPORT OK in {}ms: {} mode={} bodies={} raw_svg={}B polylines={} (sil={}, sharp={}, smooth={}, hid={}) bbox={:?}",
            ms,
            snap.name,
            snap.selection_mode,
            snap.body_count,
            raw_len,
            snap.layers.total_polylines(),
            snap.layers.silhouette.len(),
            snap.layers.sharp.len(),
            snap.layers.smooth.len(),
            snap.layers.hidden.len(),
            snap.bbox_mm
        );
        assert!(raw_len > 200, "raw_native_svg too small");
        assert!(snap.layers.total_polylines() > 10, "parsed polylines too few");
        let out_svg = PathBuf::from(r"C:\Users\iwang\.gemini\antigravity\scratch\plastiline-rs\screenshots\live_native_hlr_v11.svg");
        let vis_no_hid = LayerVisibility { silhouette: true, sharp: true, smooth: true, hidden: false, ..LayerVisibility::default() };
        let styled = build_svg(&snap, &vis_no_hid, 1.0, 1600.0, 900.0, false);
        fs::write(&out_svg, &styled).expect("write native svg failed");
        println!("Wrote styled native SVG ({} B) -> {:?}", styled.len(), out_svg);
    }

    #[test]
    #[ignore]
    fn test_native_parasolid_hlr_live() {
        let mut p = crate::plasticity_mcp::PlasticityClient::new();
        let mut opts = HiddenLineOptions::default();
        opts.hidden_enabled = false;
        let t0 = std::time::Instant::now();
        let mut list = load_snapshots();
        let next_idx = list.len() + 1;
        let snap = p
            .capture_native_hidden_lines(&opts, next_idx)
            .expect("capture_native_hidden_lines failed");
        let ms = t0.elapsed().as_millis();
        let raw_svg = snap.raw_native_svg.as_ref().expect("missing raw_native_svg");
        let arc_cnt = raw_svg.matches(" A").count();
        let cubic_cnt = raw_svg.matches(" C").count();
        let line_cnt = raw_svg.matches(" L").count();
        println!(
            "NATIVE PARASOLID HLR OK in {}ms: {} mode={} bodies={} edges={} svg={}B (arcs={} cubics={} lines={}) preview_pls={} (sil={}, sharp={}, smooth={}, hid={}) bbox={:?}",
            ms,
            snap.name,
            snap.selection_mode,
            snap.body_count,
            snap.edge_count,
            raw_svg.len(),
            arc_cnt,
            cubic_cnt,
            line_cnt,
            snap.layers.total_polylines(),
            snap.layers.silhouette.len(),
            snap.layers.sharp.len(),
            snap.layers.smooth.len(),
            snap.layers.hidden.len(),
            snap.bbox_mm
        );
        assert!(raw_svg.contains("<!-- PLASTILINE_NATIVE_HLR -->"));
        assert!(snap.body_count > 0);
        let out_svg = PathBuf::from(r"C:\Users\iwang\.gemini\antigravity\scratch\plastiline-rs\screenshots\native_hlr_v13.svg");
        fs::write(&out_svg, raw_svg).expect("write native_hlr_v13.svg failed");
        list.insert(0, snap);
        save_snapshots(&list);
    }

    #[test]
    #[ignore]
    fn test_iso_ansi_sheet_live() {
        let mut p = crate::plasticity_mcp::PlasticityClient::new();
        let opts = HiddenLineOptions::default();
        let t0 = std::time::Instant::now();
        let mut list = load_snapshots();
        let next_idx = list.len() + 1;
        let snap = p
            .capture_engineering_sheet(&opts, "ISO_A3", next_idx)
            .expect("capture_engineering_sheet failed");
        let ms = t0.elapsed().as_millis();
        let raw_svg = snap.raw_native_svg.as_ref().expect("missing sheet svg");
        println!(
            "ISO_A3 SHEET OK in {}ms: {} bodies={} edges={} svg={}B bbox={:?}",
            ms, snap.name, snap.body_count, snap.edge_count, raw_svg.len(), snap.bbox_mm
        );
        assert!(raw_svg.contains("00_Sheet_Frame"));
        assert!(raw_svg.contains("ISO A3"));
        let out_svg = PathBuf::from(r"C:\Users\iwang\.gemini\antigravity\scratch\plastiline-rs\screenshots\iso_a3_sheet_v14.svg");
        fs::write(&out_svg, raw_svg).expect("write iso_a3_sheet_v14.svg failed");
        list.insert(0, snap);
        save_snapshots(&list);
    }

    #[test]
    #[ignore]
    fn test_multi_view_9_grid_live() {
        let mut p = crate::plasticity_mcp::PlasticityClient::new();
        let mut opts = HiddenLineOptions::default();
        opts.view_mode = "multi".to_string();
        opts.selected_views = vec![
            "top_left".into(), "top".into(), "top_right".into(),
            "left".into(), "front".into(), "right".into(),
            "bottom_left".into(), "bottom".into(), "bottom_right".into(),
        ];
        let t0 = std::time::Instant::now();
        let mut list = load_snapshots();
        let next_idx = list.len() + 1;
        let snap = p
            .capture_native_hidden_lines(&opts, next_idx)
            .expect("9-view multi capture failed");
        let ms = t0.elapsed().as_millis();
        let raw_svg = snap.raw_native_svg.as_ref().expect("missing 9-view svg");
        println!(
            "9-VIEW GRID OK in {}ms: {} bodies={} edges={} svg={}B preview_pls={}",
            ms, snap.name, snap.body_count, snap.edge_count, raw_svg.len(), snap.layers.total_polylines()
        );
        assert!(snap.edge_count > 10);
        let out_svg = PathBuf::from(r"C:\Users\iwang\.gemini\antigravity\scratch\plastiline-rs\screenshots\multi_9view_v15.svg");
        fs::write(&out_svg, raw_svg).expect("write multi_9view_v15.svg failed");
        list.insert(0, snap);
        save_snapshots(&list);
    }

    #[test]
    #[ignore]
    fn test_shaded_background_live() {
        let mut p = crate::plasticity_mcp::PlasticityClient::new();
        let mut opts = HiddenLineOptions::default();
        opts.shaded_enabled = true;
        opts.pixel_scale = 2.0;
        let t0 = std::time::Instant::now();
        let mut list = load_snapshots();
        let next_idx = list.len() + 1;
        let snap = p
            .capture_native_hidden_lines(&opts, next_idx)
            .expect("shaded background capture failed");
        let ms = t0.elapsed().as_millis();
        let raw_svg = snap.raw_native_svg.as_ref().expect("missing shaded svg");
        println!(
            "SHADED BG OK in {}ms: {} overlays={} svg={}B edges={}",
            ms, snap.name, snap.shaded_overlays.len(), raw_svg.len(), snap.edge_count
        );
        assert!(!snap.shaded_overlays.is_empty(), "expected at least 1 shaded overlay");
        assert!(raw_svg.contains("00_Shaded_Background"));
        let out_svg = PathBuf::from(r"C:\Users\iwang\.gemini\antigravity\scratch\plastiline-rs\screenshots\shaded_bg_v17.svg");
        fs::write(&out_svg, raw_svg).expect("write shaded_bg_v17.svg failed");
        list.insert(0, snap);
        save_snapshots(&list);
    }

    #[test]
    #[ignore]
    fn test_diagnose_shaded_alignment() {
        let mut p = crate::plasticity_mcp::PlasticityClient::new();
        let mut opts = HiddenLineOptions::default();
        opts.shaded_enabled = true;
        opts.pixel_scale = 2.0;
        let snap = p
            .capture_native_hidden_lines(&opts, 0)
            .expect("shaded capture failed");
        println!("CAM: dir={:?} up={:?} target={:?} proj={}", snap.camera.direction, snap.camera.up, snap.camera.target, snap.camera.projection);
        println!("LAYERS BOUNDS: {:?}", snap.layers.bounds());
        println!("OVERLAYS: {}", snap.shaded_overlays.len());
        for (i, ov) in snap.shaded_overlays.iter().enumerate() {
            println!("  OV[{}]: bounds={:?} b64_len={}", i, ov.bounds, ov.png_b64.len());
        }
        if let Ok(out_dir) = std::env::var("PLASTILINE_TEST_OUT") {
            let dir = PathBuf::from(out_dir);
            let _ = fs::create_dir_all(&dir);
            if let Some(ref raw) = snap.raw_native_svg {
                fs::write(dir.join("shaded_raw.svg"), raw).unwrap();
            }
            let mapped = map_to_canvas(&snap.layers, 1000.0, 700.0, 8.0);
            let json_out = serde_json::json!({
                "layers_bounds": snap.layers.bounds(),
                "overlays": snap.shaded_overlays,
                "silhouette": mapped.silhouette,
                "sharp": mapped.sharp.iter().take(400).collect::<Vec<_>>(),
            });
            fs::write(dir.join("shaded_diag.json"), serde_json::to_string(&json_out).unwrap()).unwrap();
        }
    }
}
