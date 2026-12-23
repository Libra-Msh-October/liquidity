//! `liquidity` — Apple-style Liquid Glass rendering engine for wgpu.
//!
//! Give it a texture of your content and a list of glass shapes; it draws the
//! glass on top: refraction through a squircle bevel with dispersion, frost, a
//! lit rim, liquid merging and analytic springs. Works in any wgpu project,
//! native or WebGPU, with no UI framework in sight.

pub mod color;
pub mod desktop;
pub mod glass;
pub mod material;
pub mod motion;
pub mod rect;
pub mod renderer;
pub mod scene;
pub mod shape;
pub mod ui;

pub use color::{contrast_ratio, Color};
pub use glass::{ContainerId, Glass, GlassId};
pub use material::Material;
pub use motion::{Spring, SpringRect, SpringValue};
pub use rect::Rect;
pub use renderer::{Frame, Renderer, MAX_GLASSES};
pub use scene::{Appearance, Scene};
pub use shape::{sd_round_box, sd_shape, Shape};
pub use ui::{UiItem, UiLayout, UiLayoutKind, UiRole, UiState, UiTheme};
