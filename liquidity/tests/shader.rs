//! Validate the WGSL sources with naga, so a machine without a GPU still
//! catches a shader error.

#[test]
fn glass_wgsl_is_valid() {
    validate(include_str!("../src/shaders/glass.wgsl"));
}

#[test]
fn blur_wgsl_is_valid() {
    validate(include_str!("../src/shaders/blur.wgsl"));
}

fn validate(source: &str) {
    let module = naga::front::wgsl::parse_str(source).expect("parse wgsl");
    let mut validator = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    );
    validator.validate(&module).expect("validate wgsl");
}
