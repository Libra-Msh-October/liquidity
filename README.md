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

### 快速开始

```bash
# 交互式演示
cargo run -p liquidity-demo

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

### 测试

```bash
cargo test -p liquidity
cargo clippy --workspace --all-targets -- -D warnings
```

### 许可

MIT 或 Apache-2.0，任选其一。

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

### Quick start

```bash
# Interactive demo
cargo run -p liquidity-demo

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

### Tests

```bash
cargo test -p liquidity
cargo clippy --workspace --all-targets -- -D warnings
```

### License

MIT or Apache-2.0, at your option.

