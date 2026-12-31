# PLASTILINE

Native Rust Windows desktop workbench bridging **Plasticity 27.1 MCP** (`127.0.0.1:8982`) and **Affinity by Canva 3.3.3 MCP** (`localhost:6767`, with automatic layered SVG fallback) — built for industrial designers who want crisp, editable hidden-line vector drawings directly from live 3D CAD scenes.

原生 Rust Windows 桌面工作台，通过 **Plasticity 27.1 MCP** 后台静默调用原生 Parasolid 消隐线引擎（`Export Hidden Line`），一键生成可编辑分层矢量线稿与标准工程图幅，并支持直推 **Affinity** 或导出分层 SVG。

---

## Preview / 界面预览

| Dark Theme · 中文 | Light Theme · English |
| :---: | :---: |
| ![Dark ZH](screenshots/ui-v20-fixed-params-1600.png) | ![Light EN](screenshots/ui-v19-light-en-1600.png) |

---

## Key Features / 核心特性

- **Silent Native Parasolid HLR (`render.hiddenLines`)** — Extracts exact analytical ellipses, elliptical arcs, piecewise cubic Béziers, and polylines silently in the background with zero Command Palette popups and zero focus steal.
- **Full `EXPORT SVG HIDDEN LINE` Parameter Suite** — Multi-select 3×3 Standard Views with instant live preview, Style (Visible / Silhouette / Smooth stroke weights & color mode), **Shaded Background** (transparent orthographic viewport capture with alpha-silhouette sub-pixel alignment in both preview & SVG), Hidden Lines (width / dash length / dash gap), Planar / Radial / Parametric Hatching, and Curve Chord Tolerance & Angle.
- **2D Engineering Sheets (ISO / ANSI)** — One-click 4-view 2D engineering drawings on `ISO A3` / `ISO A4` (1st-angle projection) and `ANSI B` / `ANSI A` (3rd-angle projection) title-block sheets.
- **3D Camera-Linked Sketch Gallery** — Every saved snapshot stores its exact Plasticity 3D camera state; click or double-click any gallery card to sync the 3D viewport directly (toggleable), with multi-select batch export and delete.
- **One-Click Affinity & Layered SVG Export** — Pushes clean 4-layer vector groups (`00_Shaded_Background`, `01_Silhouette`, `02_Sharp_Edges`, `03_Smooth_Tangent`, `04_Hidden_Dashed`) to Affinity or Desktop `.svg`.
- **Adaptive Frameless Win11 UI** — Native Windows 11 DWM rounded corners, 8-direction window resize, resizable sidebars & splitter, global UI zoom (`Ctrl + Wheel`), **100% pure Chinese / English** toggle, and **Dark / Light** global theme switch.

---

## Download / 下载使用

Download the pre-built `plastiline.exe` from the [Releases](https://github.com/qilahuke001/plastiline/releases) page, or build from source:

```powershell
git clone https://github.com/qilahuke001/plastiline.git
cd plastiline
cargo build --release
.\target\release\plastiline.exe
```

Optional startup flags:
- `--light` — Launch directly in Light UI theme
- `--en` — Launch directly in pure English UI

## Requirements / 运行环境

- Windows 10 / 11 (x64)
- **Plasticity 27.1+** with MCP server enabled (`http://127.0.0.1:8982`)
- *(Optional)* **Affinity 3.3.3+** with MCP enabled (`http://localhost:6767/sse`), or any SVG editor

## License

MIT
