<div align="center">

# PLASTILINE

**Plasticity 27.1 Beta MCP → Affinity / 分层 SVG 工业级线稿工作台**

[![Release](https://img.shields.io/github/v/release/qilahuke001/plastiline?style=flat-square&color=7c3aed)](https://github.com/qilahuke001/plastiline/releases)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0ea5e9?style=flat-square)](#)
[![Built With](https://img.shields.io/badge/Built%20With-Rust%20%2B%20egui-f59e0b?style=flat-square)](#)
[![Plasticity](https://img.shields.io/badge/Plasticity-27.1%20Beta%20MCP-10b981?style=flat-square)](#环境准备与-mcp-配置)
[![Affinity](https://img.shields.io/badge/Affinity-MCP%20Ready-8b5cf6?style=flat-square)](#环境准备与-mcp-配置)

[中文说明](#中文说明) · [English Documentation](#english-documentation) · [下载安装包 (Releases)](https://github.com/qilahuke001/plastiline/releases)

</div>

---

# 中文说明

## 为什么做这个软件？（设计初衷）

平时在用 **Plasticity** 建完 3D 模型后，我需要用 **Affinity** 制作产品说明书和爆炸图/步骤图。传统流程里，每次都要在 3D 软件里反复调整视角、手动导出隐藏线 SVG、再拖进 Affinity；一旦后续模型改了细节，或者想在**之前同一个角度**补一张新线条图，很难找回一模一样的相机视角。

因此开发了 **PLASTILINE**，专门解决说明书配图工作流中的四个核心痛点：

1. **线稿存储 + 3D 相机视角绑定回溯**：每捕捉一张线条图存进左侧列表时，会同步保存当时 Plasticity 的 3D 相机参数。之后无论模型怎么修改或旋转，只要点击左侧已存的线稿，Plasticity 的 3D 视角就会直接回溯到当时的完全一致角度，方便在同一机位继续补图、叠加局部零件线稿。
2. **多选批量管理 · 一起导出**：先在左侧列表连续收集好说明书所需的多个视角（轴测、正视、侧视、局部细节、四视图工程图幅等），再通过多选模式一键批量导出，无需一张张重复操作。
3. **导出 Affinity 三层嵌套独立打组（v1.9.6 新特性）**：
   - **单视角导出**：自动按 **外轮廓（`01_Silhouette`）**、**内部结构线（`02_Sharp_Edges`）**、**圆角切线（`03_Smooth_Tangent`）**、**隐藏虚线（`04_Hidden_Dashed`）** 分别独立打组，缩放排版后一键微调各层线宽与颜色。
   - **多视角导出（2–9 个标准视图）**：严格遵循 **整体总组（`PLASTILINE_MultiView`）→ 单视角独立组（`View_Front`、`View_Right` 等，含各自着色底图）→ 视角内 4 类线型分组** 的三层嵌套结构，既可整体缩放，又可单独拖动每个视角并微调内部线条！
4. **纯最外轮廓 + 精确局部法向圆角判定（v1.9.5 / v1.9.6）**：采用 `0.002` 弦公差 3D 投影掩码 + `800px` 外部漫水填充 + 逐段单侧法向拆分算法，确保 360° 最外圈轮廓完整闭合无断点、内部零渗漏；并结合公共边重合顶点**精确局部曲面法线二面角**与 Parasolid `ev.facesBlends` 圆角面识别，清晰区分硬结构锐边与圆角/切缝过渡线。

---

## 界面与效果预览

### 1. v1.9.6 新特性：Affinity 三层嵌套打组 & 精确圆角/最外轮廓分离
一键导出到 Affinity 后，单视角按线型独立打组，多视角自动形成「**总组 → 单视角独立组 → 线型组**」三层嵌套结构，方便整体缩放与单视角微调：

| Affinity 导出分组拆解实拍（左：合成效果 / 右上：纯最外轮廓组 / 右中：圆角切线组 / 右下：内部结构线组） |
| :---: |
| ![Affinity 独立打组拆解效果](screenshots/affinity-layer-groups.jpg) |

| 四视角精确圆角与最外轮廓分色校验（红=最外轮廓 / 黑=结构锐边 / 蓝=圆角与对称切缝） | 9 视角三层嵌套分组导出效果 |
| :---: | :---: |
| ![四视角圆角分色校验](screenshots/fillet-v195-closeup-1600.png) | ![9视角三层嵌套导出](screenshots/nested-v196-9view-1600.png) |

### 2. 主界面：深色中文 & 浅色纯英文双主题
支持一键切换**深色 / 浅色整体主题**与**纯中文 / 纯英文界面**，内置原生 Windows 11 DWM 圆角与全板块自由缩放：

| 深色主题 · 中文界面（含着色背景与全参数展开） | 浅色主题 · 纯英文界面 |
| :---: | :---: |
| ![深色中文主界面](screenshots/ui-v20-fixed-params-1600.png) | ![浅色英文主界面](screenshots/ui-v19-light-en-1600.png) |

### 3. 纯净消隐线稿 & 着色背景像素级对齐
后台静默调用 Plasticity 原生 Parasolid `Export Hidden Line` 引擎（不弹出命令框、不抢焦点），导出光滑解析圆弧与三阶贝塞尔曲线；开启「着色背景」后，透明正交渲染图与矢量线条实现像素级精准对齐：

| 原生消隐矢量线稿预览（多视图实时切换） | 着色背景 + 消隐线稿叠加导出效果 |
| :---: | :---: |
| ![原生消隐矢量线稿](screenshots/ui-v16-multiview-live-1600.png) | ![着色背景叠加效果](screenshots/shaded-bg-v17-1600.png) |

### 4. ISO / ANSI 标准四视图 2D 工程图幅 & 窄屏自适应布局
一键生成带标准图框与标题栏的 `ISO A3 / A4`（第一角投影）与 `ANSI B / A`（第三角投影）四视图工程图；窗口缩窄时标题栏、侧边栏与按钮自动缩放防重叠：

| ISO A3 四视图 2D 工程图幅输出 | 窄屏自适应布局（860px 零重叠） |
| :---: | :---: |
| ![ISO A3 四视图工程图](screenshots/iso-a3-sheet-1600.png) | ![窄屏自适应界面](screenshots/ui-v19-compact-1600.png) |

---

## 典型说明书制作工作流

```text
1. 在 Plasticity 27.1 Beta 中调整好视角（不选物体=全部可见物体；选中物体=仅对选中物体出图）
        ↓
2. 在 PLASTILINE 中实时调整线宽 / 颜色 / 着色背景 / 隐藏虚线 / 剖面线，点击「捕捉当前视角生成线稿」存入左侧列表（同时记住 3D 相机）
        ↓
3. 重复捕捉多个角度；若需在某个旧角度补图，直接点击左侧对应线稿，Plasticity 3D 相机立即回溯到原角度
        ↓
4. 勾选左侧多张线稿 → 点击「导出到 Affinity」→ 自动按 外轮廓 / 内部线 / 圆角线 / 隐藏虚线 独立打组，缩放排版后一键微调线宽
```

---

## 环境准备与 MCP 配置

> **重要提示**：本软件通过官方 MCP 接口与 Plasticity 和 Affinity 联动，请先按以下要求开启 MCP：

1. **Plasticity（必需）**：
   - 请使用 **Plasticity 27.1 测试版（Beta）或更高版本**。
   - 打开 Plasticity 设置（Settings / Preferences），找到 **MCP** 选项并**开启 MCP 服务**（默认监听 `http://127.0.0.1:8982`）。
   - 启动 PLASTILINE 后，左上角显示绿点 **`Plasticity 已连接`** 即表示就绪。
2. **Affinity（推荐，用于一键直推与自动打组）**：
   - 打开 **Affinity（3.3.3+）** 设置，找到 **MCP** 选项并**开启 MCP 服务**（默认监听 `http://localhost:6767/sse`）。
   - 左上角显示绿点 **`Affinity 已连接`** 时，点击「导出到 Affinity」将直接写入当前文档并按图层类别自动打组（`01_Silhouette`、`02_Sharp_Edges`、`03_Smooth_Tangent`、`04_Hidden_Dashed`）。
   - *注：如果暂时未打开 Affinity MCP，点击「导出到 Affinity」时也会自动生成同结构分组的 SVG 并直接调用 Affinity 打开，不中断工作流。*

---

## 核心功能清单

- **Affinity 按层独立打组 & 纯最外轮廓识别**：自动将**外轮廓（仅最外圈）**、**内部结构线**、**圆角切线**、**隐藏虚线**分别独立打组，方便在 Affinity 中缩放后单独微调线宽、样式与颜色。
- **左侧线稿存储画廊**：矢量缩略图预览、单击/双击同步回溯 Plasticity 3D 相机（顶部开关可随时开启/关闭）、单张删除、多选批量删除与批量导出。
- **右侧完整 `Export Hidden Line` 参数面板**：
  - **标准视图（3×3 可多选）**：无需切换 Plasticity 3D 相机，直接多选并在中间画布实时预览多视图排布。
  - **线条样式**：可见线宽、外轮廓、圆角切线、启用/关闭彩色分层（60 FPS 实时预览）。
  - **着色背景**：支持 0.5×–4.0× 像素倍率，自动 Alpha 裁剪并与矢量线稿像素级对齐。
  - **隐藏虚线**：线宽、虚线长度、虚线间距实时调节。
  - **剖面线与容差**：平面剖面线（间距 + XYZ 轴向）、径向剖面线（环向/沿轴/绕轴）、参数剖面线（U/V 间距）、曲线弦公差与弦角度。
- **标准工程图幅**：内置 `ISO A3` / `ISO A4`（第一角）与 `ANSI B` / `ANSI A`（第三角）四视图工程图一键生成。
- **交互与窗口体验**：无边框 Win11 原生圆角、8 方向边缘缩放、左右侧栏与上下分区拖拽调大小、`Ctrl + 滚轮` 全局缩放、`置顶` 窗口方便与 Plasticity/Affinity 并排工作。

---

## 下载与源码编译

### 直接下载（推荐）
前往 [Releases 页面](https://github.com/qilahuke001/plastiline/releases) 下载最新 `plastiline-v1.9.6-win64.exe`，双击即可运行（无需安装 Rust）。

### 从源码编译
```powershell
git clone https://github.com/qilahuke001/plastiline.git
cd plastiline
cargo build --release
.\target\release\plastiline.exe
```

可选启动参数：
- `--light`：以浅色主题启动
- `--en`：以纯英文界面启动

---
---

# English Documentation

## Why PLASTILINE? (Author's Workflow)

I built **PLASTILINE** for my daily workflow of creating **product manuals and technical illustrations in Affinity** from 3D CAD models in **Plasticity**.

In a traditional workflow, you have to repeatedly export hidden-line SVGs one view at a time and drag them into Affinity—and if you later modify the 3D model or want to add extra linework from the **exact same camera angle**, it is nearly impossible to match the previous view manually.

**PLASTILINE** solves this end-to-end:

1. **Line-Art Gallery with Saved 3D Camera States**: Every captured line-art snapshot is saved to the left gallery **alongside its exact Plasticity 3D camera transform**. Whenever you need to revisit a previous angle to add new parts or update linework, simply click the saved card in the gallery and Plasticity's 3D viewport immediately syncs back to that exact camera view.
2. **Collect First, Batch Export Together**: Capture multiple angles into the gallery, then use Multi-Select to batch-export all selected views at once.
3. **3-Level Nested Affinity Layer Grouping for Multi-View & Post-Scale Fine-Tuning (New in v1.9.6)**:
   - **Single View**: Automatically groups **Outer Silhouette (`01_Silhouette`)**, **Internal Structural Lines (`02_Sharp_Edges`)**, **Smooth / Fillet Tangent Lines (`03_Smooth_Tangent`)**, and **Hidden Dashed Lines (`04_Hidden_Dashed`)** independently so you can restyle stroke weights in one click after scaling.
   - **Multi-View (2–9 Standard Views)**: Builds an exact 3-level nested hierarchy — **Overall Group (`PLASTILINE_MultiView`) → Per-View Group (`View_Front`, `View_Right`, …, each containing its own `00_Shaded_Background`) → Per-Layer Line Groups** — so you can scale everything together, reposition any single view independently, and fine-tune each line layer inside it.
4. **Pure Outermost Silhouette & Exact Local-Normal Fillet Detection (v1.9.5 / v1.9.6)**: Combines a `0.002`-chord 3D projected mask, `800px` exterior flood-fill, and per-segment normal-side splitting to isolate only the true 360° outermost perimeter, while shared-edge co-located vertex local dihedral angles + Parasolid `ev.facesBlends` accurately separate crisp structural creases from subtle fillet/tangent seams.

---

## Visual Breakdown (Affinity Layer Groups)

![Affinity Layer Group Breakdown](screenshots/affinity-layer-groups.jpg)

*Left: Complete line art · Top-right: `01_Silhouette` (pure outermost perimeter only) · Middle-right: `03_Smooth_Tangent` (fillet/tangent lines) · Bottom-right: `02_Sharp_Edges` (internal structural lines).*

---

## Prerequisites & MCP Setup

> **Important**: PLASTILINE communicates with both Plasticity and Affinity over their built-in MCP servers.

1. **Plasticity (Required)**:
   - Requires **Plasticity 27.1 Beta (or newer)**.
   - Open Plasticity Preferences/Settings and **enable the MCP server** (default: `http://127.0.0.1:8982`).
   - Once enabled, PLASTILINE's top-left badge will turn green (`Plasticity Online`).
2. **Affinity (Recommended for One-Click Push & Auto-Grouping)**:
   - Open **Affinity (3.3.3+)** Settings and **enable MCP** (default: `http://localhost:6767/sse`).
   - When `Affinity Online` is green, clicking **Export Affinity** pushes native editable vector layers directly into Affinity with separate named groups (`01_Silhouette`, `02_Sharp_Edges`, `03_Smooth_Tangent`, `04_Hidden_Dashed`).
   - *Note: If Affinity MCP is offline, PLASTILINE automatically falls back to exporting a matching grouped `.svg` and opening it directly in Affinity.*

---

## Key Features

- **Per-Layer Affinity Grouping & Outermost-Only Silhouette** — Automatically groups Outer Silhouette (`01_Silhouette`), Internal Sharp Edges (`02_Sharp_Edges`), Smooth/Fillet Lines (`03_Smooth_Tangent`), and Hidden Dashed Lines (`04_Hidden_Dashed`) for effortless post-scale stroke adjustments in Affinity.
- **Silent Native Parasolid HLR (`render.hiddenLines`)** — Extracts smooth analytical ellipses, elliptical arcs, piecewise cubic Béziers, and polylines in the background with zero Command Palette popups and zero focus stealing.
- **Complete `EXPORT SVG HIDDEN LINE` Controls** — Multi-select 3×3 Standard Views with instant live preview, Style weights & color toggle, **Shaded Background** (transparent orthographic viewport capture with sub-pixel alpha-silhouette alignment), Hidden Lines (width / dash length / dash gap), Planar / Radial / Parametric Hatching, and Curve Chord Tolerance & Angle.
- **ISO / ANSI 4-View 2D Engineering Sheets** — One-click `ISO A3` / `ISO A4` (1st-angle) and `ANSI B` / `ANSI A` (3rd-angle) title-block engineering drawings.
- **Camera-Linked Gallery & Multi-Select** — Click/double-click any stored snapshot to restore its Plasticity 3D camera angle, toggle camera sync on/off anytime, and batch-export or batch-delete selected items.
- **Modern Adaptive Windows 11 UI** — Native Win11 DWM rounded corners, 8-direction frameless resize, resizable sidebars & splitter, global UI zoom (`Ctrl + Wheel`), **100% pure Chinese / English** toggle, and **Dark / Light** global themes.

---

## Download & Build

Download the pre-built Windows executable (`plastiline-v1.9.6-win64.exe`) from the [Releases](https://github.com/qilahuke001/plastiline/releases) page, or build from source:

```powershell
git clone https://github.com/qilahuke001/plastiline.git
cd plastiline
cargo build --release
.\target\release\plastiline.exe
```

Optional CLI flags:
- `--light` — Start in Light UI theme
- `--en` — Start in pure English UI

## License

MIT
