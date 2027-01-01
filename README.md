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
3. **导出 Affinity 三层嵌套独立打组 & `01_Silhouette` 自动置底（v2.0.0 升级）**：
   - **单视角导出**：自动按 **内部结构线（`02_Sharp_Edges`）** → **圆角切线（`03_Smooth_Tangent`）** → **隐藏虚线（`04_Hidden_Dashed`）** → **最底层外轮廓（`01_Silhouette`）** 从上到下排列；`01_Silhouette` 位于最底层且是一整条闭合曲线，在 Affinity 里直接点一下即可填底色或做剪贴蒙版，完全不会遮挡上方结构线。
   - **多视角导出（2–9 个标准视图）**：严格遵循 **整体总组（`PLASTILINE_MultiView`）→ 单视角独立组（`View_Front`、`View_Right` 等，含各自着色底图）→ 视角内 4 类线型分组** 的三层嵌套结构，既可整体缩放，又可单独拖动每个视角并微调内部线条！
4. **整体模型单条真闭合外轮廓 + 零断点修复 + Plasticity 零件材质色联动（v2.0.0 重构）**：
   - **整体模型最外圈识别**：修复大型多零件装配体（250+ 零件）的外轮廓错乱，把内部零件叠边、圆孔、以及零件之间的细长透底夹缝全部归入内部线组，严格只保留包住整个模型最外圈的一圈大轮廓。
   - **零断点 + 单条闭合矢量曲线**：修复细密散热锯齿与凹角断口，并将原本拆碎的上百段开放线段合并为**一整条首尾闭合的矢量曲线**（SVG 自动带 `Z` 闭合，Affinity 自动闭合曲线），全视角可直接一键实心填色。
   - **02 / 03 统一线宽 + Plasticity 材质色开关**：`02_Sharp_Edges` 与 `03_Smooth_Tangent` 统一为完全一致的线宽（默认 `1.8`）；关闭「启用颜色」时统一输出深黑色（`#18181B`），开启「启用颜色」时保持相同线宽并自动读取 Plasticity 里对应零件的材质颜色。
   - **2D 工程图幅文字与标题栏完整导入 Affinity（v2.0.1 修复）**：导出 `ISO A3 / A4`、`ANSI B / A` 四视图工程图幅到 Affinity 时，自动保留完整的 `00_Sheet_Frame` 图框、分区标号（`1–6` / `A–D`）、视图名称比例与右下角标题栏可编辑文字，并同步支持 `01_Silhouette` 置底、`02/03` 统一线宽与 Plasticity 材质色开关。
   - **Plasticity 独显模式（Isolate）自动识别 & 未确认操作安全倒计时等待（v2.0.2 新增）**：在 Plasticity 中开启独显（`.`）且未选中物体时，自动只为屏幕上独显的模型生成线稿（若单独选中其中某零件则优先只出选中件）；当 Plasticity 中有未确认的移动/旋转/倒角等操作时，不再直接报错，改为显示 10 秒倒计时提示并在你确认或取消后自动继续出图。
   - **2D 工程图四视图独立嵌套分组 & 单条闭合外轮廓曲线（v2.0.3 新增）**：`ISO A3 / A4`、`ANSI B / A` 工程图现在完全遵循三层嵌套打组（`PLASTILINE_Sheet_Views` → `View_Front` / `View_Left` / `View_Top` / `View_Isometric` → 各视图内部 `01_Silhouette` 置底、`04`、`03`、`02` 向上排列），并且四个视图各自独立合并为 **1 条带 `Z` 闭合标记的完整外轮廓曲线**，导进 Affinity 后可对任意单个视图一键填底色，同时完整保留 `00_Sheet_Frame` 图框与全部文字。
   - **完整色彩工作台 + 逐张独立配色 + 极简无分割线 UI 重做 + 1:1 真实毫米批量导出（v2.1.0 重大升级）**：
     - **外轮廓底色填充 & 完整色彩工作台**：支持软件画布凹多边形实时填色预览，并同步写入桌面 SVG / 2D 工程图与 Affinity 直导底层 `01_Silhouette`；支持可见线 / 外轮廓 / 圆角线独立改色、深色/浅灰两套独立配色、6 个最近使用 + 6 个最喜欢收藏、一键保存/套用自定义配色方案、全面板 HEX 输入及鼠标悬停色块直接 `Ctrl+C / Ctrl+V` 复制粘贴色值。
     - **逐张线稿独立配色绑定**：左侧每张线稿独立保存各自的配色与背景，点击切换自动回溯，多选批量导出互不串色。
     - **全新极简 UI 与三大实证修复**：融合胶囊单层控件、无分割线悬浮卡片、极细不遮挡滚动条、护眼浅灰画板、左侧拉宽自动切换两列响应式网格与细腻大占比缩略图；同步修复着色背景预览像素级对齐、Affinity 导出线宽精准匹配预览、以及批量导出严格 3D 真实毫米 1:1 同比例对齐。

---

## 界面与效果预览

### 0. v2.1.0 重大升级：全新极简无分割线工作台 · 轮廓实时填色 · 双列独立配色画廊

| 中文界面（融合胶囊 · 轮廓实时填色 · 左侧两列独立配色） | English UI（Unified Capsules · Live Silhouette Fill · Per-Card Colors） |
| :---: | :---: |
| ![v2.1.0 中文工作台](screenshots/v210-studio-zh.jpg) | ![v2.1.0 English Studio](screenshots/v210-studio-en.jpg) |

### 1. v2.0.0 底层引擎：单条闭合外轮廓一键填色 & 多零件轮廓重构 & Plasticity 材质色联动

| Affinity 实拍：正视 / 等轴测 / 顶视三视角在底层 `01_Silhouette` 单条闭合曲线上一键填底色（零漏色、不遮挡内线） |
| :---: |
| ![v2.0.0 单条闭合外轮廓一键填色实拍](screenshots/v200-closed-silhouette-fill-showcase.jpg) |

| 254 零件复杂装配体整体最外轮廓升级前后对比（左：v1.9.6 零件级错乱 / 右：v2.0.0 整体模型唯一外轮廓） |
| :---: |
| ![v2.0.0 整体外轮廓升级前后对比](screenshots/v200-outer-before-after-1600.png) |

| 关闭「启用颜色」：02 与 03 统一为深黑色 1.8 粗细 | 开启「启用颜色」：02 与 03 保持 1.8 一致粗细并继承 Plasticity 零件材质色 |
| :---: | :---: |
| ![关闭启用颜色统一深黑线宽](screenshots/v200-mono-unified-1600.png) | ![开启启用颜色继承Plasticity材质色](screenshots/v200-plasticity-material-color-1600.png) |

### 1. Affinity 三层嵌套打组 & 精确圆角/最外轮廓分离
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
前往 [Releases 页面](https://github.com/qilahuke001/plastiline/releases) 下载最新 `plastiline-v2.0.2-win64.exe`，双击即可运行（无需安装 Rust）。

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
3. **3-Level Nested Affinity Layer Grouping & Bottom-Pinned `01_Silhouette` (Upgraded in v2.0.0)**:
   - **Single View**: Layers are stacked top-to-bottom as `02_Sharp_Edges` → `03_Smooth_Tangent` → `04_Hidden_Dashed` → **`01_Silhouette` (bottom layer)**. Because `01_Silhouette` sits at the bottom as a single truly closed curve, you can apply a solid fill or clipping mask in Affinity in one click without ever covering internal structural linework.
   - **Multi-View (2–9 Standard Views)**: Builds an exact 3-level nested hierarchy — **Overall Group (`PLASTILINE_MultiView`) → Per-View Group (`View_Front`, `View_Right`, …, each containing its own `00_Shaded_Background`) → Per-Layer Line Groups** — so you can scale everything together, reposition any single view independently, and fine-tune each line layer inside it.
4. **Whole-Model Single Closed Outer Silhouette & Plasticity Material Color Sync (New in v2.0.0)**:
   - **Whole-Assembly Outermost Perimeter**: Fixes multi-body (250+ parts) silhouette misdetection by strictly keeping only the single outermost contour around the entire assembly, moving internal part overlaps, circular cutouts, and narrow inter-part through-gaps into internal line groups.
   - **Zero-Break Single Closed Vector Loop**: Repairs fine serrated fin and concave-corner gaps and merges hundreds of fragmented open segments into **one continuous closed curve** (`Z`-closed in SVG, natively closed in Affinity) ready for instant solid fill across any 3D angle.
   - **Unified `02` / `03` Stroke Weight + Plasticity Material Colors**: `02_Sharp_Edges` and `03_Smooth_Tangent` now share an identical stroke weight (`1.8` default). With **Use colors** OFF, both render in uniform dark black (`#18181B`); with **Use colors** ON, both keep the exact same `1.8` weight while automatically adopting each part's Plasticity material color.
   - **Complete 2D Engineering Sheet Title Blocks & Text in Affinity (Fixed in v2.0.1)**: Exporting `ISO A3 / A4` or `ANSI B / A` 4-view engineering sheets to Affinity now opens the full layered SVG with `00_Sheet_Frame` borders, zone ticks (`1–6` / `A–D`), view labels, and editable title block text intact, alongside v2.0.0 bottom-pinned `01_Silhouette` and Plasticity material color toggle support.
   - **Plasticity Isolate Mode Detection & Safe Busy-Command Auto-Wait (New in v2.0.2)**: When Plasticity is in Isolate Mode (`.`) with nothing selected, PLASTILINE automatically detects and captures only the isolated bodies on screen (while still prioritizing explicit selection when a single body is picked). If Plasticity has an unconfirmed interactive command open (e.g. `move-item`), PLASTILINE now displays a friendly 10-second countdown and automatically resumes once you confirm or cancel in Plasticity.
   - **2D Engineering Sheet Per-View Nested Grouping & Single Closed Outer Silhouettes (New in v2.0.3)**: `ISO A3 / A4` and `ANSI B / A` 4-view engineering sheets now follow the same 3-level nested hierarchy (`PLASTILINE_Sheet_Views` → `View_Front` / `View_Left` / `View_Top` / `View_Isometric` → bottom-pinned `01_Silhouette`, `04_Hidden_Dashed`, `03_Smooth_Tangent`, `02_Sharp_Edges`), with each of the 4 views independently merged into **one single `Z`-closed outer silhouette curve** for instant per-view solid fill in Affinity while keeping `00_Sheet_Frame` borders and title block text intact.
   - **Full Color Studio, Per-Sketch Style Binding, Borderless UI Redesign & True 1:1 3D mm Batch Export (Major Upgrade in v2.1.0)**:
     - **Outer Silhouette Fill & Color Studio**: Live concave-polygon silhouette fill preview synced directly to SVG, 2D Engineering Sheets, and Affinity direct push; independent custom colors for Visible / Silhouette / Smooth lines; separate Dark vs Light-Gray palettes; 6 Recent + 6 Favorite fill swatches; one-click Custom Color Presets; inline & popup HEX input plus hover `Ctrl+C / Ctrl+V` clipboard copy/paste on every color swatch.
     - **Per-Sketch Independent Color Styles**: Every saved sketch in the left gallery remembers its own colors, fill, and canvas background—switching cards restores its exact look, and multi-select batch exports preserve each sketch's individual colors.
     - **Borderless Modern UI & Key Fixes**: Unified single-box `[swatch | width]` capsules, divider-free floating cards, slim non-overlapping scrollbars, eye-care light-gray canvas, responsive 1-to-2-column gallery grid with crisp fine-line thumbnails, plus pixel-accurate shaded background preview alignment, exact preview-matched Affinity stroke weights, and true 1:1 physical millimeter scale across batch-exported views.

---

## What's New in v2.1.0 (Visual Showcase)

| English UI — Unified Capsules, Live Silhouette Fill & 2-Column Per-Sketch Gallery | Chinese UI — 融合胶囊、轮廓实时填色与双列独立配色画廊 |
| :---: | :---: |
| ![v2.1.0 English Studio](screenshots/v210-studio-en.jpg) | ![v2.1.0 Chinese Studio](screenshots/v210-studio-zh.jpg) |

## What's New in v2.0.0 (Core Silhouette Engine)

| One-Click Solid Fill in Affinity on Bottom-Pinned Single Closed `01_Silhouette` (Front / Iso / Top Views) |
| :---: |
| ![v2.0.0 Closed Silhouette One-Click Fill Showcase](screenshots/v200-closed-silhouette-fill-showcase.jpg) |

| 254-Part Assembly Whole-Model Outermost Silhouette: v1.9.6 (Left) vs v2.0.0 (Right) |
| :---: |
| ![v2.0.0 Whole-Model Outer Silhouette Before and After](screenshots/v200-outer-before-after-1600.png) |

| Use Colors OFF: Unified Dark Black (`#18181B`) & 1.8 Weight | Use Colors ON: Same 1.8 Weight + Plasticity Part Material Colors |
| :---: | :---: |
| ![Use Colors OFF](screenshots/v200-mono-unified-1600.png) | ![Use Colors ON](screenshots/v200-plasticity-material-color-1600.png) |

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

Download the pre-built Windows executable (`plastiline-v2.0.2-win64.exe`) from the [Releases](https://github.com/qilahuke001/plastiline/releases) page, or build from source:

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
