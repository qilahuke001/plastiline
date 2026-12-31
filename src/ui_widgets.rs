use eframe::egui::{self, Color32, FontId, Pos2, Rect, Rounding, Sense, Stroke, Vec2};

pub const BG_WELL: Color32 = Color32::from_rgb(14, 15, 18);
pub const BG_PILL_ACTIVE: Color32 = Color32::from_rgb(46, 50, 60);
pub const BG_PILL_HOVER: Color32 = Color32::from_rgb(31, 34, 42);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(38, 41, 48);
pub const BORDER_ACTIVE: Color32 = Color32::from_rgb(76, 82, 96);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(236, 238, 244);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(138, 144, 158);
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(245, 158, 11);
pub const ACCENT_PURPLE: Color32 = Color32::from_rgb(168, 85, 247);
pub const ACCENT_RED: Color32 = Color32::from_rgb(248, 113, 113);

#[derive(Clone, Copy, Debug)]
pub enum IconKind {
    AppLogo,
    Refresh,
    Pin,
    WinMin,
    WinMax,
    WinClose,
    Gallery,
    CheckSquare,
    Trash,
    Eye,
    Sun,
    Moon,
    FitReset,
    Cube3d,
    Layers,
    LineWeight,
    CurveNodes,
    CameraSync,
    Shutter,
    AffinityPrism,
    ExportSvg,
    Ruler,
    CloseSmall,
}

#[derive(Clone, Copy, Debug)]
pub enum LayerSwatch {
    Silhouette,
    Sharp,
    Smooth,
    Hidden,
}

/// Crisp DPI-independent vector icons painted directly on egui::Painter (zero missing font glyphs).
pub fn paint_icon(painter: &egui::Painter, c: Pos2, size: f32, kind: IconKind, color: Color32) {
    let r = size * 0.5;
    let s1 = Stroke::new((size * 0.105).clamp(1.15, 1.8), color);
    let s_thin = Stroke::new((size * 0.085).clamp(1.0, 1.4), color);
    let p = |dx: f32, dy: f32| Pos2::new(c.x + dx * r, c.y + dy * r);

    match kind {
        IconKind::AppLogo => {
            // Isometric 3D wireframe cube with amber/purple highlight
            let top = p(0.0, -0.92);
            let tr = p(0.84, -0.44);
            let br = p(0.84, 0.44);
            let bot = p(0.0, 0.92);
            let bl = p(-0.84, 0.44);
            let tl = p(-0.84, -0.44);
            let mid = p(0.0, 0.0);
            let s_amb = Stroke::new(1.5_f32, ACCENT_AMBER);
            let s_pur = Stroke::new(1.5_f32, ACCENT_PURPLE);
            let s_wh = Stroke::new(1.3_f32, TEXT_PRIMARY);
            painter.line_segment([top, tl], s_amb);
            painter.line_segment([tl, bl], s_amb);
            painter.line_segment([bl, bot], s_amb);
            painter.line_segment([top, tr], s_pur);
            painter.line_segment([tr, br], s_pur);
            painter.line_segment([br, bot], s_pur);
            painter.line_segment([tl, mid], s_wh);
            painter.line_segment([tr, mid], s_wh);
            painter.line_segment([mid, bot], s_wh);
        }
        IconKind::Refresh => {
            // Open circular arrow
            let segs = 14;
            let a0 = -2.35_f32;
            let a1 = 2.15_f32;
            let rad = r * 0.78;
            let mut pts = Vec::with_capacity(segs + 1);
            for i in 0..=segs {
                let a = a0 + (a1 - a0) * (i as f32 / segs as f32);
                pts.push(Pos2::new(c.x + a.cos() * rad, c.y + a.sin() * rad));
            }
            painter.add(egui::Shape::line(pts, s1));
            // Arrowhead at top-left end
            let tip = Pos2::new(c.x + a0.cos() * rad, c.y + a0.sin() * rad);
            painter.line_segment([tip, tip + Vec2::new(r * 0.48, -r * 0.06)], s1);
            painter.line_segment([tip, tip + Vec2::new(r * 0.08, r * 0.46)], s1);
        }
        IconKind::Pin => {
            // Tilted pushpin
            painter.line_segment([p(-0.15, -0.78), p(0.75, 0.12)], s1);
            painter.line_segment([p(-0.52, -0.05), p(0.05, 0.52)], s1);
            painter.line_segment([p(-0.02, -0.62), p(-0.40, -0.02)], s1);
            painter.line_segment([p(0.60, 0.02), p(0.02, 0.40)], s1);
            painter.line_segment([p(-0.24, 0.24), p(-0.78, 0.78)], s1);
        }
        IconKind::WinMin => {
            painter.line_segment([p(-0.70, 0.05), p(0.70, 0.05)], s1);
        }
        IconKind::WinMax => {
            let rect = Rect::from_center_size(c, Vec2::splat(size * 0.68));
            painter.rect_stroke(rect, Rounding::same(1.5), s1);
        }
        IconKind::WinClose => {
            painter.line_segment([p(-0.62, -0.62), p(0.62, 0.62)], s1);
            painter.line_segment([p(0.62, -0.62), p(-0.62, 0.62)], s1);
        }
        IconKind::CloseSmall => {
            painter.line_segment([p(-0.54, -0.54), p(0.54, 0.54)], s1);
            painter.line_segment([p(0.54, -0.54), p(-0.54, 0.54)], s1);
        }
        IconKind::Gallery => {
            let front = Rect::from_min_max(p(-0.78, -0.42), p(0.52, 0.76));
            painter.rect_stroke(front, Rounding::same(2.0), s1);
            // Back stacked card top/right rim
            painter.line_segment([p(-0.42, -0.76), p(0.80, -0.76)], s_thin);
            painter.line_segment([p(0.80, -0.76), p(0.80, 0.42)], s_thin);
            // Tiny mountain/line glyph inside
            painter.line_segment([p(-0.52, 0.45), p(-0.14, 0.04)], s_thin);
            painter.line_segment([p(-0.14, 0.04), p(0.18, 0.36)], s_thin);
        }
        IconKind::CheckSquare => {
            let rect = Rect::from_center_size(c, Vec2::splat(size * 0.80));
            painter.rect_stroke(rect, Rounding::same(2.2), s1);
            painter.line_segment([p(-0.42, 0.04), p(-0.10, 0.36)], s1);
            painter.line_segment([p(-0.10, 0.36), p(0.45, -0.34)], s1);
        }
        IconKind::Trash => {
            painter.line_segment([p(-0.74, -0.48), p(0.74, -0.48)], s1);
            painter.line_segment([p(-0.30, -0.76), p(0.30, -0.76)], s1);
            painter.line_segment([p(-0.30, -0.76), p(-0.30, -0.48)], s1);
            painter.line_segment([p(0.30, -0.76), p(0.30, -0.48)], s1);
            painter.line_segment([p(-0.54, -0.48), p(-0.46, 0.76)], s1);
            painter.line_segment([p(0.54, -0.48), p(0.46, 0.76)], s1);
            painter.line_segment([p(-0.46, 0.76), p(0.46, 0.76)], s1);
            painter.line_segment([p(-0.16, -0.18), p(-0.14, 0.46)], s_thin);
            painter.line_segment([p(0.16, -0.18), p(0.14, 0.46)], s_thin);
        }
        IconKind::Eye => {
            let mut top = Vec::with_capacity(9);
            let mut bot = Vec::with_capacity(9);
            for i in 0..=8 {
                let t = -1.0 + 2.0 * (i as f32 / 8.0);
                let y = (1.0 - t * t) * 0.56;
                top.push(p(t * 0.88, -y));
                bot.push(p(t * 0.88, y));
            }
            painter.add(egui::Shape::line(top, s1));
            painter.add(egui::Shape::line(bot, s1));
            painter.circle_stroke(c, r * 0.28, s1);
        }
        IconKind::Sun => {
            painter.circle_stroke(c, r * 0.38, s1);
            for i in 0..8 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_4;
                let p0 = Pos2::new(c.x + a.cos() * r * 0.62, c.y + a.sin() * r * 0.62);
                let p1 = Pos2::new(c.x + a.cos() * r * 0.88, c.y + a.sin() * r * 0.88);
                painter.line_segment([p0, p1], s_thin);
            }
        }
        IconKind::Moon => {
            let segs = 14;
            let mut outer = Vec::with_capacity(segs + 1);
            for i in 0..=segs {
                let a = -0.9 + 4.3 * (i as f32 / segs as f32);
                outer.push(Pos2::new(c.x + a.cos() * r * 0.72, c.y + a.sin() * r * 0.72));
            }
            painter.add(egui::Shape::line(outer, s1));
            let mut inner = Vec::with_capacity(segs + 1);
            for i in 0..=segs {
                let a = 1.65 + 1.85 * (i as f32 / segs as f32);
                inner.push(Pos2::new(
                    c.x + r * 0.28 + a.cos() * r * 0.58,
                    c.y - r * 0.22 + a.sin() * r * 0.58,
                ));
            }
            painter.add(egui::Shape::line(inner, s1));
        }
        IconKind::FitReset => {
            // 4 corner viewfinder brackets
            let d = 0.78;
            let k = 0.36;
            painter.line_segment([p(-d, -d + k), p(-d, -d)], s1);
            painter.line_segment([p(-d, -d), p(-d + k, -d)], s1);
            painter.line_segment([p(d - k, -d), p(d, -d)], s1);
            painter.line_segment([p(d, -d), p(d, -d + k)], s1);
            painter.line_segment([p(-d, d - k), p(-d, d)], s1);
            painter.line_segment([p(-d, d), p(-d + k, d)], s1);
            painter.line_segment([p(d - k, d), p(d, d)], s1);
            painter.line_segment([p(d, d), p(d, d - k)], s1);
        }
        IconKind::Cube3d => {
            let top = p(0.0, -0.86);
            let tr = p(0.76, -0.42);
            let br = p(0.76, 0.42);
            let bot = p(0.0, 0.86);
            let bl = p(-0.76, 0.42);
            let tl = p(-0.76, -0.42);
            let mid = p(0.0, 0.0);
            painter.add(egui::Shape::closed_line(vec![top, tr, br, bot, bl, tl], s1));
            painter.line_segment([tl, mid], s_thin);
            painter.line_segment([tr, mid], s_thin);
            painter.line_segment([mid, bot], s_thin);
        }
        IconKind::Layers => {
            // Stacked isometric planes
            let d1 = vec![p(0.0, -0.78), p(0.84, -0.32), p(0.0, 0.14), p(-0.84, -0.32)];
            painter.add(egui::Shape::closed_line(d1, s1));
            painter.line_segment([p(-0.84, 0.10), p(0.0, 0.56)], s_thin);
            painter.line_segment([p(0.0, 0.56), p(0.84, 0.10)], s_thin);
            painter.line_segment([p(-0.84, 0.46), p(0.0, 0.90)], s_thin);
            painter.line_segment([p(0.0, 0.90), p(0.84, 0.46)], s_thin);
        }
        IconKind::LineWeight => {
            painter.line_segment([p(-0.82, -0.58), p(0.82, -0.58)], Stroke::new(1.0_f32, color));
            painter.line_segment([p(-0.82, 0.0), p(0.82, 0.0)], Stroke::new(1.8_f32, color));
            painter.line_segment([p(-0.82, 0.58), p(0.82, 0.58)], Stroke::new(2.8_f32, color));
        }
        IconKind::CurveNodes => {
            // Smooth S-curve with node squares at ends
            let mut pts = Vec::with_capacity(11);
            for i in 0..=10 {
                let t = i as f32 / 10.0;
                let x = -0.74 + 1.48 * t;
                let y = -(t * std::f32::consts::PI - std::f32::consts::FRAC_PI_2).sin() * 0.45;
                pts.push(p(x, y));
            }
            painter.add(egui::Shape::line(pts, s1));
            painter.circle_filled(p(-0.74, 0.45), r * 0.22, color);
            painter.circle_filled(p(0.74, -0.45), r * 0.22, color);
        }
        IconKind::CameraSync => {
            let body = Rect::from_min_max(p(-0.84, -0.48), p(0.32, 0.52));
            painter.rect_stroke(body, Rounding::same(2.0), s1);
            painter.add(egui::Shape::closed_line(
                vec![p(0.32, -0.18), p(0.86, -0.44), p(0.86, 0.48), p(0.32, 0.22)],
                s1,
            ));
        }
        IconKind::Shutter => {
            // Viewfinder frame + center reticle circle
            let d = 0.80;
            let k = 0.36;
            painter.line_segment([p(-d, -d + k), p(-d, -d)], s1);
            painter.line_segment([p(-d, -d), p(-d + k, -d)], s1);
            painter.line_segment([p(d - k, -d), p(d, -d)], s1);
            painter.line_segment([p(d, -d), p(d, -d + k)], s1);
            painter.line_segment([p(-d, d - k), p(-d, d)], s1);
            painter.line_segment([p(-d, d), p(-d + k, d)], s1);
            painter.line_segment([p(d - k, d), p(d, d)], s1);
            painter.line_segment([p(d, d), p(d, d - k)], s1);
            painter.circle_stroke(c, r * 0.36, s1);
        }
        IconKind::AffinityPrism => {
            // Geometric Affinity-inspired A-prism triangle
            let pts = vec![p(0.0, -0.82), p(0.82, 0.72), p(-0.82, 0.72)];
            painter.add(egui::Shape::closed_line(pts, s1));
            painter.line_segment([p(-0.42, 0.22), p(0.56, 0.22)], s_thin);
            painter.line_segment([p(-0.18, -0.42), p(0.28, 0.72)], s_thin);
        }
        IconKind::ExportSvg => {
            // Tray + upward export arrow
            painter.line_segment([p(-0.76, 0.26), p(-0.76, 0.76)], s1);
            painter.line_segment([p(-0.76, 0.76), p(0.76, 0.76)], s1);
            painter.line_segment([p(0.76, 0.76), p(0.76, 0.26)], s1);
            painter.line_segment([p(0.0, 0.36), p(0.0, -0.74)], s1);
            painter.line_segment([p(0.0, -0.74), p(-0.40, -0.34)], s1);
            painter.line_segment([p(0.0, -0.74), p(0.40, -0.34)], s1);
        }
        IconKind::Ruler => {
            let rect = Rect::from_min_max(p(-0.82, -0.36), p(0.82, 0.36));
            painter.rect_stroke(rect, Rounding::same(1.5), s_thin);
            for dx in [-0.42, 0.0, 0.42] {
                painter.line_segment([p(dx, -0.36), p(dx, 0.0)], s_thin);
            }
        }
    }
}

/// Section header with crisp vector icon + label + optional right-side bold value.
pub fn section_header(ui: &mut egui::Ui, icon: IconKind, label: &str, right_val: Option<&str>) {
    let h = 18.0;
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let painter = ui.painter();
    let cy = rect.center().y;

    paint_icon(painter, Pos2::new(rect.left() + 7.0, cy), 12.5, icon, TEXT_MUTED);
    painter.text(
        Pos2::new(rect.left() + 20.0, cy),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.0),
        TEXT_MUTED,
    );
    if let Some(val) = right_val {
        painter.text(
            Pos2::new(rect.right(), cy),
            egui::Align2::RIGHT_CENTER,
            val,
            FontId::proportional(12.5),
            TEXT_PRIMARY,
        );
    }
}

/// Perfectly centered equal-width segmented row (zero egui left-alignment drift).
pub fn centered_segment_row(
    ui: &mut egui::Ui,
    items: &[(&'static str, &'static str)],
    current_key: &str,
    height: f32,
    gap: f32,
) -> Option<&'static str> {
    let n = items.len();
    if n == 0 {
        return None;
    }
    let dark = ui.visuals().dark_mode;
    let pill_active = if dark { BG_PILL_ACTIVE } else { Color32::from_rgb(220, 226, 238) };
    let pill_hover = if dark { BG_PILL_HOVER } else { Color32::from_rgb(234, 238, 245) };
    let border_active = if dark { BORDER_ACTIVE } else { Color32::from_rgb(168, 178, 198) };
    let txt_pri = if dark { TEXT_PRIMARY } else { Color32::from_rgb(22, 24, 30) };
    let txt_mut = if dark { TEXT_MUTED } else { Color32::from_rgb(92, 100, 114) };

    let total_w = ui.available_width();
    let cell_w = ((total_w - gap * (n as f32 - 1.0)) / n as f32).max(16.0);
    let (row_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, height), Sense::hover());
    let mut clicked = None;

    for (i, &(key, label)) in items.iter().enumerate() {
        let x0 = row_rect.left() + i as f32 * (cell_w + gap);
        let cell = Rect::from_min_size(Pos2::new(x0, row_rect.top()), Vec2::new(cell_w, height));
        let resp = ui.interact(cell, ui.id().with(("seg", key, i)), Sense::click());
        let active = current_key == key;
        let fill = if active {
            pill_active
        } else if resp.hovered() {
            pill_hover
        } else {
            Color32::TRANSPARENT
        };
        let painter = ui.painter();
        if fill != Color32::TRANSPARENT {
            painter.rect_filled(cell, Rounding::same(6.0), fill);
        }
        if active {
            painter.rect_stroke(cell, Rounding::same(6.0), Stroke::new(1.0_f32, border_active));
        }
        // Adaptive font size so text never overflows narrow cells
        let fg = if active || resp.hovered() { txt_pri } else { txt_mut };
        let mut fsz = 11.0_f32;
        let mut galley = painter.layout_no_wrap(label.to_string(), FontId::proportional(fsz), fg);
        let max_tw = (cell.width() - 6.0).max(8.0);
        if galley.size().x > max_tw {
            fsz = (fsz * (max_tw / galley.size().x)).clamp(8.5, 11.0);
            galley = painter.layout_no_wrap(label.to_string(), FontId::proportional(fsz), fg);
        }
        painter.with_clip_rect(cell.shrink(2.0)).galley(
            Pos2::new(cell.center().x - galley.size().x * 0.5, cell.center().y - galley.size().y * 0.5),
            galley,
            fg,
        );
        if resp.clicked() {
            clicked = Some(key);
        }
    }
    clicked
}

/// 4-column layer toggle row with crisp mini line-style swatch + optically centered label.
pub fn layer_toggle_row(
    ui: &mut egui::Ui,
    items: [(&str, LayerSwatch, &mut bool); 4],
    height: f32,
    gap: f32,
) {
    let total_w = ui.available_width();
    let cell_w = (total_w - gap * 3.0) / 4.0;
    let (row_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, height), Sense::hover());

    for (i, (label, swatch, flag)) in items.into_iter().enumerate() {
        let x0 = row_rect.left() + i as f32 * (cell_w + gap);
        let cell = Rect::from_min_size(Pos2::new(x0, row_rect.top()), Vec2::new(cell_w, height));
        let resp = ui.interact(cell, ui.id().with(("layer_tog", i)), Sense::click());
        if resp.clicked() {
            *flag = !*flag;
        }
        let active = *flag;
        let fill = if active {
            BG_PILL_ACTIVE
        } else if resp.hovered() {
            BG_PILL_HOVER
        } else {
            Color32::TRANSPARENT
        };
        let painter = ui.painter();
        if fill != Color32::TRANSPARENT {
            painter.rect_filled(cell, Rounding::same(6.0), fill);
        }
        if active {
            painter.rect_stroke(cell, Rounding::same(6.0), Stroke::new(1.0_f32, BORDER_ACTIVE));
        }

        // Top mini vector line-style swatch centered horizontally
        let sw_y = cell.top() + 9.5;
        let sw_w = 22.0;
        let sx0 = cell.center().x - sw_w * 0.5;
        let sx1 = cell.center().x + sw_w * 0.5;
        let dim = Color32::from_rgb(76, 80, 92);
        match swatch {
            LayerSwatch::Silhouette => {
                let col = if active { Color32::from_rgb(248, 250, 255) } else { dim };
                painter.line_segment([Pos2::new(sx0, sw_y), Pos2::new(sx1, sw_y)], Stroke::new(2.5_f32, col));
            }
            LayerSwatch::Sharp => {
                let col = if active { Color32::from_rgb(176, 194, 222) } else { dim };
                painter.line_segment([Pos2::new(sx0, sw_y), Pos2::new(sx1, sw_y)], Stroke::new(1.6_f32, col));
            }
            LayerSwatch::Smooth => {
                let col = if active { Color32::from_rgb(138, 154, 178) } else { dim };
                painter.line_segment([Pos2::new(sx0, sw_y), Pos2::new(sx1, sw_y)], Stroke::new(1.1_f32, col));
            }
            LayerSwatch::Hidden => {
                let col = if active { Color32::from_rgb(148, 160, 182) } else { dim };
                let st = Stroke::new(1.3_f32, col);
                painter.line_segment([Pos2::new(sx0, sw_y), Pos2::new(sx0 + 5.0, sw_y)], st);
                painter.line_segment([Pos2::new(sx0 + 8.5, sw_y), Pos2::new(sx0 + 13.5, sw_y)], st);
                painter.line_segment([Pos2::new(sx0 + 17.0, sw_y), Pos2::new(sx1, sw_y)], st);
            }
        }

        // Bottom optically centered label
        painter.text(
            Pos2::new(cell.center().x, cell.bottom() - 10.5),
            egui::Align2::CENTER_CENTER,
            label,
            FontId::proportional(11.0),
            if active { TEXT_PRIMARY } else { TEXT_MUTED },
        );
    }
}

/// Full-width KNURLR-style custom slider spanning flush from left to right.
pub fn knurlr_slider(ui: &mut egui::Ui, value: &mut f32, range: std::ops::RangeInclusive<f32>, id_salt: &str) {
    let w = ui.available_width();
    let h = 22.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click_and_drag());
    let resp = resp.union(ui.interact(rect, ui.id().with(id_salt), Sense::click_and_drag()));

    let min = *range.start();
    let max = *range.end();
    let pad = 7.5_f32;
    let track_l = rect.left() + pad;
    let track_r = rect.right() - pad;
    let track_w = (track_r - track_l).max(1.0);

    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - track_l) / track_w).clamp(0.0, 1.0);
            *value = min + t * (max - min);
        }
    }

    let t = ((*value - min) / (max - min).max(1e-6)).clamp(0.0, 1.0);
    let cy = rect.center().y;
    let kx = track_l + t * track_w;
    let painter = ui.painter();

    // Background track
    let track_rect = Rect::from_min_max(Pos2::new(track_l, cy - 2.5), Pos2::new(track_r, cy + 2.5));
    painter.rect_filled(track_rect, Rounding::same(2.5), Color32::from_rgb(28, 30, 38));

    // Active amber fill
    if kx > track_l + 1.0 {
        let fill_rect = Rect::from_min_max(Pos2::new(track_l, cy - 2.5), Pos2::new(kx, cy + 2.5));
        painter.rect_filled(fill_rect, Rounding::same(2.5), ACCENT_AMBER);
    }

    // Thumb knob (dark center + crisp ring)
    let active = resp.hovered() || resp.dragged();
    let kr = if active { 7.2 } else { 6.4 };
    painter.circle_filled(Pos2::new(kx, cy), kr, Color32::from_rgb(20, 21, 26));
    painter.circle_stroke(
        Pos2::new(kx, cy),
        kr,
        Stroke::new(1.8_f32, if active { ACCENT_AMBER } else { Color32::from_rgb(220, 224, 234) }),
    );
}

/// Centered binary toggle switch ("开" | "关" or "ON" | "OFF").
pub fn binary_toggle(ui: &mut egui::Ui, enabled: &mut bool, on_label: &str, off_label: &str) {
    labeled_binary_toggle(ui, enabled, on_label, off_label, 68.0, "tog_cam");
}

/// Centered custom-label binary toggle switch (theme-aware).
pub fn labeled_binary_toggle(
    ui: &mut egui::Ui,
    value: &mut bool,
    true_label: &str,
    false_label: &str,
    width: f32,
    id_salt: &str,
) {
    let dark = ui.visuals().dark_mode;
    let bg_well = if dark { BG_WELL } else { Color32::from_rgb(236, 239, 245) };
    let border_sub = if dark { BORDER_SUBTLE } else { Color32::from_rgb(206, 212, 224) };
    let pill_act = if dark { BG_PILL_ACTIVE } else { Color32::WHITE };
    let pill_hov = if dark { BG_PILL_HOVER } else { Color32::from_rgb(244, 246, 250) };
    let border_act = if dark { BORDER_ACTIVE } else { Color32::from_rgb(175, 184, 202) };
    let txt_pri = if dark { TEXT_PRIMARY } else { Color32::from_rgb(22, 24, 30) };
    let txt_mut = if dark { TEXT_MUTED } else { Color32::from_rgb(96, 104, 118) };

    let h = 24.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, h), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(7.0), bg_well);
    painter.rect_stroke(rect, Rounding::same(7.0), Stroke::new(1.0_f32, border_sub));

    let inner = rect.shrink(2.0);
    let half_w = inner.width() * 0.5;
    let on_rect = Rect::from_min_size(inner.min, Vec2::new(half_w, inner.height()));
    let off_rect = Rect::from_min_size(
        Pos2::new(inner.left() + half_w, inner.top()),
        Vec2::new(half_w, inner.height()),
    );

    let on_resp = ui.interact(on_rect, ui.id().with((id_salt, "t")), Sense::click());
    let off_resp = ui.interact(off_rect, ui.id().with((id_salt, "f")), Sense::click());
    if on_resp.clicked() {
        *value = true;
    }
    if off_resp.clicked() {
        *value = false;
    }

    for (r, active, hovered, lbl) in [
        (on_rect, *value, on_resp.hovered(), true_label),
        (off_rect, !*value, off_resp.hovered(), false_label),
    ] {
        if active {
            painter.rect_filled(r, Rounding::same(5.0), pill_act);
            painter.rect_stroke(r, Rounding::same(5.0), Stroke::new(1.0_f32, border_act));
        } else if hovered {
            painter.rect_filled(r, Rounding::same(5.0), pill_hov);
        }
        painter.text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            lbl,
            FontId::proportional(11.0),
            if active { txt_pri } else { txt_mut },
        );
    }
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgb(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t).round() as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t).round() as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t).round() as u8,
    )
}

/// Primary KNURLR CTA button with true smooth multi-stop amber→purple gradient border + adaptive icon & text.
pub fn gradient_cta_button(ui: &mut egui::Ui, icon: IconKind, label: &str, enabled: bool) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let size = Vec2::new(ui.available_width(), 42.0);
    let (rect, resp) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    let painter = ui.painter();

    let fill = if !enabled {
        if dark { Color32::from_rgb(28, 30, 35) } else { Color32::from_rgb(232, 235, 242) }
    } else if resp.is_pointer_button_down_on() {
        if dark { Color32::from_rgb(56, 46, 42) } else { Color32::from_rgb(245, 234, 224) }
    } else if resp.hovered() {
        if dark { Color32::from_rgb(64, 52, 46) } else { Color32::from_rgb(252, 244, 236) }
    } else if dark {
        Color32::from_rgb(48, 40, 36)
    } else {
        Color32::from_rgb(255, 250, 245)
    };
    painter.rect_filled(rect, Rounding::same(9.0), fill);

    if !enabled {
        painter.rect_stroke(rect, Rounding::same(9.0), Stroke::new(1.2_f32, BORDER_SUBTLE));
    } else {
        let slices = 24;
        let c_start = if resp.hovered() { Color32::from_rgb(251, 191, 36) } else { ACCENT_AMBER };
        let c_mid = Color32::from_rgb(217, 119, 166);
        let c_end = if resp.hovered() { Color32::from_rgb(192, 132, 252) } else { ACCENT_PURPLE };
        let sw = rect.width() / slices as f32;
        for i in 0..slices {
            let t = (i as f32 + 0.5) / slices as f32;
            let col = if t < 0.5 {
                lerp_color(c_start, c_mid, t * 2.0)
            } else {
                lerp_color(c_mid, c_end, (t - 0.5) * 2.0)
            };
            let clip = Rect::from_min_max(
                Pos2::new(rect.left() + i as f32 * sw - 0.5, rect.top() - 2.0),
                Pos2::new(rect.left() + (i + 1) as f32 * sw + 0.5, rect.bottom() + 2.0),
            );
            painter
                .with_clip_rect(clip)
                .rect_stroke(rect, Rounding::same(9.0), Stroke::new(1.6_f32, col));
        }
    }

    // Adaptive font & icon size so text never clips or collides with borders
    let fg = if enabled {
        if dark { Color32::WHITE } else { Color32::from_rgb(28, 25, 23) }
    } else {
        TEXT_MUTED
    };
    let mut fsz = 13.0_f32;
    let mut icon_sz = 14.0_f32;
    let mut gap = 6.5_f32;
    let mut galley = painter.layout_no_wrap(label.to_string(), FontId::proportional(fsz), fg);
    let max_content = (rect.width() - 16.0).max(20.0);
    let raw_w = icon_sz + gap + galley.size().x;
    if raw_w > max_content {
        let ratio = (max_content / raw_w).clamp(0.68, 1.0);
        fsz = (fsz * ratio).max(9.0);
        icon_sz = (icon_sz * ratio).max(10.0);
        gap = (gap * ratio).max(4.0);
        galley = painter.layout_no_wrap(label.to_string(), FontId::proportional(fsz), fg);
    }
    let total_w = icon_sz + gap + galley.size().x;
    let start_x = rect.center().x - total_w * 0.5;
    let clipped = painter.with_clip_rect(rect.shrink(4.0));
    paint_icon(&clipped, Pos2::new(start_x + icon_sz * 0.5, rect.center().y), icon_sz, icon, fg);
    clipped.galley(
        Pos2::new(start_x + icon_sz + gap, rect.center().y - galley.size().y * 0.5),
        galley,
        fg,
    );
    resp
}

/// Optically centered button with adaptive vector icon + text (never overlaps at narrow widths).
pub fn centered_icon_button(
    ui: &mut egui::Ui,
    rect: Rect,
    id_salt: impl std::hash::Hash,
    icon: IconKind,
    label: &str,
    enabled: bool,
    primary_purple: bool,
) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let resp = ui.interact(rect, ui.id().with(id_salt), if enabled { Sense::click() } else { Sense::hover() });
    let painter = ui.painter();

    let (fill, stroke_col, fg) = if !enabled {
        if dark {
            (Color32::from_rgb(28, 30, 36), BORDER_SUBTLE, TEXT_MUTED)
        } else {
            (Color32::from_rgb(232, 235, 242), Color32::from_rgb(206, 212, 224), Color32::from_rgb(140, 148, 162))
        }
    } else if primary_purple {
        let f = if resp.is_pointer_button_down_on() {
            Color32::from_rgb(91, 33, 182)
        } else if resp.hovered() {
            Color32::from_rgb(124, 58, 237)
        } else {
            Color32::from_rgb(109, 40, 217)
        };
        (f, ACCENT_PURPLE, Color32::WHITE)
    } else if dark {
        let f = if resp.is_pointer_button_down_on() {
            Color32::from_rgb(36, 39, 48)
        } else if resp.hovered() {
            BG_PILL_HOVER
        } else {
            BG_WELL
        };
        (f, if resp.hovered() { BORDER_ACTIVE } else { BORDER_SUBTLE }, TEXT_PRIMARY)
    } else {
        let f = if resp.is_pointer_button_down_on() {
            Color32::from_rgb(224, 229, 238)
        } else if resp.hovered() {
            Color32::from_rgb(236, 240, 247)
        } else {
            Color32::from_rgb(245, 247, 251)
        };
        (
            f,
            if resp.hovered() { Color32::from_rgb(168, 178, 198) } else { Color32::from_rgb(206, 212, 224) },
            Color32::from_rgb(24, 27, 34),
        )
    };

    painter.rect_filled(rect, Rounding::same(8.0), fill);
    painter.rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.0_f32, stroke_col));

    // Adaptive font & icon size so icon and text NEVER overlap even in narrow sidebars
    let mut fsz = 11.8_f32;
    let mut icon_sz = 12.5_f32;
    let mut gap = 5.5_f32;
    let mut galley = painter.layout_no_wrap(label.to_string(), FontId::proportional(fsz), fg);
    let max_content = (rect.width() - 12.0).max(16.0);
    let raw_w = icon_sz + gap + galley.size().x;
    if raw_w > max_content {
        let ratio = (max_content / raw_w).clamp(0.65, 1.0);
        fsz = (fsz * ratio).max(8.5);
        icon_sz = (icon_sz * ratio).max(9.0);
        gap = (gap * ratio).max(3.0);
        galley = painter.layout_no_wrap(label.to_string(), FontId::proportional(fsz), fg);
    }
    let show_icon = (icon_sz + gap + galley.size().x) <= max_content + 4.0;
    let total_w = if show_icon { icon_sz + gap + galley.size().x } else { galley.size().x };
    let start_x = rect.center().x - total_w * 0.5;
    let clipped = painter.with_clip_rect(rect.shrink(3.0));
    if show_icon {
        paint_icon(&clipped, Pos2::new(start_x + icon_sz * 0.5, rect.center().y), icon_sz, icon, fg);
        clipped.galley(
            Pos2::new(start_x + icon_sz + gap, rect.center().y - galley.size().y * 0.5),
            galley,
            fg,
        );
    } else {
        clipped.galley(
            Pos2::new(start_x, rect.center().y - galley.size().y * 0.5),
            galley,
            fg,
        );
    }
    resp
}

/// Compact pill button with centered icon + text (theme-aware).
pub fn compact_icon_pill(
    ui: &mut egui::Ui,
    icon: Option<IconKind>,
    label: &str,
    fg: Color32,
    fill: Color32,
    border: Option<Color32>,
    height: f32,
) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let font = FontId::proportional(11.5);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, fg);
    let icon_sz = if icon.is_some() { 12.0 } else { 0.0 };
    let gap = if icon.is_some() && !label.is_empty() { 5.0 } else { 0.0 };
    let pad_x = 7.5;
    let w = pad_x * 2.0 + icon_sz + gap + galley.size().x;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, height), Sense::click());
    let painter = ui.painter();

    let hover_bg = if dark { BG_PILL_HOVER } else { Color32::from_rgb(230, 235, 244) };
    let bg = if resp.hovered() && fill == Color32::TRANSPARENT {
        hover_bg
    } else if resp.hovered() {
        lerp_color(fill, if dark { Color32::WHITE } else { Color32::BLACK }, 0.07)
    } else {
        fill
    };
    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, Rounding::same(6.0), bg);
    }
    if let Some(bc) = border {
        painter.rect_stroke(rect, Rounding::same(6.0), Stroke::new(1.0_f32, bc));
    }

    let content_w = icon_sz + gap + galley.size().x;
    let start_x = rect.center().x - content_w * 0.5;
    if let Some(ic) = icon {
        paint_icon(painter, Pos2::new(start_x + icon_sz * 0.5, rect.center().y), icon_sz, ic, fg);
    }
    painter.galley(
        Pos2::new(start_x + icon_sz + gap, rect.center().y - galley.size().y * 0.5),
        galley,
        fg,
    );
    resp
}

/// Titlebar window control button (minimize / maximize / close) with crisp centered vector glyph.
pub fn titlebar_win_btn(ui: &mut egui::Ui, icon: IconKind, is_close: bool) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(30.0, 26.0), Sense::click());
    let painter = ui.painter();
    if resp.hovered() {
        let bg = if is_close {
            Color32::from_rgba_unmultiplied(239, 68, 68, 45)
        } else if dark {
            BG_PILL_HOVER
        } else {
            Color32::from_rgb(230, 234, 242)
        };
        painter.rect_filled(rect, Rounding::same(6.0), bg);
    }
    let col = if resp.hovered() {
        if is_close {
            ACCENT_RED
        } else if dark {
            TEXT_PRIMARY
        } else {
            Color32::from_rgb(20, 22, 28)
        }
    } else if dark {
        TEXT_MUTED
    } else {
        Color32::from_rgb(90, 98, 112)
    };
    paint_icon(painter, rect.center(), 10.5, icon, col);
    resp
}
