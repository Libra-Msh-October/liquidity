//! Integration tests for the desktop glass components.
//!
//! These run a real egui frame against a real wgpu device, so they catch API
//! misuse and verify that each component registers the expected glass shapes.

#![allow(deprecated)]

use liquidity::Rect;
use liquidity_egui::{GlassPainter, GlassUi};

fn device() -> (wgpu::Device, wgpu::Queue) {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        compatible_surface: None,
        ..Default::default()
    }))
    .expect("adapter");
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("liquidity-egui-test"),
        ..Default::default()
    }))
    .expect("device")
}

fn run_frame(painter: &mut GlassPainter, f: impl FnOnce(&mut egui::Ui, &mut GlassUi<'_>)) {
    let ctx = egui::Context::default();
    let mut f = Some(f);
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let mut glass = GlassUi::new(painter);
        if let Some(f) = f.take() {
            f(ui, &mut glass);
        }
    });
    output.textures_delta.clear();
}

#[test]
fn button_registers_one_glass() {
    let (device, _queue) = device();
    let mut painter = GlassPainter::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    run_frame(&mut painter, |ui, glass| {
        glass.button(ui, Rect::new(10.0, 10.0, 100.0, 40.0), "OK");
    });
    assert_eq!(painter.scene().glasses().len(), 1);
}

#[test]
fn slider_registers_track_and_thumb() {
    let (device, _queue) = device();
    let mut painter = GlassPainter::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    run_frame(&mut painter, |ui, glass| {
        let mut value = 0.5;
        glass.slider(
            ui,
            egui::Id::new("slider"),
            Rect::new(10.0, 10.0, 200.0, 24.0),
            &mut value,
            (0.0, 1.0),
        );
    });
    assert_eq!(painter.scene().glasses().len(), 2);
}

#[test]
fn toggle_registers_track_and_thumb() {
    let (device, _queue) = device();
    let mut painter = GlassPainter::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    run_frame(&mut painter, |ui, glass| {
        let mut value = false;
        glass.toggle(
            ui,
            egui::Id::new("toggle"),
            Rect::new(10.0, 10.0, 60.0, 32.0),
            &mut value,
        );
    });
    assert_eq!(painter.scene().glasses().len(), 2);
}

#[test]
fn tabs_register_one_bar() {
    let (device, _queue) = device();
    let mut painter = GlassPainter::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    run_frame(&mut painter, |ui, glass| {
        let mut selected = 0usize;
        glass.tabs(
            ui,
            egui::Id::new("tabs"),
            Rect::new(10.0, 10.0, 300.0, 36.0),
            &["One", "Two", "Three"],
            &mut selected,
        );
    });
    assert_eq!(painter.scene().glasses().len(), 1);
}

#[test]
fn list_row_and_search_bar_register_glass() {
    let (device, _queue) = device();
    let mut painter = GlassPainter::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    run_frame(&mut painter, |ui, glass| {
        glass.list_row(
            ui,
            egui::Id::new("row"),
            Rect::new(10.0, 10.0, 300.0, 44.0),
            "Row",
            false,
        );
        glass.search_bar(
            ui,
            egui::Id::new("search"),
            Rect::new(10.0, 70.0, 300.0, 40.0),
            "",
        );
    });
    assert_eq!(painter.scene().glasses().len(), 2);
}

#[test]
fn toolbar_and_dock_register_each_item() {
    let (device, _queue) = device();
    let mut painter = GlassPainter::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    run_frame(&mut painter, |ui, glass| {
        glass.toolbar(ui, Rect::new(10.0, 10.0, 400.0, 56.0), &["A", "B", "C"]);
        glass.dock(ui, Rect::new(10.0, 80.0, 400.0, 72.0), &["X", "Y"]);
    });
    assert_eq!(painter.scene().glasses().len(), 5);
}

#[test]
fn card_registers_one_glass() {
    let (device, _queue) = device();
    let mut painter = GlassPainter::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    run_frame(&mut painter, |ui, glass| {
        glass.card(ui, Rect::new(10.0, 10.0, 300.0, 200.0), |_ui| {});
    });
    assert_eq!(painter.scene().glasses().len(), 1);
}

#[test]
fn menu_registers_one_glass() {
    let (device, _queue) = device();
    let mut painter = GlassPainter::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    run_frame(&mut painter, |ui, glass| {
        glass.menu(
            ui,
            egui::Id::new("menu"),
            Rect::new(10.0, 10.0, 200.0, 120.0),
            &["One", "Two", "Three"],
        );
    });
    assert_eq!(painter.scene().glasses().len(), 1);
}

#[test]
fn tooltip_registers_one_glass() {
    let (device, _queue) = device();
    let mut painter = GlassPainter::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    run_frame(&mut painter, |ui, glass| {
        glass.tooltip(ui, Rect::new(10.0, 10.0, 120.0, 32.0), "Tip");
    });
    assert_eq!(painter.scene().glasses().len(), 1);
}

#[test]
fn dialog_registers_glass_and_actions() {
    let (device, _queue) = device();
    let mut painter = GlassPainter::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    run_frame(&mut painter, |ui, glass| {
        glass.dialog(
            ui,
            Rect::new(10.0, 10.0, 360.0, 240.0),
            "Title",
            &["Cancel", "OK"],
            |_ui| {},
        );
    });
    // Dialog body + two action buttons.
    assert_eq!(painter.scene().glasses().len(), 3);
}

#[test]
fn progress_bar_registers_track_and_fill() {
    let (device, _queue) = device();
    let mut painter = GlassPainter::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    run_frame(&mut painter, |ui, glass| {
        glass.progress_bar(ui, Rect::new(10.0, 10.0, 300.0, 16.0), 0.5);
    });
    assert_eq!(painter.scene().glasses().len(), 2);
}

#[test]
fn segmented_registers_one_bar() {
    let (device, _queue) = device();
    let mut painter = GlassPainter::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    run_frame(&mut painter, |ui, glass| {
        let mut selected = 0usize;
        glass.segmented(
            ui,
            egui::Id::new("seg"),
            Rect::new(10.0, 10.0, 300.0, 36.0),
            &["A", "B", "C"],
            &mut selected,
        );
    });
    assert_eq!(painter.scene().glasses().len(), 1);
}

#[test]
fn button_group_registers_each_item() {
    let (device, _queue) = device();
    let mut painter = GlassPainter::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    run_frame(&mut painter, |ui, glass| {
        glass.button_group(ui, Rect::new(10.0, 10.0, 300.0, 48.0), &["A", "B"]);
    });
    assert_eq!(painter.scene().glasses().len(), 2);
}
