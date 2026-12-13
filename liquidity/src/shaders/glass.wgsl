struct Globals {
    // x, y: size in pixels; z: pixels per point; w: glass count
    size_scale : vec4f,
    // dark, transparency, reduce_transparency, reduce_motion
    flags : vec4f,
    // light_x, light_y, time, unused
    light : vec4f,
    // time, pointer x, pointer y, press amount
    surface : vec4f,
};

struct Glass {
    rect : vec4f,   // x, y, w, h in points
    shape : vec4f,  // radius, smoothing, z, opacity
    params : vec4f, // refraction, dispersion, frost, splay
    params2 : vec4f, // specular, rim_width, tint_amount, dim
    params3 : vec4f, // inner_shadow, flow, ripple, thickness
    face : vec4f,
    tint : vec4f,
    params4 : vec4f, // gloss, core.r, core.g, core.b
    params5 : vec4f, // core.a, container id, merge radius, _
};

@group(0) @binding(0) var<uniform> globals : Globals;
@group(0) @binding(1) var<uniform> glasses : array<Glass, 64>;
@group(0) @binding(2) var content_tex : texture_2d<f32>;
@group(0) @binding(3) var frost_tex : texture_2d<f32>;
@group(0) @binding(4) var samp : sampler;
@group(0) @binding(5) var lower_surface_tex : texture_2d<f32>;

const SURFACE_NORMAL_COUPLING: f32 = 0.70;
const SURFACE_HEIGHT_COUPLING: f32 = 0.90;
const SURFACE_HEIGHT_SCALE: f32 = 64.0;
// Direct displacement of the accumulated backdrop by the layer below. This is
// the part that makes the lower glass visibly bend the upper one, not just the
// rim highlight.
const SURFACE_DISPLACEMENT: f32 = 30.0;

struct VOut {
    @builtin(position) pos : vec4f,
    @location(0) uv : vec2f,
};

struct FOut {
    @location(0) color : vec4f,
    @location(1) surface : vec4f,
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

fn sd_round_box(p : vec2f, b : vec2f, r : f32) -> f32 {
    let q = abs(p) - b + vec2f(r, r);
    return length(max(q, vec2f(0.0, 0.0))) + min(max(q.x, q.y), 0.0) - r;
}

fn sd_glass(g : Glass, p : vec2f) -> f32 {
    return sd_round_box(p, g.rect.zw * 0.5, g.shape.x);
}

fn hash21(p : vec2f) -> f32 {
    var p3 = fract(vec3f(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + vec3f(33.33));
    return fract((p3.x + p3.y) * p3.z);
}

fn vnoise(p : vec2f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2f(1.0, 0.0));
    let c = hash21(i + vec2f(0.0, 1.0));
    let d = hash21(i + vec2f(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// A slow, drifting vector field. This is what makes the surface read as a
// liquid rather than a solid lens.
fn flow_vec(p : vec2f, t : f32) -> vec2f {
    let n1 = vec2f(
        vnoise(p + vec2f(t * 1.30, -t * 1.05)),
        vnoise(p + vec2f(-t * 1.15, t * 1.30) + vec2f(7.3, 1.2))
    );
    let n2 = vec2f(
        vnoise(p * 2.3 + vec2f(-t * 2.0, t * 1.6) + vec2f(3.1, 8.4)),
        vnoise(p * 2.3 + vec2f(t * 2.2, t * 1.4) + vec2f(9.7, 2.5))
    );
    // Mostly the large slow field, a little fine detail: keeps the surface
    // reading as one liquid body instead of speckle.
    return n1 * 0.9 + n2 * 0.45 - vec2f(0.68, 0.68);
}

const ETA: f32 = 1.5;

// Whole-body water waves: a few large, slow, interfering sine waves. This is
// what makes the backdrop itself ripple like it is under water, everywhere in
// the glass, not just at the rim.
fn water_warp(p : vec2f, t : f32) -> vec2f {
    var o = vec2f(0.0);
    o += vec2f(
        sin(p.y * 0.045 + t * 1.6) + 0.5 * sin(p.y * 0.090 - t * 2.3),
        cos(p.x * 0.038 - t * 1.3) + 0.5 * cos(p.x * 0.080 + t * 2.0)
    ) * 5.0;
    o += vec2f(
        sin((p.x + p.y) * 0.021 + t * 0.8),
        cos((p.x - p.y) * 0.025 - t * 0.95)
    ) * 6.0;
    return o;
}

// Apple's soft flat-to-curve bevel profile: slope is 0 at the centre and blows
// up at the outline, which is what makes the content bend like a lens.
fn bevel_slope(t : f32) -> f32 {
    let u = 1.0 - t;
    let u3 = u * u * u;
    return u3 * pow(max(1.0 - u3 * u, 1e-5), -0.75);
}

// Lateral travel of a vertical ray through a surface tilted by atan(slope).
fn refract_offset(slope : f32, eta : f32) -> f32 {
    let theta = atan(slope);
    return tan(theta - asin(clamp(sin(theta) / eta, -1.0, 1.0)));
}

struct Composite {
    color : vec4f,
    surface : vec4f,
};

fn composite(
    g : Glass,
    bg : vec4f,
    uv : vec2f,
    p : vec2f,
    d : f32,
    lower_n : vec2f,
    lower_h : f32,
    lower_cov : f32
) -> Composite {
    let opacity = clamp(g.shape.w, 0.0, 1.0);
    let rim_w = max(g.params2.y, 0.5);
    // The bevel band over which light is bent.
    let bevel = max(rim_w * 14.0, 14.0);
    let t = globals.surface.x;
    let flow_amt = clamp(g.params3.y, 0.0, 1.0);
    let rip_amt = clamp(g.params3.z, 0.0, 1.0);
    let thick = max(g.params3.w, 1.0);
    let gloss = clamp(g.params4.x, 0.0, 1.0);
    let core = vec4f(g.params4.yz, g.params4.w, g.params5.x);

    // The layer below is not just a picture: its normal and height feed this
    // layer's sampling coordinates, so the accumulated lower content bends
    // through the upper glass body instead of being repainted as a flat decal.
    let lower_bend = lower_n * lower_cov * SURFACE_DISPLACEMENT;

    let size = globals.size_scale.xy;
    // Drifting flow field, scaled to points. Large cells read as a slow
    // liquid body rather than fine grain.
    let flow = flow_vec(p * 0.02, t) * flow_amt * 2.6;
    // Interaction ripple: a wave expanding from the pointer.
    let gp = uv * size;
    let pointer_px = globals.surface.yz * globals.size_scale.z;
    let rp = gp - pointer_px;
    let rd = length(rp);
    let press = clamp(globals.surface.w, 0.0, 1.0);
    let rip_phase = sin(rd * 0.22 - t * 9.0) * exp(-rd * 0.010) * press * rip_amt;
    let rip_vec = vec2f(
        sin(rd * 0.18 - t * 8.0),
        cos(rd * 0.16 - t * 7.0)
    ) * exp(-rd * 0.008) * press * rip_amt;
    // Pointer-follow lensing: a soft radial pull that tracks the cursor and
    // fades with distance, so dragging the pointer visibly bends the rim.
    let pointer_pull = exp(-dot(rp, rp) / (2.0 * 90.0 * 90.0));
    let pointer_dir = rp / max(length(rp), 1.0);
    let pointer_warp = pointer_dir * pointer_pull * 40.0;

    // The outline itself breathes like a liquid surface.
    let wave = smoothstep(-bevel, 0.0, d);
    let d_eff = d + flow.x * 1.1 * wave + rip_phase * 1.6;
    let edge = smoothstep(-bevel, 0.0, d_eff);

    let e = 0.5;
    let gx = sd_glass(g, p + vec2f(e, 0.0)) - d;
    let gy = sd_glass(g, p + vec2f(0.0, e)) - d;
    let n = normalize(
        vec2f(gx, gy) + (flow + rip_vec) * 1.8
        + lower_n * lower_cov * SURFACE_NORMAL_COUPLING
        + vec2f(1e-5, 0.0)
    );

    // Lensing through the whole body: the bend grows towards the rim, so the
    // content under the glass is stretched like a liquid lens, not just at a
    // narrow rim band. The depth is the glass's own half-short-side, so the
    // bend runs from the centre (0) to the outline (max). `tb` is depth into
    // the glass: 0 at the outline, 1 at the centre.
    let depth = max(max(g.rect.z, g.rect.w) * 0.8, 1.0)
        * (1.0 + lower_h * lower_cov * SURFACE_HEIGHT_COUPLING);
    let tb = clamp(-d / depth, 0.0, 1.0);
    let slope = bevel_slope(tb);
    let reach = max(g.params.x, 0.0) * (1.0 + rip_phase * 0.3);
    // References agree that Liquid Glass lenses at the rim: the centre stays
    // readable, the bend peaks in the bevel band, and dispersion is edge-only.
    let lens = edge;
    let disp = g.params.y * 0.25 * lens;
    let off_g = reach * refract_offset(slope, ETA) * lens;
    let off_r = reach * refract_offset(slope, ETA - disp) * lens;
    let off_b = reach * refract_offset(slope, ETA + disp) * lens;
    // Whole-body water displacement: every point under the glass is moved by
    // the same slow wave field, so the content ripples like it is underwater.
    let water = water_warp(p, t) * 4.0 * flow_amt;
    let warp = (water + rip_vec * 24.0 + pointer_warp) * lens;
    let uv_r = uv - (n * off_r + warp + lower_bend) / size;
    let uv_g = uv - (n * off_g + warp + lower_bend) / size;
    let uv_b = uv - (n * off_b + warp + lower_bend) / size;
    let refr = vec3f(
        textureSample(content_tex, samp, uv_r).r,
        textureSample(content_tex, samp, uv_g).g,
        textureSample(content_tex, samp, uv_b).b
    );
    let blurred = textureSample(frost_tex, samp, uv_g).rgb;
    let sharp = textureSample(content_tex, samp, uv_g).rgb;

    let frost_k = clamp(g.params.z / 14.0, 0.0, 1.0);
    var base = mix(sharp, blurred, frost_k);
    base = mix(base, refr, clamp(edge * 1.6, 0.0, 1.0));
    base = mix(base, vec3f(0.0, 0.0, 0.0), g.params2.w);

    let tint = g.tint.rgb * g.tint.a * g.params2.z + vec3f(1.0) * (1.0 - g.params2.z * g.tint.a);
    var rgb = base * tint;
    rgb = mix(rgb, g.face.rgb, clamp(g.face.a, 0.0, 1.0));

    // Milky inner body, deeper towards the centre.
    let body = clamp(-d_eff / thick, 0.0, 1.0);
    rgb = mix(rgb, core.rgb, clamp(core.a * body * 0.55, 0.0, 1.0));

    let inner = smoothstep(-rim_w * 5.0, 0.0, d_eff) * (1.0 - edge);
    rgb *= 1.0 - g.params3.x * inner * 0.35;

    // Travelling gloss.
    let gl = gloss * (0.5 + 0.5 * sin(t * 1.4 + p.x * 0.05 + p.y * 0.03));
    rgb += vec3f(gl * edge * 0.45);

    // Liquid surface highlight: a curved specular band that slides with the
    // flow, which is what makes the surface read as a wet, moving liquid.
    let ldir = normalize(vec2f(-0.45, -0.72));
    let spec = pow(clamp(dot(n, ldir), 0.0, 1.0), 24.0) * (0.30 + gloss);
    rgb += vec3f(spec * 0.60);
    // Fresnel lift at the rim so the edge glows like a thick liquid skin.
    rgb += vec3f(0.25) * edge * edge;

    let rim_col = refr / max(length(refr), 0.08);
    let rim = smoothstep(0.6, 1.0, edge) * g.params2.x;
    // The rim is a lit bevel, not a uniform sticker outline: it is strongest
    // on the upper-left and fades toward the lower-right.
    let rim_light = 0.45 + 0.55 * clamp(dot(n, ldir), 0.0, 1.0);
    rgb += rim_col * rim * rim_light * 0.85 + vec3f(0.35) * rim * rim_light;

    let alpha = clamp(max(g.face.a, rim * 0.85), 0.0, 1.0) * opacity;
    let surface = vec4f(
        n * 0.5 + 0.5,
        clamp(thick / SURFACE_HEIGHT_SCALE, 0.0, 1.0),
        opacity
    );
    return Composite(vec4f(mix(bg.rgb, rgb, alpha), bg.a), surface);
}

// Polynomial smooth-min: two shapes grow a liquid neck as they approach.
fn smin(a : f32, b : f32, k : f32) -> f32 {
    if (k <= 0.0) {
        return min(a, b);
    }
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}

@fragment
fn fs(in : VOut) -> FOut {
    let size = globals.size_scale.xy;
    let count = i32(globals.size_scale.w + 0.5);
    let uv = in.uv;
    let current_z = globals.light.z;
    var col = textureSample(content_tex, samp, uv);
    var surface = vec4f(0.5, 0.5, 0.0, 0.0);

    // The topmost covering glass wins; its same-container neighbours fuse
    // into it, growing a liquid neck instead of overlapping as hard shapes.
    var top = -1;
    var top_d = 0.0;
    var top_center = vec2f(0.0, 0.0);
    var top_z = -1.0;
    var gm = glasses[0];
    var d = 0.0;
    var p = vec2f(0.0, 0.0);
    for (var i = 0; i < count; i += 1) {
        let g = glasses[i];
        let center = g.rect.xy + g.rect.zw * 0.5;
        let d = sd_glass(g, uv * size - center);
        if (d < 0.0 && abs(g.shape.z - current_z) < 0.5 && g.shape.z >= top_z) {
            top = i;
            top_d = d;
            top_center = center;
            top_z = g.shape.z;
        }
    }

    if (top >= 0) {
        gm = glasses[top];
        d = top_d;
        var wsum = 1.0;
        var face = gm.face;
        var tint = gm.tint;
        var core = vec4f(gm.params4.yzw, gm.params5.x);
        var prm = gm.params;
        var prm2 = gm.params2;
        var prm3 = gm.params3;
        var gloss = gm.params4.x;
        let top_container = gm.params5.y;
        for (var j = 0; j < count; j += 1) {
            if (j == top) { continue; }
            let h = glasses[j];
            if (h.params5.y < 0.0 || h.params5.y != top_container) { continue; }
            let hc = h.rect.xy + h.rect.zw * 0.5;
            let dj = sd_glass(h, uv * size - hc);
            let k = h.params5.z;
            if (k > 0.0 && dj < k) {
                let w = smoothstep(k, k * 0.25, dj);
                if (w > 0.001) {
                    d = smin(d, dj, k);
                    face += h.face * w;
                    tint += h.tint * w;
                    core += vec4f(h.params4.yzw, h.params5.x) * w;
                    prm += h.params * w;
                    prm2 += h.params2 * w;
                    prm3 += h.params3 * w;
                    gloss += h.params4.x * w;
                    wsum += w;
                }
            }
        }
        gm.face = face / wsum;
        gm.tint = tint / wsum;
        gm.params = prm / wsum;
        gm.params2 = prm2 / wsum;
        gm.params3 = prm3 / wsum;
        gm.params4 = vec4f(gloss / wsum, core.x / wsum, core.y / wsum, core.z / wsum);
        gm.params5 = vec4f(core.w / wsum, top_container, 0.0, 0.0);
        p = uv * size - top_center;
    }
    // Lower layers are evaluated analytically, so their real SDF normals and
    // heights bend the accumulated backdrop inside this layer.
    var lower_n = vec2f(0.0, 0.0);
    var lower_h = 0.0;
    var lower_cov = 0.0;
    for (var j = 0; j < count; j += 1) {
        let lg = glasses[j];
        if (lg.shape.z < current_z - 0.5) {
            let lc = lg.rect.xy + lg.rect.zw * 0.5;
            let lp = uv * size - lc;
            let ld = sd_glass(lg, lp);
            if (ld < 0.0) {
                let e = 0.5;
                let lgx = sd_glass(lg, lp + vec2f(e, 0.0)) - ld;
                let lgy = sd_glass(lg, lp + vec2f(0.0, e)) - ld;
                let ln = normalize(vec2f(lgx, lgy) + vec2f(1e-5, 0.0));
                let lw = clamp(lg.shape.w, 0.0, 1.0);
                lower_n += ln * lw;
                lower_h += max(lg.params3.w, 0.0) * lw;
                lower_cov += lw;
            }
        }
    }
    lower_n = normalize(lower_n + vec2f(1e-5, 0.0));
    lower_cov = clamp(lower_cov, 0.0, 1.0);
    // WebGPU requires textureSample in uniform control flow, so composite and
    // its samples run for every fragment; select() keeps the no-glass pixels.
    let composed = composite(gm, col, uv, p, d, lower_n, lower_h, lower_cov);
    col = select(col, composed.color, top >= 0);
    surface = select(surface, composed.surface, top >= 0);
    var out : FOut;
    out.color = vec4f(col.rgb, 1.0);
    out.surface = surface;
    return out;
}

