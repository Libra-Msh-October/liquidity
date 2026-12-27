# liquidity

[中文](#中文) · [English](#english)

[![crates.io](https://img.shields.io/crates/v/liquidity.svg)](https://crates.io/crates/liquidity)
[![docs.rs](https://img.shields.io/docsrs/liquidity)](https://docs.rs/liquidity)
[![GitHub](https://img.shields.io/badge/GitHub-liquidity-181717?logo=github)](https://github.com/Libra-Msh-October/liquidity)

---

<a name="中文"></a>

## 中文

Apple 风格 **Liquid Glass** 的 Rust 渲染库：基于 `wgpu` 的折射、磨砂、边缘光、液态融合与解析弹簧，**不绑定任何 UI 框架**。给一块内容纹理和若干玻璃形状，它把玻璃画在上面——桌面（Windows / macOS / Linux）与浏览器（WebGPU / WebGL2）同一套代码。

- 仓库：<https://github.com/Libra-Msh-October/liquidity.git>
- crates.io：<https://crates.io/crates/liquidity>
- 文档站：<https://docs.rs/liquidity>

![Dock 场景：按钮与 Dock 的玻璃折射、磨砂与边缘光](example-dock.png)

<div align="center">

七种材质（亚克力 / 磨砂 / 烟熏 / 水晶 / 霜面） · 流体四帧 · 液颈融合

![七种材质](materials.png)
![流体四帧](flow.gif)
![液颈融合](merge.png)

</div>

### 特性

- **光学保真**：squircle 斜面折射（Snell，η≈1.5）+ 逐通道色散；折射位移在轮廓带内最强，中心保持清晰。
- **内容在液体下**：折射贯穿整个玻璃体，叠加强流场 warp，玻璃下的界面内容被整体拉伸、扭曲、流动，而不只是边缘动。
- **磨砂**：模糊半径由材质 `frost` 驱动，并按 `frame.scale` 换算成像素；每个 z 层从累积背景重新模糊。
- **边缘光**：取自被折射背景的自身颜色，外圈一条锐利亮线，配内侧 rim 阴影。
- **流体表面**：时间驱动的流场缓慢扰动整块玻璃的采样坐标；指针按压/拖拽会产生向外扩散的涟漪。
- **材质**：`regular` / `clear` / `tinted` / `clear_bar` / `identity`，以及 acrylic / frosted / smoked / crystal / frost。
- **液态融合**：同一容器内的形状用 smooth-union 距离场，靠近时长出液颈并融合，分离时断开。
- **动效**：可中途打断的解析弹簧；`EMERGE`/`RECEDE`、展开/收起、按压反馈。
- **无障碍**：Reduce Motion、Reduce Transparency、Increase Contrast。
- **UI 组件层**：`liquidity::ui` 提供 toolbar / dock / sidebar / dialog / popover / focus ring 布局，组件角色、主题色、焦点顺序、点击与长按状态；这是后续接 egui、Tauri、Web 组件的共同基础。
- **桌面组件库**：`liquidity-egui` 提供按钮、滑杆、开关、标签页、列表行、搜索栏、工具栏与 Dock；`liquidity::desktop` 统一后端选择、sRGB 格式与 DPI 缩放。

### 快速开始

```bash
# 交互式演示
cargo run -p liquidity-demo

# egui 桌面组件演示（真实图片背景，可传图片路径）
cargo run -p liquidity-egui-demo
cargo run -p liquidity-egui-demo -- path/to/wallpaper.png

# 纯前端 Liquid Glass Lab
start web/liquid-glass.html

# 无头渲染
cargo run -p liquidity-snapshot -- out.png dock 1200 800
cargo run --release -p liquidity-snapshot -- materials.png materials 1200 800
cargo run --release -p liquidity-snapshot -- flow.gif flow 900 700
cargo run --release -p liquidity-snapshot -- merge.png merge 1000 600
```

### 核心 API

```rust
use liquidity::{Color, Frame, Glass, Material, Rect, Renderer, Scene, Shape};

let mut scene = Scene::new();
let toolbar = scene.add_container(14.0, 0);
for i in 0..3 {
    scene.add(Glass::new(Rect::new(24.0 + 60.0 * i as f32, 24.0, 52.0, 52.0))
        .interactive(true).container(toolbar));
}

let mut renderer = Renderer::new(&device, surface_format);
let animating = scene.update(dt);
renderer.render(&device, &queue, &mut encoder, &Frame {
    content: &content_view,
    target: &target_view,
    size: (width, height),
    scale: scale_factor,
    content_changed: true,
}, &scene);
```

### UI API

```rust
use liquidity::ui::{UiLayout, UiState, UiTheme};
use liquidity::{Scene, Shape};

let theme = UiTheme::default();
let mut scene = Scene::new();
let dock = UiLayout::dock_themed(1080.0, 760.0, 5, 88.0, theme);
let container = scene.add_container(24.0, 0);
for item in &dock.items {
    scene.add(
        liquidity::Glass::new(item.rect)
            .shape(Shape::Rounded(item.corner_radius))
            .material(theme.glass_for(&item.role))
            .container(container),
    );
}

let mut state = UiState::default();
state.set_focused(true);
state.begin_press();
```

`UiLayout` 负责布局和焦点顺序，`UiState` 负责 hover / press / focus / selected / long-press，`UiTheme` 负责玻璃材质和主题色。三者都不绑定具体 UI 框架。

### 桌面组件

`liquidity-egui` 提供一套可直接使用的桌面玻璃组件，全部基于 `GlassPainter`：

- `GlassUi::button` / `primary_button` / `icon_button` — 玻璃按钮
- `GlassUi::slider` — 玻璃滑杆（拖动/点击改值）
- `GlassUi::toggle` — 玻璃开关
- `GlassUi::tabs` — 分段标签页
- `GlassUi::list_row` — 玻璃列表行
- `GlassUi::search_bar` — 玻璃搜索栏
- `GlassUi::toolbar` / `dock` — 玻璃工具栏与 Dock
- `GlassUi::card` — 玻璃内容卡片
- `GlassUi::menu` — 玻璃下拉菜单
- `GlassUi::tooltip` — 玻璃提示
- `GlassUi::dialog` — 玻璃对话框（标题 + 内容 + 操作）
- `GlassUi::progress_bar` — 玻璃进度条
- `GlassUi::segmented` / `button_group` — 分段控件与按钮组

`liquidity::desktop` 提供桌面集成辅助：`preferred_backends()`（Vulkan / Metal / DX12 / GL 回退）、`create_instance()`、`init_device()`（适配器 + 设备 + 队列）、`pick_surface_format()`（优先 sRGB）、`configure_surface()`、`surface_config()`、`render_scale()`（DPI 缩放）与 `resize()`。

### 测试

```bash
cargo test -p liquidity
cargo clippy --workspace --all-targets -- -D warnings
```

### 许可

MIT 或 Apache-2.0，任选其一。

### 后续开发路线

- **UI 框架接入**：把 `liquidity::ui` 的状态接到 `liquidity-egui`、Tauri 和 Web 组件；先统一 dock、toolbar、popover、dialog 的行为。
- **组件库**：在 `ui` 上继续补 switch、segmented control、list row、tab bar、tooltip、sheet。
- **内容层分离**：把文字、图标、图片内容与玻璃层明确分层，避免把文字直接压在动态背景上。
- **主题系统**：补 light / dark、材质预设、无障碍对比检查，并让 Web 和原生端共用同一套主题定义。
- **性能与批处理**：继续压 blur / refraction 成本，补小元素合批和动态分辨率策略。

---

<a name="english"></a>

## English

An Apple-style **Liquid Glass** rendering library for Rust, built on `wgpu`: refraction, frost, rim light, liquid merging, and analytic springs, with **no UI framework lock-in**. Give it a content texture and a set of glass shapes; it draws the glass on top — on desktop (Windows / macOS / Linux) and the browser (WebGPU / WebGL2) from the same codebase.

- GitHub: <https://github.com/Libra-Msh-October/liquidity.git>
- crates.io: <https://crates.io/crates/liquidity>
- docs.rs: <https://docs.rs/liquidity>

![Dock scene: glass refraction, frost and rim light over icons](example-dock.png)

<div align="center">

Materials · fluid frames · liquid merging

![Materials](materials.png)
![Fluid frames](flow.gif)
![Liquid merging](merge.png)

</div>

### Features

- **Optically faithful**: squircle bevel refraction (Snell, η≈1.5) with per-channel dispersion; strongest at the rim, clear in the centre.
- **Content under liquid**: refraction bends the whole glass body, then a flowing warp stretches and twists the content beneath it.
- **Frost**: blur radius is driven by the material `frost` value and scaled by `frame.scale`.
- **Rim light**: a sharp outer highlight plus an inner rim shadow, tinted by the refracted background.
- **Fluid surface**: a time-driven flow field perturbs the glass sampling coordinates; pointer pressure creates ripples.
- **Materials**: `regular` / `clear` / `tinted` / `clear_bar` / `identity`, plus acrylic / frosted / smoked / crystal / frost.
- **Liquid merging**: smooth-union SDF merges nearby shapes and breaks them apart cleanly.
- **Motion**: interruptible analytic springs; `EMERGE`/`RECEDE`, expand/collapse, press feedback.
- **Accessibility**: Reduce Motion, Reduce Transparency, Increase Contrast.
- **UI component layer**: `liquidity::ui` provides toolbar / dock / sidebar / dialog / popover / focus-ring layouts plus component roles, theming, focus order, press and long-press state. It is the shared base for egui, Tauri and Web components.
- **Desktop component library**: `liquidity-egui` provides buttons, sliders, toggles, tabs, list rows, search bars, toolbars and docks; `liquidity::desktop` centralises backend selection, sRGB formats and DPI scaling.

### Quick start

```bash
# Interactive demo
cargo run -p liquidity-demo

# egui desktop component demo (real image backdrop; pass an image path)
cargo run -p liquidity-egui-demo
cargo run -p liquidity-egui-demo -- path/to/wallpaper.png

# Web Liquid Glass Lab
start web/liquid-glass.html

# Headless render
cargo run -p liquidity-snapshot -- out.png dock 1200 800
cargo run --release -p liquidity-snapshot -- materials.png materials 1200 800
cargo run --release -p liquidity-snapshot -- flow.gif flow 900 700
cargo run --release -p liquidity-snapshot -- merge.png merge 1000 600
```

### Core API

```rust
use liquidity::{Color, Frame, Glass, Material, Rect, Renderer, Scene, Shape};

let mut scene = Scene::new();
let toolbar = scene.add_container(14.0, 0);
for i in 0..3 {
    scene.add(Glass::new(Rect::new(24.0 + 60.0 * i as f32, 24.0, 52.0, 52.0))
        .interactive(true).container(toolbar));
}

let mut renderer = Renderer::new(&device, surface_format);
let animating = scene.update(dt);
renderer.render(&device, &queue, &mut encoder, &Frame {
    content: &content_view,
    target: &target_view,
    size: (width, height),
    scale: scale_factor,
    content_changed: true,
}, &scene);
```

### UI API

```rust
use liquidity::ui::{UiLayout, UiState, UiTheme};
use liquidity::{Scene, Shape};

let theme = UiTheme::default();
let mut scene = Scene::new();
let dock = UiLayout::dock_themed(1080.0, 760.0, 5, 88.0, theme);
let container = scene.add_container(24.0, 0);
for item in &dock.items {
    scene.add(
        liquidity::Glass::new(item.rect)
            .shape(Shape::Rounded(item.corner_radius))
            .material(theme.glass_for(&item.role))
            .container(container),
    );
}

let mut state = UiState::default();
state.set_focused(true);
state.begin_press();
```

`UiLayout` handles layout and focus order, `UiState` handles hover / press / focus / selected / long-press, and `UiTheme` maps roles to glass materials. None of them depend on a specific UI toolkit.

### Desktop components

`liquidity-egui` ships a ready-to-use set of desktop glass components on top of `GlassPainter`:

- `GlassUi::button` / `primary_button` / `icon_button` — glass buttons
- `GlassUi::slider` — glass slider (drag or click to change)
- `GlassUi::toggle` — glass switch
- `GlassUi::tabs` — segmented tab bar
- `GlassUi::list_row` — glass list row
- `GlassUi::search_bar` — glass search bar
- `GlassUi::toolbar` / `dock` — glass toolbar and dock
- `GlassUi::card` — glass content card
- `GlassUi::menu` — glass dropdown menu
- `GlassUi::tooltip` — glass tooltip
- `GlassUi::dialog` — glass dialog (title + body + actions)
- `GlassUi::progress_bar` — glass progress bar
- `GlassUi::segmented` / `button_group` — segmented control and button group

`liquidity::desktop` provides desktop integration helpers: `preferred_backends()` (Vulkan / Metal / DX12 / GL fallback), `create_instance()`, `init_device()` (adapter + device + queue), `pick_surface_format()` (prefers sRGB), `configure_surface()`, `surface_config()`, `render_scale()` (DPI scaling) and `resize()`.

### Tests

```bash
cargo test -p liquidity
cargo clippy --workspace --all-targets -- -D warnings
```

### License

MIT or Apache-2.0, at your option.

### Development roadmap

- **UI framework adapters**: wire `liquidity::ui` into `liquidity-egui`, Tauri and Web components; unify dock, toolbar, popover and dialog behaviour first.
- **Component library**: add switch, segmented control, list row, tab bar, tooltip and sheet on top of `ui`.
- **Content layer separation**: keep text, icons and images on an opaque content layer instead of sitting directly on a moving background.
- **Theming**: add light / dark themes, material presets, accessibility contrast checks and shared theme definitions across web and native.
- **Performance**: keep reducing blur / refraction cost, add batching for small elements and adaptive-resolution strategies.

