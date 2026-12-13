use liquidity::{Color, Glass, Material, Rect, Scene, Spring};

#[test]
fn hit_test_picks_topmost_interactive() {
    let mut scene = Scene::new();
    let a = scene.add(
        Glass::new(Rect::new(0.0, 0.0, 100.0, 100.0))
            .interactive(true)
            .z(0),
    );
    let b = scene.add(
        Glass::new(Rect::new(50.0, 50.0, 100.0, 100.0))
            .interactive(true)
            .z(1),
    );
    assert_eq!(scene.hit_test([75.0, 75.0]).unwrap().id, b);
    assert_eq!(scene.hit_test([20.0, 20.0]).unwrap().id, a);
    assert!(scene.hit_test([200.0, 200.0]).is_none());
}

#[test]
fn non_interactive_glass_is_not_hit() {
    let mut scene = Scene::new();
    scene.add(Glass::new(Rect::new(0.0, 0.0, 100.0, 100.0)));
    assert!(scene.hit_test([50.0, 50.0]).is_none());
}

#[test]
fn transparency_slider_tints() {
    let mut scene = Scene::new();
    let g = scene.add(Glass::new(Rect::new(0.0, 0.0, 100.0, 100.0)));
    scene.appearance.transparency = 0.0;
    let clear = scene.effective_material(scene.get(g).unwrap());
    scene.appearance.transparency = 1.0;
    let tinted = scene.effective_material(scene.get(g).unwrap());
    assert!(tinted.face.a > clear.face.a);
}

#[test]
fn reduce_transparency_is_opaque() {
    let mut scene = Scene::new();
    let g = scene.add(Glass::new(Rect::new(0.0, 0.0, 100.0, 100.0)));
    scene.appearance.reduce_transparency = true;
    let m = scene.effective_material(scene.get(g).unwrap());
    assert!(m.face.a > 0.99);
}

#[test]
fn tinted_material_keeps_stain() {
    let m = Material::tinted(Color::BLUE);
    assert!(m.tint_amount > 0.0);
    assert!(m.tint.b > m.tint.r);
}

#[test]
fn bad_rect_is_absorbed_not_propagated() {
    let mut scene = Scene::new();
    let g = scene.add(Glass::new(Rect::new(0.0, 0.0, 100.0, 100.0)));
    scene.set_frame(
        g,
        Rect::new(f32::NAN, 0.0, 100.0, 100.0),
        Spring::new(0.3, 0.0),
    );
    let rect = scene.get(g).unwrap().rect;
    assert!(rect.x.is_finite());
}

#[test]
fn update_reports_rest() {
    let mut scene = Scene::new();
    scene.add(Glass::new(Rect::new(0.0, 0.0, 100.0, 100.0)));
    assert!(!scene.update(1.0 / 60.0));
}

#[test]
fn z_layers_are_sorted_and_unique() {
    let mut scene = Scene::new();
    scene.add(Glass::new(Rect::new(0.0, 0.0, 10.0, 10.0)).z(2));
    scene.add(Glass::new(Rect::new(0.0, 0.0, 10.0, 10.0)).z(0));
    scene.add(Glass::new(Rect::new(0.0, 0.0, 10.0, 10.0)).z(2));
    assert_eq!(scene.z_layers(), vec![0, 2]);
}

#[test]
fn expand_and_collapse_use_springs() {
    let mut scene = Scene::new();
    scene.physics = false;
    let bar = scene.add(Glass::new(Rect::new(40.0, 24.0, 320.0, 52.0)));
    let panel = scene.expand_from(
        bar,
        Glass::new(Rect::new(40.0, 96.0, 320.0, 400.0)),
        Spring::new(0.5, 0.2),
    );
    assert_eq!(scene.get(panel).unwrap().rect.w, 320.0);
    scene.collapse_into(panel, bar, Spring::new(0.3, 0.0));
    assert_eq!(scene.get(panel).unwrap().rect.h, 52.0);
}
