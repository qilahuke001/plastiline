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

## 3. Deliverable Inventory & SHA-256 (v1.9.6)
- **3-Level Nested Multi-View Grouping (SVG + Affinity MCP)**: When 2+ standard views are selected (e.g. `正视` + `右视` or 9 views), exported data now builds an exact 3-level hierarchy: `PLASTILINE_MultiView` (Overall Group) → `View_Front` / `View_Right` / ... (Per-View Group, including each view's own `00_Shaded_Background`) → `01_Silhouette` / `02_Sharp_Edges` / `03_Smooth_Tangent` / `04_Hidden_Dashed` / `05_Hatching`. Verified 37 nested `<g id="...">` groups in 9-view SVG (`1,609,117 B`) and `sub_views = 9` in `LineArtSnapshot` for Affinity MCP direct push.

| File | Bytes | SHA-256 (8-char) |
| :--- | ---: | :--- |
| `target/release/plastiline.exe` | `6,105,600` | `daf6e0d8` |
| `Downloads/Programs/plastiline.exe` | `6,105,600` | `daf6e0d8` |
| `src/plasticity_mcp.rs` | `133,004` | `15c64874` |
| `src/lineart.rs` | `58,225` | `f33e187a` |
| `screenshots/nested-v196-9view-1600.png` | `108,747` | `(generated)` |
| `screenshots/fillet-v195-closeup-1600.png` | `95,241` | `85135139` |
