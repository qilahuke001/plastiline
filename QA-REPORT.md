# PLASTILINE v1.8 — QA & Delivery Report

## 1. Release Highlights (v1.8)
- **Zero Text/Icon Overlap (Adaptive Sizing & Responsive Layout)**:
  - Left gallery header, card top rows (`[×]`), and card footers (narrow-width timestamp auto-hide `< 178px`) reserve exact slots with `.truncate()` and adaptive font sizing.
  - Right panel pinned top row (`点击列表同步 3D 相机` / `Sync 3D Camera on Click` + `[开|关]` / `[ON|OFF]`), multi-view 3×3 buttons, section headers, and bottom 50/50 CTA buttons dynamically scale font & icon sizes with clip rects — verified at both `1160×740` and compact `860×660`.
  - Top titlebar compacts gracefully below `960px` width (icon-only pills + short connection badges).
- **100% Pure Chinese / 100% Pure English Localization**:
  - One-click `EN` / `中文` toggle in the titlebar switches every label, status message, toggle (`开/关` ↔ `ON/OFF`), canvas overlay, and stored snapshot display name (`线稿 #` ↔ `Sketch #`, `工程图 #` ↔ `Drawing #`, `当前视角` ↔ `Current View`) with zero CN/EN mixing.
- **Overall Dark / Light UI Theme**:
  - One-click `🌙 深色` / `☀ 浅色` (`Dark` / `Light`) button in the titlebar switches the entire `UiPalette`, `egui::Visuals`, cards, wells, controls, thumbnails, and preview canvas background cleanly.

## 2. Quantitative Verification
- **Build**: `cargo build --release` — 0 errors (`10.64s`).
- **Unit Test**: `cargo test --release test_stitch_dedup_svg_and_affinity` — `1 passed; 0 failed`.
- **Win11 DWM Native Rounded Corners**: `DWMWA_WINDOW_CORNER_PREFERENCE (33) = 2 (DWMWCP_ROUND)` verified on live `HWND`.
- **Live Visual Verification**: 3 × `1600px` PNG screenshots inspected (`Dark+ZH 1160×740`, `Light+EN 1160×740`, `Compact 860×660`), confirming zero overlap, pure localization, and sub-pixel shaded background + HLR alignment.
- **User Config Safety**: No Plasticity scene files modified (`preview: true` read-only queries) and no global user preferences touched.

## 3. Deliverable Inventory & SHA-256 (v1.8.1)
| File | Bytes | SHA-256 (8-char) |
| :--- | ---: | :--- |
| `target/release/plastiline.exe` | `6,058,496` | `c09e82d2` |
| `src/main.rs` | `147,522` | `b64b285c` |
| `src/ui_widgets.rs` | `34,615` | `dd9e219a` |
| `screenshots/ui-v20-fixed-params-1600.png` | `683,325` | `86893b42` |
| `screenshots/ui-v19-light-en-1600.png` | `664,760` | `ba80e9eb` |
