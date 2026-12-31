use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;

pub type Pt2 = [f64; 2];
pub type Seg2 = [f64; 4];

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

impl Default for HiddenLineOptions {
    fn default() -> Self {
        Self {
            view_mode: "current".to_string(),
            selected_views: Vec::new(),
            visible_stroke: 0.5,
            silhouette_stroke: 0.5,
            smooth_stroke: 0.25,
            use_colors: true,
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
    pub layers: LineLayers,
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
    }
}

pub struct LayerVisibility {
    pub silhouette: bool,
    pub sharp: bool,
    pub smooth: bool,
    pub hidden: bool,
}

impl Default for LayerVisibility {
    fn default() -> Self {
        Self {
            silhouette: true,
            sharp: true,
            smooth: true,
            hidden: true,
        }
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
    }
}

/// Convert a canvas-space polyline into a silky-smooth SVG path string (`M ... L ... C ... Z`).
/// - Sharp corners (turning angle > 20°) stay crisp straight `L` segments.
/// - Smooth curved runs (circles, ellipses, spheres, fillets) are fitted with clamped Catmull-Rom
///   cubic Bézier `C` segments, with seamless C1 closure on closed loops.
fn polyline_to_smooth_svg_path(pts: &[Pt2]) -> String {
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

pub fn build_svg(
    snap: &LineArtSnapshot,
    vis: &LayerVisibility,
    weight_scale: f64,
    width: f64,
    height: f64,
) -> String {
    if let Some(ref raw) = snap.raw_native_svg {
        if raw.contains("<!-- PLASTILINE_NATIVE_HLR -->") {
            return raw.clone();
        }
        return crate::plasticity_native_svg::build_styled_native_svg(raw, vis, weight_scale);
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

    let specs = [
        ("04_Hidden_Dashed", &mapped.hidden, vis.hidden, "#9CA3AF", 1.1 * weight_scale, Some("6 5"), 0.75),
        ("03_Smooth_Tangent", &mapped.smooth, vis.smooth, "#6B7280", 1.0 * weight_scale, None, 0.85),
        ("02_Sharp_Edges", &mapped.sharp, vis.sharp, "#18181B", 1.8 * weight_scale, None, 1.0),
        ("01_Silhouette", &mapped.silhouette, vis.silhouette, "#09090B", 3.0 * weight_scale, None, 1.0),
    ];

    for (name, pls, enabled, color, w, dash, op) in specs {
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
        s.push_str(&format!(
            "  <g id=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"{}{}>\n",
            name, color, w, dash_attr, op_attr
        ));
        for pl in pls {
            let d = polyline_to_smooth_svg_path(pl);
            if !d.is_empty() {
                s.push_str(&format!("    <path d=\"{}\"/>\n", d));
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
) -> String {
    if snaps.len() == 1 {
        return build_svg(&snaps[0], vis, weight_scale, width, height);
    }
    let n = snaps.len();
    let cols = if n <= 1 { 1 } else if n <= 4 { 2 } else { 3 };
    let rows = (n + cols - 1) / cols;
    let margin = (width.min(height) * 0.055).max(48.0);
    let cell_w = ((width - margin * (cols as f64 + 1.0)) / cols as f64).max(80.0);
    let cell_h = ((height - margin * (rows as f64 + 1.0)) / rows as f64).max(80.0);

    let mut max_span_x = 1e-6_f64;
    let mut max_span_y = 1e-6_f64;
    let mut boxes = Vec::with_capacity(n);
    for snap in snaps {
        if let Some((bx0, bx1, by0, by1)) = snap.layers.bounds() {
            max_span_x = max_span_x.max(bx1 - bx0);
            max_span_y = max_span_y.max(by1 - by0);
            boxes.push((bx0, bx1, by0, by1));
        } else {
            boxes.push((0.0, 0.0, 0.0, 0.0));
        }
    }
    let scale = (cell_w / max_span_x).min(cell_h / max_span_y) * 0.90;

    let mut s = String::new();
    s.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" width=\"{}\" height=\"{}\">\n",
        width, height, width, height
    ));
    s.push_str(&format!(
        "  <rect id=\"Canvas_Background\" x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"#FFFFFF\"/>\n",
        width, height
    ));

    for (idx, (snap, (bx0, bx1, by0, by1))) in snaps.iter().zip(boxes.iter()).enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let cx = margin + col as f64 * (cell_w + margin) + cell_w * 0.5;
        let cy = margin + row as f64 * (cell_h + margin) + cell_h * 0.5;
        let mx = (bx0 + bx1) * 0.5;
        let my = (by0 + by1) * 0.5;
        let safe_id = format!("View_{}_{}", idx + 1, snap.view_mode);
        s.push_str(&format!("  <g id=\"{}\">\n", safe_id));

        let specs = [
            ("04_Hidden_Dashed", &snap.layers.hidden, vis.hidden, "#9CA3AF", 1.1 * weight_scale, Some("6 5"), 0.75),
            ("03_Smooth_Tangent", &snap.layers.smooth, vis.smooth, "#6B7280", 1.0 * weight_scale, None, 0.85),
            ("02_Sharp_Edges", &snap.layers.sharp, vis.sharp, "#18181B", 1.8 * weight_scale, None, 1.0),
            ("01_Silhouette", &snap.layers.silhouette, vis.silhouette, "#09090B", 3.0 * weight_scale, None, 1.0),
        ];

        for (name, pls, enabled, color, w, dash, op) in specs {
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
            s.push_str(&format!(
                "    <g id=\"{}_{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"{}{}>\n",
                safe_id, name, color, w, dash_attr, op_attr
            ));
            for pl in pls {
                let mapped_pts: Vec<Pt2> = pl
                    .iter()
                    .map(|p| [cx + (p[0] - mx) * scale, cy - (p[1] - my) * scale])
                    .collect();
                let d = polyline_to_smooth_svg_path(&mapped_pts);
                if !d.is_empty() {
                    s.push_str(&format!("      <path d=\"{}\"/>\n", d));
                }
            }
            s.push_str("    </g>\n");
        }
        s.push_str("  </g>\n");
    }

    s.push_str("</svg>\n");
    s
}

pub fn build_affinity_js(
    snap: &LineArtSnapshot,
    vis: &LayerVisibility,
    weight_scale: f64,
    target_w: f64,
    target_h: f64,
    doc_uuid: Option<&str>,
) -> String {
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
        snap.sub_views
            .iter()
            .map(|sv| {
                serde_json::json!({
                    "viewName": sv.name,
                    "layers": {
                        "hidden": { "name": "04_Hidden_Dashed", "rgba": [156, 163, 175, 255], "weight": 1.15 * weight_scale, "dash": [6, 5], "polylines": map_pls(&sv.layers.hidden, vis.hidden) },
                        "smooth": { "name": "03_Smooth_Tangent", "rgba": [107, 114, 128, 255], "weight": 1.0 * weight_scale, "dash": serde_json::Value::Null, "polylines": map_pls(&sv.layers.smooth, vis.smooth) },
                        "sharp": { "name": "02_Sharp_Edges", "rgba": [24, 24, 27, 255], "weight": 1.8 * weight_scale, "dash": serde_json::Value::Null, "polylines": map_pls(&sv.layers.sharp, vis.sharp) },
                        "silhouette": { "name": "01_Silhouette", "rgba": [9, 9, 11, 255], "weight": 3.0 * weight_scale, "dash": serde_json::Value::Null, "polylines": map_pls(&sv.layers.silhouette, vis.silhouette) }
                    }
                })
            })
            .collect()
    } else {
        let mapped = map_to_canvas(&snap.layers, target_w, target_h, margin);
        vec![serde_json::json!({
            "viewName": "",
            "layers": {
                "hidden": { "name": "04_Hidden_Dashed", "rgba": [156, 163, 175, 255], "weight": 1.15 * weight_scale, "dash": [6, 5], "polylines": if vis.hidden { &mapped.hidden } else { &empty } },
                "smooth": { "name": "03_Smooth_Tangent", "rgba": [107, 114, 128, 255], "weight": 1.0 * weight_scale, "dash": serde_json::Value::Null, "polylines": if vis.smooth { &mapped.smooth } else { &empty } },
                "sharp": { "name": "02_Sharp_Edges", "rgba": [24, 24, 27, 255], "weight": 1.8 * weight_scale, "dash": serde_json::Value::Null, "polylines": if vis.sharp { &mapped.sharp } else { &empty } },
                "silhouette": { "name": "01_Silhouette", "rgba": [9, 9, 11, 255], "weight": 3.0 * weight_scale, "dash": serde_json::Value::Null, "polylines": if vis.silhouette { &mapped.silhouette } else { &empty } }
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
  const [r, g, b, a] = spec.rgba;
  const strokeFill = FillDescriptor.createSolid(RGBA8(r, g, b, a), BlendMode.Normal);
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

  const chunkSize = spec.polylines.length > 350 ? Math.ceil(spec.polylines.length / 60) : 1;
  const builder = AddChildNodesCommandBuilder.create();
  let nodeCount = 0;
  for (let start = 0; start < spec.polylines.length; start += chunkSize) {{
    const poly = PolyCurve.create();
    const end = Math.min(spec.polylines.length, start + chunkSize);
    let addedAny = false;
    for (let j = start; j < end; j++) {{
      const pl = spec.polylines[j];
      if (!pl || pl.length < 2) continue;
      const cb = CurveBuilder.create().beginXY(pl[0][0], pl[0][1]);
      for (let i = 1; i < pl.length; i++) cb.lineToXY(pl[i][0], pl[i][1]);
      poly.addCurve(cb.createCurve());
      addedAny = true;
    }}
    if (addedAny) {{
      builder.addPolyCurveNode(PolyCurveNodeDefinition.create(poly, null, strokeFill, lineStyle, null));
      nodeCount++;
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

const dpiScale = Math.max(1.0, (doc.widthPixels || CANVAS_W) / 1200);
const topLevelNodes = [];
for (const vw of VIEWS) {{
  const layerGroups = [];
  for (const key of ['hidden', 'smooth', 'sharp', 'silhouette']) {{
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
) -> String {
    if snaps.len() == 1 {
        return build_affinity_js(&snaps[0], vis, weight_scale, target_w, target_h, doc_uuid);
    }
    let n = snaps.len();
    let cols = if n <= 1 { 1 } else if n <= 4 { 2 } else { 3 };
    let rows = (n + cols - 1) / cols;
    let margin = (target_w.min(target_h) * 0.05).max(48.0);
    let cell_w = ((target_w - margin * (cols as f64 + 1.0)) / cols as f64).max(80.0);
    let cell_h = ((target_h - margin * (rows as f64 + 1.0)) / rows as f64).max(80.0);

    // Compute unified world scale across all selected snapshots so multi-angle views match scale
    let mut max_span_x = 1e-6_f64;
    let mut max_span_y = 1e-6_f64;
    let mut boxes = Vec::with_capacity(n);
    for s in snaps {
        if let Some((bx0, bx1, by0, by1)) = s.layers.bounds() {
            max_span_x = max_span_x.max(bx1 - bx0);
            max_span_y = max_span_y.max(by1 - by0);
            boxes.push((bx0, bx1, by0, by1));
        } else {
            boxes.push((0.0, 0.0, 0.0, 0.0));
        }
    }
    let scale = (cell_w / max_span_x).min(cell_h / max_span_y) * 0.90;

    let mut items_json = Vec::with_capacity(n);
    for (idx, (snap, (bx0, bx1, by0, by1))) in snaps.iter().zip(boxes.iter()).enumerate() {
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

        items_json.push(serde_json::json!({
            "groupName": format!("Plasticity_{}", snap.name.replace('"', "").replace('\'', "")),
            "layers": {
                "hidden": { "name": "04_Hidden_Dashed", "rgba": [156,163,175,255], "weight": 1.15 * weight_scale, "dash": [6,5], "polylines": map_group(&snap.layers.hidden, vis.hidden) },
                "smooth": { "name": "03_Smooth_Tangent", "rgba": [107,114,128,255], "weight": 1.0 * weight_scale, "dash": serde_json::Value::Null, "polylines": map_group(&snap.layers.smooth, vis.smooth) },
                "sharp": { "name": "02_Sharp_Edges", "rgba": [24,24,27,255], "weight": 1.8 * weight_scale, "dash": serde_json::Value::Null, "polylines": map_group(&snap.layers.sharp, vis.sharp) },
                "silhouette": { "name": "01_Silhouette", "rgba": [9,9,11,255], "weight": 3.0 * weight_scale, "dash": serde_json::Value::Null, "polylines": map_group(&snap.layers.silhouette, vis.silhouette) }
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

const dpiScale = Math.max(1.0, (doc.widthPixels || CANVAS_W) / 1200);
const viewGroups = [];

for (const item of ITEMS) {{
  const created = [];
  for (const key of ['hidden', 'smooth', 'sharp', 'silhouette']) {{
    const spec = item.layers[key];
    if (!spec.polylines || spec.polylines.length === 0) continue;
    const [r, g, b, a] = spec.rgba;
    const strokeFill = FillDescriptor.createSolid(RGBA8(r, g, b, a), BlendMode.Normal);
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
    const chunkSize = spec.polylines.length > 350 ? Math.ceil(spec.polylines.length / 60) : 1;
    const builder = AddChildNodesCommandBuilder.create();
    let nodeCount = 0;
    for (let start = 0; start < spec.polylines.length; start += chunkSize) {{
      const poly = PolyCurve.create();
      const end = Math.min(spec.polylines.length, start + chunkSize);
      let addedAny = false;
      for (let j = start; j < end; j++) {{
        const pl = spec.polylines[j];
        if (!pl || pl.length < 2) continue;
        const cb = CurveBuilder.create().beginXY(pl[0][0], pl[0][1]);
        for (let i = 1; i < pl.length; i++) cb.lineToXY(pl[i][0], pl[i][1]);
        poly.addCurve(cb.createCurve());
        addedAny = true;
      }}
      if (addedAny) {{
        builder.addPolyCurveNode(PolyCurveNodeDefinition.create(poly, null, strokeFill, lineStyle, null));
        nodeCount++;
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
    fs::read_to_string(&p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_snapshots(list: &[LineArtSnapshot]) {
    let p = storage_path();
    if let Ok(s) = serde_json::to_string_pretty(list) {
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
            layers,
        };
        let vis = LayerVisibility::default();
        let svg = build_svg(&snap, &vis, 1.0, 1600.0, 900.0);
        assert!(svg.contains("01_Silhouette"));
        assert!(svg.contains("04_Hidden_Dashed"));
        let js = build_affinity_js(&snap, &vis, 1.0, 2480.0, 3508.0, None);
        assert!(js.contains("PolyCurveNodeDefinition"));
        assert!(js.contains("01_Silhouette"));

        let batch_js = build_affinity_batch_js(&[snap.clone(), snap.clone()], &vis, 1.0, 2480.0, 3508.0, None);
        assert!(batch_js.contains("Plasticity_Batch_LineArt"));
        assert!(batch_js.contains("BATCH_IMPORTED_OK"));

        let batch_svg = build_svg_batch(&[snap.clone(), snap], &vis, 1.0, 1920.0, 1080.0);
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

        let vis_no_hid = LayerVisibility { silhouette: true, sharp: true, smooth: true, hidden: false };
        let styled = crate::plasticity_native_svg::build_styled_native_svg(sample_native, &vis_no_hid, 2.0);
        assert!(styled.contains("A 50 50 0 0 1 250 150"), "native A arc must be preserved losslessly");
        assert!(!styled.contains("Edge-Hidden-NotSmooth"), "disabled hidden layer should be omitted");
        assert!(styled.contains("stroke-width=\"2.00\""), "stroke-width should scale by weight_scale");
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
        };
        let svg_clean = build_svg(&snap, &vis_no_hidden, 1.0, 1600.0, 900.0);
        let svg_full = build_svg(&snap, &LayerVisibility::default(), 1.0, 1600.0, 900.0);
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
        let vis_no_hid = LayerVisibility { silhouette: true, sharp: true, smooth: true, hidden: false };
        let styled = build_svg(&snap, &vis_no_hid, 1.0, 1600.0, 900.0);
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
}
