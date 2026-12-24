// Image quad pipeline: RGBA8 textures as rounded, alpha-faded rects —
// song covers and other bitmap layers, composited in their own pass.

struct Uniforms {
    target_size: vec2<f32>,
    _pad: vec2<f32>,
};

@group(0) @binding(0) var<uniform> uniforms: Uniforms;
@group(0) @binding(1) var<storage, read> instances: array<ImageInstance>;
@group(0) @binding(2) var t_img: texture_2d<f32>;
@group(0) @binding(3) var s_img: sampler;

struct ImageInstance {
    rect: vec4<f32>,
    params: vec4<f32>, // x: radius, y: alpha
};

struct VSOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) quad_uv: vec2<f32>,
    @location(1) @interpolate(flat) iid: u32,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32,
           @builtin(instance_index) ii: u32) -> VSOut {
    let corners = array<vec2<f32>, 6>(
        vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0),
        vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(1.0, 1.0),
    );
    let c = corners[vi];
    let r = instances[ii].rect;
    let px = r.xy + c * r.zw;
    var out: VSOut;
    let ndc = px / uniforms.target_size * 2.0 - vec2(1.0, 1.0);
    out.pos = vec4(ndc.x, -ndc.y, 0.0, 1.0);
    out.quad_uv = c;
    out.iid = ii;
    return out;
}

// Rounded box after Inigo Quilez (iquilezles.org/articles/distfunctions).
fn sd_round_box(p: vec2<f32>, b: vec2<f32>, rad: f32) -> f32 {
    let q = abs(p) - b + vec2(rad, rad);
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - rad;
}

@fragment
fn fs_main(in: VSOut) -> @location(0) vec4<f32> {
    let inst = instances[in.iid];
    let size = max(inst.rect.zw, vec2(0.5, 0.5));
    let uv = vec2(in.quad_uv.x, in.quad_uv.y);
    var rgba = textureSample(t_img, s_img, uv);

    // Rounded-corner mask (same SDF as the shape pipeline).
    let half_size = size / 2.0 - vec2(0.5, 0.5);
    let px = in.quad_uv * size;
    let rad = min(inst.params.x, min(half_size.x, half_size.y));
    let d = sd_round_box(px - half_size - vec2(0.5, 0.5), half_size, rad);
    let mask = clamp(0.5 - d, 0.0, 1.0);

    let a = rgba.a * mask * inst.params.y;
    return vec4(rgba.rgb, a);
}
