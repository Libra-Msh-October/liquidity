//! UI-level helpers on top of the glass scene.
//!
//! `Scene` is intentionally low-level: it knows glass, springs, containers
//! and hit testing, but not layout, focus order or component vocabulary. This
//! module adds the small amount of UI state a host needs to build a real
//! interface without coupling the renderer to any particular UI toolkit.
//!
//! The layout helpers are resolution-independent. Build them in points, then
//! scale the points into the current surface with [`UiLayout::scale`]. The
//! component constructors return [`crate::Glass`] values; add them to a [`Scene`],
//! usually inside a container when they belong to the same dock or toolbar.
//!
//! ```no_run
//! use liquidity::ui::{UiTheme, UiLayout};
//! use liquidity::{Glass, Material, Rect, Scene, Shape};
//!
//! let theme = UiTheme::default().with_accent([0.05, 0.72, 1.0, 1.0]);
//! let mut scene = Scene::new();
//!
//! let dock = UiLayout::dock(1080.0, 760.0, 5, 88.0);
//! let container = scene.add_container(24.0, 0);
//! for item in &dock.items {
//!     scene.add(
//!         Glass::new(item.rect)
//!             .shape(Shape::Rounded(item.corner_radius))
//!             .material(theme.glass_for(&item.role))
//!             .container(container),
//!     );
//! }
//!
//! let focus_ring = UiLayout::focus_ring(dock.items[0].rect, 3.0);
//! scene.add(
//!     Glass::new(focus_ring.rect)
//!         .shape(Shape::Rounded(focus_ring.corner_radius))
//!         .material(Material::tinted(theme.accent))
//!         .z(8),
//! );
//! ```

use crate::color::Color;
use crate::glass::ContainerId;
use crate::material::Material;
use crate::rect::Rect;
use crate::scene::Scene;
use crate::shape::Shape;

fn srgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_srgb_u8(r, g, b, 255)
}

/// A layout item in points, ready to become a [`crate::Glass`].
#[derive(Clone, Debug)]
pub struct UiItem {
    pub id: String,
    pub rect: Rect,
    pub corner_radius: f32,
    pub role: UiRole,
    pub theme: UiTheme,
    pub label: Option<String>,
    pub hint: Option<String>,
    pub disabled: bool,
}

/// Visual role of a glass component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiRole {
    Toolbar,
    Dock,
    Button,
    PrimaryButton,
    IconButton,
    Card,
    Popover,
    Menu,
    Selection,
    FocusRing,
}

/// Interaction state for one logical UI component.
#[derive(Clone, Copy, Debug, Default)]
pub struct UiState {
    pub hovered: bool,
    pub pressed: bool,
    pub focused: bool,
    pub selected: bool,
    long_press_seconds: f32,
}

impl UiState {
    /// Update hover and press state from the pointer. `point` is in points.
    pub fn update_pointer(&mut self, point: [f32; 2], rect: Rect, pointer_down: bool) {
        self.hovered = rect.contains(point[0], point[1]);
        self.pressed = self.hovered && pointer_down;
    }

    /// Long-press intent, in seconds. `dt` is the frame delta in seconds.
    pub fn advance_long_press(&mut self, active: bool, dt: f32) -> bool {
        if !active {
            self.long_press_seconds = 0.0;
            return false;
        }
        self.long_press_seconds += dt.max(0.0);
        if self.long_press_seconds >= 0.5 {
            self.long_press_seconds = 0.0;
            return true;
        }
        false
    }
}

/// A tiny point-space layout for a common glass UI component.
#[derive(Clone, Debug)]
pub struct UiLayout {
    pub kind: UiLayoutKind,
    pub rect: Rect,
    pub corner_radius: f32,
    pub items: Vec<UiItem>,
    pub focus_index: Option<usize>,
}

#[derive(Clone, Debug)]
pub enum UiLayoutKind {
    Toolbar,
    Dock,
    Sidebar,
    Dialog,
    Menu,
    FocusRing,
}

/// Colour theme used by the UI helpers.
#[derive(Clone, Copy, Debug)]
pub struct UiTheme {
    pub accent: Color,
    pub secondary: Color,
    pub text: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
}

impl Default for UiTheme {
    fn default() -> Self {
        Self {
            accent: srgb(13, 184, 255),
            secondary: srgb(107, 115, 153),
            text: srgb(245, 247, 255),
            success: srgb(51, 199, 107),
            warning: srgb(255, 184, 46),
            danger: srgb(255, 77, 92),
        }
    }
}

impl UiTheme {
    pub fn with_accent(mut self, accent: [f32; 4]) -> Self {
        self.accent = Color::from_linear(accent[0], accent[1], accent[2], accent[3]);
        self
    }

    pub fn glass_for(&self, role: &UiRole) -> Material {
        match role {
            UiRole::Toolbar | UiRole::Dock | UiRole::Card | UiRole::Popover => {
                Material::regular()
            }
            UiRole::Menu | UiRole::Selection => Material::acrylic(),
            UiRole::Button | UiRole::IconButton => Material::clear_bar(),
            UiRole::PrimaryButton => Material::tinted(self.accent),
            UiRole::FocusRing => Material::tinted(self.accent),
        }
    }

    pub fn colour_for(&self, role: &UiRole) -> Color {
        match role {
            UiRole::PrimaryButton | UiRole::FocusRing => self.accent,
            UiRole::Selection => self.secondary,
            _ => self.text,
        }
    }
}

impl UiLayout {
    fn new(kind: UiLayoutKind, rect: Rect, corner_radius: f32) -> Self {
        Self {
            kind,
            rect,
            corner_radius,
            items: Vec::new(),
            focus_index: None,
        }
    }

    /// A horizontal toolbar with evenly spaced buttons.
    pub fn toolbar(width: f32, _height: f32, count: usize, button: f32) -> Self {
        Self::toolbar_themed(width, _height, count, button, UiTheme::default())
    }

    /// A themed horizontal toolbar.
    pub fn toolbar_themed(
        width: f32,
        _height: f32,
        count: usize,
        button: f32,
        theme: UiTheme,
    ) -> Self {
        let count = count.max(1) as f32;
        let gap = (width - button * count) / (count + 1.0);
        let mut layout = Self::new(
            UiLayoutKind::Toolbar,
            Rect::new(0.0, 0.0, width, button),
            button * 0.42,
        );
        for i in 0..count as usize {
            let x = gap + (button + gap) * i as f32;
            layout.items.push(UiItem {
                id: format!("toolbar-{i}"),
                rect: Rect::new(x, 0.0, button, button),
                corner_radius: button * 0.42,
                role: if i == count as usize - 1 {
                    UiRole::PrimaryButton
                } else {
                    UiRole::IconButton
                },
                theme,
                label: None,
                hint: None,
                disabled: false,
            });
        }
        layout
    }

    /// A bottom dock with centred items.
    pub fn dock(view_width: f32, view_height: f32, count: usize, item: f32) -> Self {
        Self::dock_themed(view_width, view_height, count, item, UiTheme::default())
    }

    /// A themed bottom dock with centred items.
    pub fn dock_themed(
        view_width: f32,
        view_height: f32,
        count: usize,
        item: f32,
        theme: UiTheme,
    ) -> Self {
        let count = count.max(1) as f32;
        let gap = item * 0.22;
        let total = count * item + (count - 1.0) * gap;
        let x0 = (view_width - total) * 0.5;
        let y = view_height - item - item * 0.32;
        let mut layout = Self::new(
            UiLayoutKind::Dock,
            Rect::new(0.0, y, view_width, item),
            item * 0.34,
        );
        for i in 0..count as usize {
            layout.items.push(UiItem {
                id: format!("dock-{i}"),
                rect: Rect::new(x0 + (item + gap) * i as f32, y, item, item),
                corner_radius: item * 0.34,
                role: UiRole::Dock,
                theme,
                label: None,
                hint: None,
                disabled: false,
            });
        }
        layout
    }

    /// A vertical sidebar with inset rows.
    pub fn sidebar(x: f32, y: f32, width: f32, height: f32, rows: usize, row_height: f32) -> Self {
        Self::sidebar_themed(x, y, width, height, rows, row_height, UiTheme::default())
    }

    /// A themed vertical sidebar with inset rows.
    pub fn sidebar_themed(
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        rows: usize,
        row_height: f32,
        theme: UiTheme,
    ) -> Self {
        let rows = rows.max(1) as f32;
        let gap = (height - rows * row_height) / (rows + 1.0);
        let mut layout = Self::new(
            UiLayoutKind::Sidebar,
            Rect::new(x, y, width, height),
            width * 0.18,
        );
        for i in 0..rows as usize {
            let yy = y + gap + (row_height + gap) * i as f32;
            layout.items.push(UiItem {
                id: format!("sidebar-{i}"),
                rect: Rect::new(x, yy, width, row_height),
                corner_radius: row_height * 0.34,
                role: UiRole::Button,
                theme,
                label: None,
                hint: None,
                disabled: false,
            });
        }
        layout
    }

    /// A centred dialog with an action row.
    pub fn dialog(view_width: f32, view_height: f32, width: f32, height: f32) -> Self {
        Self::dialog_themed(view_width, view_height, width, height, UiTheme::default())
    }

    /// A themed centred dialog with an action row.
    pub fn dialog_themed(
        view_width: f32,
        view_height: f32,
        width: f32,
        height: f32,
        theme: UiTheme,
    ) -> Self {
        let x = (view_width - width) * 0.5;
        let y = (view_height - height) * 0.5;
        let mut layout = Self::new(
            UiLayoutKind::Dialog,
            Rect::new(x, y, width, height),
            34.0,
        );
        let button_w = (width - 48.0 - 18.0) * 0.5;
        for (i, role) in [UiRole::Button, UiRole::PrimaryButton].into_iter().enumerate() {
            layout.items.push(UiItem {
                id: format!("dialog-action-{i}"),
                rect: Rect::new(x + 24.0 + (button_w + 18.0) * i as f32, y + height - 76.0, button_w, 52.0),
                corner_radius: 24.0,
                role,
                theme,
                label: None,
                hint: None,
                disabled: false,
            });
        }
        layout
    }

    /// A small popover anchored below a source rect.
    pub fn popover(source: Rect, width: f32, height: f32, view_width: f32) -> Self {
        Self::popover_themed(source, width, height, view_width, UiTheme::default())
    }

    /// A themed popover anchored below a source rect.
    pub fn popover_themed(
        source: Rect,
        width: f32,
        height: f32,
        view_width: f32,
        theme: UiTheme,
    ) -> Self {
        let x = source.x.clamp(16.0, (view_width - width - 16.0).max(16.0));
        let y = (source.y + source.h + 12.0).max(16.0);
        let mut layout = Self::new(UiLayoutKind::Menu, Rect::new(x, y, width, height), 28.0);
        for i in 0..4 {
            layout.items.push(UiItem {
                id: format!("menu-{i}"),
                rect: Rect::new(x + 16.0, y + 18.0 + i as f32 * 52.0, width - 32.0, 44.0),
                corner_radius: 18.0,
                role: UiRole::Menu,
                theme,
                label: None,
                hint: None,
                disabled: false,
            });
        }
        layout
    }

    /// A focus ring around another rect.
    pub fn focus_ring(rect: Rect, inset: f32) -> Self {
        Self::focus_ring_themed(rect, inset, UiTheme::default())
    }

    /// A themed focus ring around another rect.
    pub fn focus_ring_themed(rect: Rect, inset: f32, theme: UiTheme) -> Self {
        let r = Rect::new(
            rect.x - inset,
            rect.y - inset,
            rect.w + inset * 2.0,
            rect.h + inset * 2.0,
        );
        let mut layout = Self::new(UiLayoutKind::FocusRing, r, r.w.min(r.h) * 0.5);
        layout.items.push(UiItem {
            id: "focus-ring".into(),
            rect: r,
            corner_radius: layout.corner_radius,
            role: UiRole::FocusRing,
            theme,
            label: None,
            hint: None,
            disabled: false,
        });
        layout
    }

    /// Move the whole layout to a surface origin.
    pub fn at(mut self, x: f32, y: f32) -> Self {
        let dx = x - self.rect.x;
        let dy = y - self.rect.y;
        self.rect.x = x;
        self.rect.y = y;
        for item in &mut self.items {
            item.rect.x += dx;
            item.rect.y += dy;
        }
        self
    }

    /// Scale the whole layout by `scale`.
    pub fn scale(mut self, scale: f32) -> Self {
        let scale = scale.max(0.0);
        self.rect.x *= scale;
        self.rect.y *= scale;
        self.rect.w *= scale;
        self.rect.h *= scale;
        self.corner_radius *= scale;
        for item in &mut self.items {
            item.rect.x *= scale;
            item.rect.y *= scale;
            item.rect.w *= scale;
            item.rect.h *= scale;
            item.corner_radius *= scale;
        }
        self
    }

    /// Next item in focus order, wrapping around.
    pub fn focus_next(&mut self) -> Option<&UiItem> {
        if self.items.is_empty() {
            return None;
        }
        let next = match self.focus_index {
            Some(i) => (i + 1) % self.items.len(),
            None => 0,
        };
        self.focus_index = Some(next);
        self.items.get(next)
    }

    /// Previous item in focus order, wrapping around.
    pub fn focus_prev(&mut self) -> Option<&UiItem> {
        if self.items.is_empty() {
            return None;
        }
        let prev = match self.focus_index {
            Some(0) | None => self.items.len() - 1,
            Some(i) => i - 1,
        };
        self.focus_index = Some(prev);
        self.items.get(prev)
    }

    pub fn focused(&self) -> Option<&UiItem> {
        self.focus_index.and_then(|i| self.items.get(i))
    }

    pub fn hit_test(&self, point: [f32; 2]) -> Option<&UiItem> {
        self.items
            .iter()
            .filter(|item| !item.disabled)
            .find(|item| item.rect.contains(point[0], point[1]))
    }

    /// A round or rounded shape for a layout item.
    pub fn shape_for(item: &UiItem) -> Shape {
        Shape::Rounded(item.corner_radius.max(0.0))
    }

    /// Add every item in this layout to `scene`, optionally inside `container`.
    pub fn add_to(&self, scene: &mut Scene, container: Option<ContainerId>) -> Vec<crate::GlassId> {
        self.items
            .iter()
            .map(|item| {
                let mut glass = crate::Glass::new(item.rect)
                    .shape(Self::shape_for(item))
                    .material(item.theme.glass_for(&item.role))
                    .interactive(!item.disabled);
                if let Some(container) = container {
                    glass = glass.container(container);
                }
                scene.add(glass)
            })
            .collect()
    }
}

/// Convenience constructors for common glass UI components.
pub fn toolbar_button(id: impl Into<String>, rect: Rect) -> UiItem {
    UiItem {
        id: id.into(),
        rect,
        corner_radius: rect.w.min(rect.h) * 0.42,
        role: UiRole::IconButton,
        theme: UiTheme::default(),
        label: None,
        hint: None,
        disabled: false,
    }
}

impl UiState {
    /// Set the keyboard focus state.
    pub fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }

    /// Toggle the selected state.
    pub fn toggle_selected(&mut self) {
        self.selected = !self.selected;
    }

    /// A press starts a long-press timer.
    pub fn begin_press(&mut self) {
        self.pressed = true;
        self.long_press_seconds = 0.0;
    }

    /// A release clears the press and cancels any long-press timer.
    pub fn end_press(&mut self) {
        self.pressed = false;
        self.long_press_seconds = 0.0;
    }
}

pub fn primary_button(_id: impl Into<String>, rect: Rect, accent: Color) -> crate::Glass {
    crate::Glass::new(rect)
        .shape(Shape::Rounded(rect.w.min(rect.h) * 0.42))
        .material(Material::tinted(accent))
        .interactive(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dock_is_centred_and_scaled() {
        let layout = UiLayout::dock(1000.0, 800.0, 4, 80.0).scale(2.0);
        let first = layout.items.first().unwrap();
        let last = layout.items.last().unwrap();
        let left = first.rect.x;
        let right = 1000.0 * 2.0 - (last.rect.x + last.rect.w);
        assert!((left - right).abs() < 1.0);
        assert_eq!(layout.items.len(), 4);
        assert!(layout.items.iter().all(|item| item.rect.w == 160.0));
    }

    #[test]
    fn focus_wraps_and_hit_test_ignores_disabled_items() {
        let mut layout = UiLayout::toolbar(420.0, 720.0, 3, 96.0);
        assert_eq!(layout.focus_next().unwrap().id, "toolbar-0");
        assert_eq!(layout.focus_next().unwrap().id, "toolbar-1");
        assert_eq!(layout.focus_prev().unwrap().id, "toolbar-0");
        let point = [
            layout.items[0].rect.x + 1.0,
            layout.items[0].rect.y + 1.0,
        ];
        assert_eq!(layout.hit_test(point).unwrap().id, "toolbar-0");
        layout.items[0].disabled = true;
        assert!(layout.hit_test(point).is_none());
    }
}
