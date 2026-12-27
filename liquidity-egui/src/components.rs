//! Desktop glass components built on [`GlassPainter`].
//!
//! Every component registers a [`liquidity::Glass`] shape in the painter's
//! scene and lays out egui content in the same rectangle. The glass is
//! composited on top of egui's content texture by the renderer, so the
//! component's own text is drawn *under* the glass. For crisp labels on top of
//! the glass, draw them in a second egui pass after [`GlassPainter::render`]
//! using the rects returned by these helpers.
//!
//! All rectangles are in points, matching egui's coordinate space. Scale them
//! by the window's scale factor before handing them to the renderer.

use egui::{Align2, Color32, FontId, Id, Response, Sense, Ui, UiBuilder};
use liquidity::{Glass, Rect, Shape, UiRole, UiTheme};

use crate::GlassPainter;

fn egui_rect(rect: Rect) -> egui::Rect {
    crate::to_egui_rect(rect)
}

fn button_radius(rect: Rect) -> f32 {
    (rect.w.min(rect.h) * 0.42).clamp(8.0, 26.0)
}

fn draw_label(ui: &Ui, rect: egui::Rect, text: &str, size: f32, color: Color32) {
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(size),
        color,
    );
}

/// A set of glass components bound to one [`GlassPainter`].
pub struct GlassUi<'a> {
    painter: &'a mut GlassPainter,
    theme: UiTheme,
}

impl<'a> GlassUi<'a> {
    pub fn new(painter: &'a mut GlassPainter) -> Self {
        Self {
            painter,
            theme: UiTheme::default(),
        }
    }

    pub fn with_theme(painter: &'a mut GlassPainter, theme: UiTheme) -> Self {
        Self { painter, theme }
    }

    pub fn theme(&self) -> UiTheme {
        self.theme
    }

    pub fn set_theme(&mut self, theme: UiTheme) {
        self.theme = theme;
    }

    pub fn painter(&mut self) -> &mut GlassPainter {
        self.painter
    }

    fn glass(&mut self, rect: Rect, role: UiRole, shape: Shape, z: u32) {
        let material = self.theme.glass_for(&role);
        self.painter.scene_mut().add(
            Glass::new(rect)
                .material(material)
                .shape(shape)
                .z(z)
                .interactive(true),
        );
    }

    /// A glass button with a centred label. Returns the egui response.
    pub fn button(&mut self, ui: &mut Ui, rect: Rect, label: &str) -> Response {
        self.button_role(ui, rect, label, UiRole::Button)
    }

    /// A tinted primary button.
    pub fn primary_button(&mut self, ui: &mut Ui, rect: Rect, label: &str) -> Response {
        self.button_role(ui, rect, label, UiRole::PrimaryButton)
    }

    fn button_role(&mut self, ui: &mut Ui, rect: Rect, label: &str, role: UiRole) -> Response {
        self.glass(rect, role, Shape::Rounded(button_radius(rect)), 0);
        let er = egui_rect(rect);
        let response = ui.scope_builder(UiBuilder::new().max_rect(er), |ui| {
            ui.allocate_response(er.size(), Sense::click())
        })
        .inner;
        let color = if response.hovered() {
            Color32::from_white_alpha(255)
        } else {
            Color32::from_white_alpha(235)
        };
        draw_label(ui, er, label, 13.0, color);
        response
    }

    /// A square icon button. `icon` is drawn centred with the given font size.
    pub fn icon_button(&mut self, ui: &mut Ui, rect: Rect, icon: &str) -> Response {
        self.glass(rect, UiRole::IconButton, Shape::Rounded(button_radius(rect)), 0);
        let er = egui_rect(rect);
        let response = ui.scope_builder(UiBuilder::new().max_rect(er), |ui| {
            ui.allocate_response(er.size(), Sense::click())
        })
        .inner;
        draw_label(ui, er, icon, rect.h.min(24.0), Color32::from_white_alpha(240));
        response
    }

    /// A glass slider. Drag or click to change `value` within `range`.
    pub fn slider(
        &mut self,
        ui: &mut Ui,
        id: Id,
        rect: Rect,
        value: &mut f32,
        range: (f32, f32),
    ) -> Response {
        let (min, max) = range;
        let span = (max - min).max(f32::EPSILON);
        let t = ((*value - min) / span).clamp(0.0, 1.0);

        // Track.
        self.glass(rect, UiRole::Dock, Shape::Rounded(rect.h * 0.5), 0);

        // Thumb.
        let thumb_w = rect.h * 1.5;
        let thumb = Rect::new(
            rect.x + t * (rect.w - thumb_w),
            rect.y - (thumb_w - rect.h) * 0.5,
            thumb_w,
            thumb_w,
        );
        self.glass(thumb, UiRole::Button, Shape::Circular, 1);

        let er = egui_rect(rect);
        let response = ui.interact(er, id, Sense::click_and_drag());
        if response.dragged() || response.clicked() {
            if let Some(pos) = response.interact_pointer_pos() {
                let rel = ((pos.x - er.left()) / er.width()).clamp(0.0, 1.0);
                *value = min + rel * span;
            }
        }
        response
    }

    /// A glass toggle switch.
    pub fn toggle(&mut self, ui: &mut Ui, id: Id, rect: Rect, value: &mut bool) -> Response {
        self.glass(rect, UiRole::Dock, Shape::Rounded(rect.h * 0.5), 0);
        let t = if *value { 1.0 } else { 0.0 };
        let thumb_w = rect.h * 0.82;
        let thumb = Rect::new(
            rect.x + rect.h * 0.09 + t * (rect.w - rect.h * 0.09 * 2.0 - thumb_w),
            rect.y + rect.h * 0.09,
            thumb_w,
            thumb_w,
        );
        self.glass(thumb, UiRole::Button, Shape::Circular, 1);

        let er = egui_rect(rect);
        let response = ui.interact(er, id, Sense::click());
        if response.clicked() {
            *value = !*value;
        }
        response
    }

    /// A segmented glass tab bar. Returns the newly selected index, if any.
    #[allow(deprecated)]
    pub fn tabs(
        &mut self,
        ui: &mut Ui,
        id: Id,
        rect: Rect,
        labels: &[&str],
        selected: &mut usize,
    ) -> Option<usize> {
        if labels.is_empty() {
            return None;
        }
        // One continuous glass bar.
        self.glass(rect, UiRole::Dock, Shape::Rounded(rect.h * 0.5), 0);

        let n = labels.len() as f32;
        let seg_w = rect.w / n;
        let mut picked = None;
        for (i, label) in labels.iter().enumerate() {
            let seg = Rect::new(rect.x + seg_w * i as f32, rect.y, seg_w, rect.h);
            let er = egui_rect(seg);
            let response = ui.interact(er, Id::new((id, i)), Sense::click());
            if response.clicked() {
                *selected = i;
                picked = Some(i);
            }
            let color = if i == *selected {
                Color32::from_white_alpha(255)
            } else {
                Color32::from_white_alpha(190)
            };
            draw_label(ui, er, label, 12.0, color);
        }
        picked
    }

    /// A glass list row with a leading label.
    pub fn list_row(
        &mut self,
        ui: &mut Ui,
        id: Id,
        rect: Rect,
        label: &str,
        selected: bool,
    ) -> Response {
        let role = if selected { UiRole::Selection } else { UiRole::Button };
        self.glass(rect, role, Shape::Rounded((rect.h * 0.34).min(18.0)), 0);
        let er = egui_rect(rect);
        let response = ui.interact(er, id, Sense::click());
        let text_rect = egui::Rect::from_min_max(
            egui::pos2(er.left() + 14.0, er.top()),
            egui::pos2(er.right() - 14.0, er.bottom()),
        );
        ui.painter().text(
            text_rect.left_center(),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(13.0),
            Color32::from_white_alpha(if selected { 255 } else { 220 }),
        );
        response
    }

    /// A glass search bar. `text` is the current query.
    pub fn search_bar(
        &mut self,
        ui: &mut Ui,
        id: Id,
        rect: Rect,
        text: &str,
    ) -> Response {
        self.glass(rect, UiRole::Dock, Shape::Rounded(rect.h * 0.5), 0);
        let er = egui_rect(rect);
        let response = ui.interact(er, id, Sense::click());
        ui.painter().text(
            egui::pos2(er.left() + 16.0, er.center().y),
            Align2::LEFT_CENTER,
            if text.is_empty() { "Search" } else { text },
            FontId::proportional(13.0),
            Color32::from_white_alpha(if text.is_empty() { 150 } else { 235 }),
        );
        response
    }

    /// A glass toolbar with evenly spaced buttons. Returns one response each.
    pub fn toolbar(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        labels: &[&str],
    ) -> Vec<Response> {
        let n = labels.len().max(1) as f32;
        let gap = rect.h * 0.22;
        let btn = (rect.w - gap * (n + 1.0)) / n;
        let mut out = Vec::with_capacity(labels.len());
        for (i, label) in labels.iter().enumerate() {
            let x = rect.x + gap + (btn + gap) * i as f32;
            let r = Rect::new(x, rect.y + (rect.h - btn) * 0.5, btn, btn);
            out.push(self.button(ui, r, label));
        }
        out
    }

    /// A glass dock with evenly spaced items. Returns one response each.
    pub fn dock(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        labels: &[&str],
    ) -> Vec<Response> {
        let n = labels.len().max(1) as f32;
        let gap = rect.h * 0.20;
        let item = (rect.w - gap * (n + 1.0)) / n;
        let mut out = Vec::with_capacity(labels.len());
        for (i, label) in labels.iter().enumerate() {
            let x = rect.x + gap + (item + gap) * i as f32;
            let r = Rect::new(x, rect.y + (rect.h - item) * 0.5, item, item);
            out.push(self.button(ui, r, label));
        }
        out
    }

    /// A glass content card. `content` runs inside the card's inset area.
    pub fn card(&mut self, ui: &mut Ui, rect: Rect, content: impl FnOnce(&mut Ui)) -> Response {
        self.glass(
            rect,
            UiRole::Card,
            Shape::Rounded((rect.h * 0.10).clamp(16.0, 34.0)),
            0,
        );
        let er = egui_rect(rect);
        ui.scope_builder(UiBuilder::new().max_rect(er.shrink(16.0)), |ui| {
            content(ui);
        })
        .response
    }

    /// A glass dropdown menu. Returns the clicked index, if any.
    #[allow(deprecated)]
    pub fn menu(&mut self, ui: &mut Ui, id: Id, rect: Rect, items: &[&str]) -> Option<usize> {
        if items.is_empty() {
            return None;
        }
        self.glass(rect, UiRole::Menu, Shape::Rounded(20.0), 1);
        let row_h = rect.h / items.len() as f32;
        let mut picked = None;
        for (i, label) in items.iter().enumerate() {
            let row = Rect::new(rect.x, rect.y + row_h * i as f32, rect.w, row_h);
            let er = egui_rect(row);
            let response = ui.interact(er, Id::new((id, i)), Sense::click());
            if response.clicked() {
                picked = Some(i);
            }
            ui.painter().text(
                egui::pos2(er.left() + 14.0, er.center().y),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(13.0),
                Color32::from_white_alpha(230),
            );
        }
        picked
    }

    /// A glass tooltip.
    pub fn tooltip(&mut self, ui: &mut Ui, rect: Rect, text: &str) {
        self.glass(rect, UiRole::Popover, Shape::Rounded(rect.h * 0.5), 2);
        draw_label(ui, egui_rect(rect), text, 12.0, Color32::from_white_alpha(240));
    }

    /// Draw a plain text label. Useful for captions under sliders and bars.
    pub fn label(&mut self, ui: &Ui, pos: egui::Pos2, text: &str, size: f32) {
        ui.painter().text(
            pos,
            Align2::LEFT_TOP,
            text,
            FontId::proportional(size),
            Color32::from_white_alpha(200),
        );
    }

    /// A glass modal dialog with a title, body and action row.
    /// Returns the clicked action index, if any.
    pub fn dialog(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        title: &str,
        actions: &[&str],
        content: impl FnOnce(&mut Ui),
    ) -> Option<usize> {
        self.glass(rect, UiRole::Popover, Shape::Rounded(34.0), 3);
        let er = egui_rect(rect);
        ui.painter().text(
            egui::pos2(er.left() + 24.0, er.top() + 30.0),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(17.0),
            Color32::from_white_alpha(255),
        );
        let body = egui::Rect::from_min_max(
            egui::pos2(er.left() + 24.0, er.top() + 58.0),
            egui::pos2(er.right() - 24.0, er.bottom() - 84.0),
        );
        ui.scope_builder(UiBuilder::new().max_rect(body), |ui| content(ui));

        let n = actions.len().max(1) as f32;
        let gap = 12.0;
        let btn_w = ((rect.w - 48.0 - gap * (n - 1.0)) / n).max(40.0);
        let mut picked = None;
        for (i, label) in actions.iter().enumerate() {
            let btn = Rect::new(
                rect.x + 24.0 + (btn_w + gap) * i as f32,
                rect.y + rect.h - 68.0,
                btn_w,
                44.0,
            );
            let role = if i == actions.len() - 1 {
                UiRole::PrimaryButton
            } else {
                UiRole::Button
            };
            let response = self.button_role(ui, btn, label, role);
            if response.clicked() {
                picked = Some(i);
            }
        }
        picked
    }

    /// A glass progress bar. `value` is clamped to 0..1.
    pub fn progress_bar(&mut self, _ui: &mut Ui, rect: Rect, value: f32) {
        self.glass(rect, UiRole::Dock, Shape::Rounded(rect.h * 0.5), 0);
        let t = value.clamp(0.0, 1.0);
        if t > 0.0 {
            let fill = Rect::new(rect.x, rect.y, (rect.w * t).max(rect.h), rect.h);
            self.glass(fill, UiRole::PrimaryButton, Shape::Rounded(rect.h * 0.5), 1);
        }
    }

    /// A segmented control. Returns the newly selected index, if any.
    pub fn segmented(
        &mut self,
        ui: &mut Ui,
        id: Id,
        rect: Rect,
        labels: &[&str],
        selected: &mut usize,
    ) -> Option<usize> {
        self.tabs(ui, id, rect, labels, selected)
    }

    /// A group of buttons sharing one glass bar.
    pub fn button_group(&mut self, ui: &mut Ui, rect: Rect, labels: &[&str]) -> Vec<Response> {
        self.toolbar(ui, rect, labels)
    }
}
