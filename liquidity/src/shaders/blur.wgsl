struct BlurParams {
    // x, y: direction
    dir : vec4f,
    // x, y: texel size; z: radius in pixels
    texel_radius : vec4f,
};

@group(0) @binding(0) var src : texture_2d<f32>;
@group(0) @binding(1) var samp : sampler;
@group(0) @binding(2) var<uniform> params : BlurParams;

struct VOut {
    @builtin(position) pos : vec4f,
    @location(0) uv : vec2f,
};

@vertex
fn vs(@builtin(vertex_index) vi : u32) -> VOut {
    var out : VOut;
    let x = f32((vi << 1u) & 2u);
    let y = f32(vi & 2u);
    out.pos = vec4f(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    out.uv = vec2f(x, y);
    return out;
}

@fragment
fn fs(in : VOut) -> @location(0) vec4f {
    let uv = in.uv;
    let texel = vec2f(params.texel_radius.x, params.texel_radius.y);
    let radius = max(params.texel_radius.z, 0.0);
    let step = vec2f(params.dir.x, params.dir.y) * (radius / 4.0) * texel;
    var acc = textureSample(src, samp, uv).rgb * 0.1571;
    acc += textureSample(src, samp, uv + step * 1.0).rgb * 0.1445;
    acc += textureSample(src, samp, uv - step * 1.0).rgb * 0.1445;
    acc += textureSample(src, samp, uv + step * 2.0).rgb * 0.1141;
    acc += textureSample(src, samp, uv - step * 2.0).rgb * 0.1141;
    acc += textureSample(src, samp, uv + step * 3.0).rgb * 0.0915;
    acc += textureSample(src, samp, uv - step * 3.0).rgb * 0.0915;
    acc += textureSample(src, samp, uv + step * 4.0).rgb * 0.0710;
    acc += textureSample(src, samp, uv - step * 4.0).rgb * 0.0710;
    return vec4f(acc, 1.0);
}

