use liquidity::{Spring, SpringRect, SpringValue};

#[test]
fn spring_settles_at_target() {
    let mut s = SpringValue::new(0.0);
    s.set_target(1.0, Spring::new(0.4, 0.0));
    let mut t = 0.0;
    while s.step(1.0 / 60.0) && t < 5.0 {
        t += 1.0 / 60.0;
    }
    assert!((s.value - 1.0).abs() < 1e-3, "settled at {}", s.value);
}

#[test]
fn spring_can_be_interrupted_mid_flight() {
    let mut s = SpringValue::new(0.0);
    s.set_target(1.0, Spring::new(0.5, 0.2));
    for _ in 0..20 {
        s.step(1.0 / 60.0);
    }
    s.set_target(0.0, Spring::new(0.3, 0.0));
    let mut t = 0.0;
    while s.step(1.0 / 60.0) && t < 5.0 {
        t += 1.0 / 60.0;
    }
    assert!(s.value.abs() < 1e-3, "settled at {}", s.value);
}

#[test]
fn nan_target_is_ignored() {
    let mut s = SpringValue::new(1.0);
    s.set_target(f32::NAN, Spring::new(0.4, 0.0));
    assert_eq!(s.value, 1.0);
    assert!(!s.is_moving());
    assert!(!s.step(1.0 / 60.0));
}

#[test]
fn spring_rect_settles() {
    let mut r = SpringRect::new(0.0, 0.0, 10.0, 10.0);
    r.set_target(
        liquidity::Rect::new(20.0, 30.0, 40.0, 50.0),
        Spring::new(0.3, 0.0),
    );
    let mut t = 0.0;
    while r.step(1.0 / 60.0) && t < 5.0 {
        t += 1.0 / 60.0;
    }
    let rect = r.rect();
    assert!((rect.x - 20.0).abs() < 1e-3);
    assert!((rect.w - 40.0).abs() < 1e-3);
}

#[test]
fn bounce_is_clamped() {
    // A runaway bounce must still come to rest.
    let spring = Spring::new(0.3, 5.0);
    assert!(spring.bounce <= 1.0);
    let mut s = SpringValue::new(0.0);
    s.set_target(1.0, spring);
    let mut t = 0.0;
    while s.step(1.0 / 60.0) && t < 10.0 {
        t += 1.0 / 60.0;
    }
    assert!((s.value - 1.0).abs() < 1e-3);
}
