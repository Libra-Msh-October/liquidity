# liquidity

Apple 风格 **Liquid Glass** 的 Rust 渲染库：基于 `wgpu` 的折射、磨砂、边缘光、液态融合与解析弹簧，**不绑定任何 UI 框架**。给一块内容纹理和若干玻璃形状，它把玻璃画在上面——桌面（Windows / macOS / Linux）与浏览器（WebGPU / WebGL2）同一套代码。

参考 Apple 的 Human Interface Guidelines 与 `liquid-rust` 公开的技术路线（SDF 玻璃组、Snell 折射、模糊金字塔、解析弹簧），但代码全部自研。README 明确致谢，不复制其实现。

仓库地址：<https://github.com/Libra-Msh-October/liquidity.git>

![Dock 场景：按钮与 Dock 的玻璃折射、磨砂与边缘光](example-dock.png)

<div align="center">

七种材质（亚克力 / 磨砂 / 烟熏 / 水晶 / 霜面） · 流体四帧 · 液颈融合

![七种材质](materials.png)
![流体四帧](flow.png)
![液颈融合](merge.png)

</div>

## 特性

- **光学保真**：squircle 斜面折射（Snell，η≈1.5）+ 逐通道色散；折射位移在轮廓带内最强，中心保持清晰。
- **内容在液体下**：折射贯穿整个玻璃体（弯折从中心 0 增到边缘最大），叠加强流场 warp，玻璃下的界面内容被整体拉伸、扭曲、流动，而不只是边缘动。
- **磨砂**：模糊半径由材质 `frost` 驱动，并按 `frame.scale` 换算成像素；每个 z 层从累积背景重新模糊。clear 玻璃保持近乎全透，regular 玻璃为厚磨砂，减少“一览而尽”的透明感。
- **边缘光**：取自被折射背景的自身颜色，外圈一条锐利亮线，配内侧 rim 阴影。
- **流体表面**：时间驱动的流场缓慢扰动整块玻璃的采样坐标，玻璃下的画面像在液体下流动；指针按压/拖拽会产生向外扩散的涟漪。材质用 `flow` / `ripple` 控制。
- **材质**：`regular` / `clear` / `tinted` / `clear_bar` / `identity`，加 `acrylic`（亚克力板）、`frosted`（磨砂）、`smoked`（烟熏）、`crystal`（水晶）、`frost`（霜面），由厚度、内芯、流动、gloss 组合；另有 iOS 27 透明度滑条。
- **液态融合**：同一容器内的形状用 smooth-union 距离场，靠近时长出液颈并融合，分离时断开。
- **动效**：Apple `duration`/`bounce` 语义的解析弹簧，可中途打断；`EMERGE`/`RECEDE`、展开/收起、按压反馈。
- **无障碍**：Reduce Motion（保留动效、去掉回弹）、Reduce Transparency（不透明填充 + 重模糊）、Increase Contrast。
- **全平台自绘**：不依赖 `NSGlassEffectView`、Mica 等系统材质，四端观感一致。

## 快速开始

```bash
# 交互式演示（拖拽透镜、空格 morph 菜单、F 展开、G 循环七种材质、D/R/C/M/P 主题与无障碍、1/2/3 透明度）
cargo run -p liquidity-demo

# 纯前端 Liquid Glass Lab（零依赖，可直接用浏览器打开）
start web/liquid-glass.html

# 无头渲染一张场景图（用于像素校准）
cargo run -p liquidity-snapshot -- out.png dock 1200 800
# 多材质对比 / 流体四帧 / 液颈融合
cargo run --release -p liquidity-snapshot -- ui.png ui 1200 800
cargo run --release -p liquidity-snapshot -- materials.png materials 1200 800
cargo run --release -p liquidity-snapshot -- flow.png flow 900 700
cargo run --release -p liquidity-snapshot -- merge.png merge 1000 600
cargo run --release -p liquidity-snapshot -- couple.png couple 1000 700
```

## 核心 API

```rust
use liquidity::{Color, Frame, Glass, Material, Rect, Renderer, Scene, Shape};

let mut scene = Scene::new();
let toolbar = scene.add_container(14.0, 0);          // 容器：形状在 14pt 内开始互相弯曲
for i in 0..3 {
    scene.add(Glass::new(Rect::new(24.0 + 60.0 * i as f32, 24.0, 52.0, 52.0))
        .interactive(true).container(toolbar));
}
scene.add(Glass::new(Rect::new(300.0, 24.0, 110.0, 52.0))
    .material(Material::tinted(Color::BLUE)).interactive(true));

let mut renderer = Renderer::new(&device, surface_format);   // 一次
// 每帧：
let animating = scene.update(dt);                            // false => 停渲染
renderer.render(&device, &queue, &mut encoder, &Frame {
    content: &content_view,    // 你的 UI/内容，与 target 同尺寸
    target: &target_view,
    size: (width, height),
    scale: scale_factor,       // 像素/点
    content_changed: true,
}, &scene);
```

交互：`scene.pointer_down/move/up(point)`；展开/收起用 `expand_from`/`collapse_into`，morph 用 `morph_from`/`shrink_into`。

**玻璃在玻璃上**：`renderer.render_layers(...)` 按 z 分层合成。每一层输出累积颜色与表面状态（法线 / 高度 / 覆盖），下一层从累积背景重新模糊，并把下层的法线、高度和厚度叠加进自身折射场；上层边缘、磨砂和高光因此会响应下层轮廓与移动。`render(...)` 与分层路径共用同一管线，单多层行为一致。

## 项目结构

- `liquidity/` — 核心引擎（`scene` / `glass` / `material` / `shape` / `motion` / `renderer` + WGSL）。
- `liquidity-egui/` — egui 接入层与 `GlassPanel` / `GlassButton`。
- `liquidity-demo/` — winit + wgpu 交互演示。
- `liquidity-snapshot/` — 无头渲染到 PNG，用于像素校准与基准。
- `web/` — wasm-bindgen 封装与 showcase 页面。

## 测试

```bash
cargo test -p liquidity        # 弹簧、材质、场景、SDF、WGSL 校验（naga）
cargo clippy --workspace --all-targets -- -D warnings
```

## 性能

`liquidity-snapshot` 的 `bench` 场景（49 块玻璃 + 容器融合 + 3 层 glass-on-glass，1206×2622 @3x）在本机 release 构建下约 **29.4 ms/帧**。每个 z 层都会基于当前累积背景按材质半径重新生成模糊，因此层数和 `frost` 都会增加模糊成本；玻璃 pass 用 scissor 只画当前层玻璃并集，层间颜色与表面状态通过纹理传递。

作为参照，`liquid-rust` 公开的约 0.7 ms/帧是在 RTX 3060 Ti 上、8 组玻璃、0.7 ms GPU 时间测得的；硬件、场景与统计口径都不同，只作量级参考。

## 平台

- Native：wgpu 自动选择 Vulkan（Windows/Linux）、Metal（macOS）、DX12，可回退 OpenGL。
- Web：WebGPU 优先，WebGL2 回退（浏览器端按你的要求默认 WebGL）。

## 致谢与参考

- Apple Human Interface Guidelines（Materials / Color / Typography / Accessibility）。
- `liquid-rust`（crates.io）公开的 README 技术路线：SDF 玻璃组、折射+色散、模糊金字塔、解析弹簧。本库不复用其代码。
- 参数化方法与数值为自研经验拟合，文档中已注明 Apple 未公开具体折射公式。

## 许可

MIT 或 Apache-2.0，任选其一。

