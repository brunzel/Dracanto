// Video render pipeline: uploads native YUV planes as textures and
// converts YUV->RGB in the fragment shader (no CPU color conversion).
// One video quad per draw.

struct Uniforms {
    target_size: vec2<f32>,
    // x, y, w, h of the video rect in target pixels.
    rect: vec4<f32>,
    // x: 0 = three planes, 1 = NV12, 2 = packed YUYV,
    // y: opacity, z: circular-mask flag
    flags: vec4<f32>,
    // Source-rect crop in texture uv space: uv = uv_offset + quad_uv * uv_scale.
    // (0,0)+(1,1) = full frame (stretch); smaller scale centered via offset
    // implements cover-crop.
    uv_offset: vec2<f32>,
    uv_scale: vec2<f32>,
    // y offset, y scale, r per v, g per u (see VideoFrame::color_factors)
    color0: vec4<f32>,
    // g per v, b per u
    color1: vec4<f32>,
};

@group(0) @binding(0) var<uniform> uniforms: Uniforms;
@group(0) @binding(1) var t_y: texture_2d<f32>;
@group(0) @binding(2) var t_uv_u: texture_2d<f32>;
@group(0) @binding(3) var t_v: texture_2d<f32>;
@group(0) @binding(4) var s_video: sampler;

struct VSOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> VSOut {
    let corners = array<vec2<f32>, 6>(
        vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0),
        vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(1.0, 1.0),
    );
    let c = corners[vi];
    var out: VSOut;
    let px = uniforms.rect.xy + c * uniforms.rect.zw;
    let ndc = px / uniforms.target_size * 2.0 - vec2(1.0, 1.0);
    out.pos = vec4(ndc.x, -ndc.y, 0.0, 1.0);
    out.uv = uniforms.uv_offset + c * uniforms.uv_scale;
    return out;
}

// Matrix and range come from the frame. 128 is the chroma zero level.
fn yuv_to_rgb(y: f32, u: f32, v: f32) -> vec3<f32> {
    let c0 = uniforms.color0;
    let c1 = uniforms.color1;
    let luma = (y - c0.x) * c0.y;
    let uo = u - 128.0 / 255.0;
    let vo = v - 128.0 / 255.0;
    return clamp(
        vec3(luma + c0.z * vo, luma + c0.w * uo + c1.x * vo, luma + c1.y * uo),
        vec3(0.0), vec3(1.0),
    );
}

@fragment
fn fs_main(in: VSOut) -> @location(0) vec4<f32> {
    let y = textureSample(t_y, s_video, in.uv).r;
    let planes = uniforms.flags.x;
    var rgb: vec3<f32>;
    if (planes > 1.5) {
        // Both textures hold the same bytes: pairs of (Y, U or V) in full
        // width, and (Y, U, Y, V) in half width.
        let uv = textureSample(t_uv_u, s_video, in.uv).ga;
        rgb = yuv_to_rgb(y, uv.x, uv.y);
    } else if (planes > 0.5) {
        let uv = textureSample(t_uv_u, s_video, in.uv).rg;
        rgb = yuv_to_rgb(y, uv.x, uv.y);
    } else {
        let u = textureSample(t_uv_u, s_video, in.uv).r;
        let v = textureSample(t_v, s_video, in.uv).r;
        rgb = yuv_to_rgb(y, u, v);
    }
    var mask = 1.0;
    if (uniforms.flags.z > 0.5) {
        // One-pixel antialiased edge in destination space. Collage slots are
        // square, but the aspect correction also makes non-square calls safe.
        let size = max(uniforms.rect.zw, vec2(1.0));
        let p = (in.uv - uniforms.uv_offset) / uniforms.uv_scale * 2.0 - 1.0;
        let aspect = vec2(size.x / min(size.x, size.y), size.y / min(size.x, size.y));
        let edge = 2.0 / min(size.x, size.y);
        mask = 1.0 - smoothstep(1.0 - edge, 1.0, length(p * aspect));
    }
    return vec4(rgb, uniforms.flags.y * mask);
}
