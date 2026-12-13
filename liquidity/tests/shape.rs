use liquidity::{sd_round_box, Rect, Shape};

#[test]
fn sdf_signs() {
    assert!(sd_round_box(0.0, 0.0, 50.0, 50.0, 10.0) < 0.0);
    assert!(sd_round_box(42.0, 42.0, 50.0, 50.0, 10.0) < 0.0);
    assert!(sd_round_box(49.0, 49.0, 50.0, 50.0, 10.0) > 0.0);
    assert!(sd_round_box(60.0, 0.0, 50.0, 50.0, 10.0) > 0.0);
}

#[test]
fn radius_is_clamped_to_half_short_side() {
    let rect = Rect::new(0.0, 0.0, 200.0, 100.0);
    assert_eq!(Shape::Rounded(500.0).radius(rect), 50.0);
    assert_eq!(Shape::Circular.radius(rect), 50.0);
}

#[test]
fn smooth_reports_its_smoothing() {
    assert_eq!(Shape::Rounded(20.0).smoothing(), 60.0);
    assert_eq!(
        Shape::Smooth {
            radius: 20.0,
            smoothing: 100.0
        }
        .smoothing(),
        100.0
    );
}
