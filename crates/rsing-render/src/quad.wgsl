// Single quad pipeline: rounded rects, arcs, vertical fades, and glyph
// quads from the text atlas — one instanced draw per frame.

struct Uniforms {
    target_size: vec2<f32>,
    _pad: vec2<f32>,
};

@group(0) @binding(0) var<uniform> uniforms: Uniforms;
@group(0) @binding(1) var t_atlas: texture_2d<f32>;
@group(0) @binding(2) var s_atlas: sampler;
@group(0) @binding(3) var<storage, read> instances: array<ShapeInstance>;

struct ShapeInstance {
    pos_size: vec4<f32>,
    color: vec4<f32>,
    params: vec4<f32>,
    aux: vec4<f32>,
    clip: vec4<f32>,
};

struct VSOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) quad_uv: vec2<f32>,
    @location(1) @interpolate(flat) iid: u32,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32,
           @builtin(instance_index) ii: u32) -> VSOut {
    // Two triangles covering the unit quad.
    let corners = array<vec2<f32>, 6>(
        vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0),
        vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(1.0, 1.0),
    );
    let c = corners[vi];
    let ps = instances[ii].pos_size;
    var px = ps.xy + c * ps.zw;
    // Slanted letters: their top and bottom edges move sideways.
    if (instances[ii].params.x == KIND_TEXT) {
        px.x += mix(instances[ii].params.y, instances[ii].params.z, c.y);
    }
    var out: VSOut;
    let ndc = px / uniforms.target_size * 2.0 - vec2(1.0, 1.0);
    out.pos = vec4(ndc.x, -ndc.y, 0.0, 1.0);
    out.quad_uv = c;
    out.iid = ii;
    return out;
}

// Rounded box after Inigo Quilez (iquilezles.org/articles/distfunctions).
fn sd_round_box(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - b + vec2(r, r);
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

const KIND_RRECT: f32 = 0.0;
const KIND_ARC: f32 = 1.0;
const KIND_VFADE: f32 = 2.0;
const KIND_TEXT: f32 = 3.0;
const KIND_RRECT_STROKE: f32 = 4.0;
const KIND_LINE: f32 = 5.0;
const KIND_TRI: f32 = 6.0;
const KIND_ELLIPSE: f32 = 7.0;
const KIND_GRADIENT: f32 = 8.0;
const KIND_SOFT_LIGHT: f32 = 9.0;
const KIND_STAR: f32 = 10.0;
const KIND_GLOW: f32 = 11.0;
const KIND_SOFT_BEAM: f32 = 12.0;

// Antialiased fill coverage for the triangle (v0,v1,v2) at pixel position
// `p` (edge-function inside test + distance-to-nearest-edge feather; works
// for either winding).
fn tri_alpha(p: vec2<f32>, v0: vec2<f32>, v1: vec2<f32>, v2: vec2<f32>) -> f32 {
    let e0 = v1 - v0;
    let e1 = v2 - v1;
    let e2 = v0 - v2;
    let c0 = e0.x * (p.y - v0.y) - e0.y * (p.x - v0.x);
    let c1 = e1.x * (p.y - v1.y) - e1.y * (p.x - v1.x);
    let c2 = e2.x * (p.y - v2.y) - e2.y * (p.x - v2.x);
    let inside = (c0 >= 0.0 && c1 >= 0.0 && c2 >= 0.0) || (c0 <= 0.0 && c1 <= 0.0 && c2 <= 0.0);
    let d0 = abs(c0) / max(length(e0), 1e-6);
    let d1 = abs(c1) / max(length(e1), 1e-6);
    let d2 = abs(c2) / max(length(e2), 1e-6);
    let dist = min(d0, min(d1, d2));
    return clamp(0.5 + select(-dist, dist, inside), 0.0, 1.0);
}

@fragment
fn fs_main(in: VSOut) -> @location(0) vec4<f32> {
    let inst = instances[in.iid];
    if any(in.pos.xy < inst.clip.xy) || any(in.pos.xy >= inst.clip.zw) {
        discard;
    }
    let size = max(inst.pos_size.zw, vec2(0.5, 0.5));
    let px = in.quad_uv * size;
    let kind = inst.params.x;
    var alpha = 1.0;
    var out_color = inst.color;

    if (kind == KIND_SOFT_BEAM) {
        let p = inst.pos_size.xy + px;
        let axis = inst.aux.zw - inst.aux.xy;
        let distance = max(length(axis), 0.5);
        let direction = axis / distance;
        let along = dot(p - inst.aux.xy, direction) / distance;
        let across = abs(dot(p - inst.aux.xy, vec2(-direction.y, direction.x)));
        let width = max(1.0, along * inst.params.y * 0.5);
        alpha = (1.0 - smoothstep(0.25, 1.0, across / width))
            * smoothstep(0.0, 0.08, along) * (1.0 - smoothstep(0.55, 1.0, along));
    } else if (kind == KIND_GLOW) {
        let half_size = inst.aux.zw * 0.5;
        let p = inst.pos_size.xy + px - inst.aux.xy - half_size;
        let d = max(sd_round_box(p, half_size, inst.params.y), 0.0);
        let falloff = 1.0 - smoothstep(0.0, inst.params.z, d);
        alpha = falloff * falloff;
    } else if (kind == KIND_GRADIENT) {
        let half_size = size / 2.0;
        let radius = min(inst.params.y, min(half_size.x, half_size.y));
        alpha = clamp(0.5 - sd_round_box(px - half_size, half_size, radius), 0.0, 1.0);
        let t = select(in.quad_uv.y, in.quad_uv.x, inst.params.z > 0.5);
        out_color = mix(inst.color, inst.aux, t);
    } else if (kind == KIND_SOFT_LIGHT) {
        let d = length(in.quad_uv * 2.0 - vec2(1.0));
        alpha = pow(max(0.0, 1.0 - d * d), 3.0);
    } else if (kind == KIND_STAR) {
        // One concave polygon, so internal fan edges never become visible.
        let p = px - size * 0.5;
        let radius = min(size.x,size.y) * 0.5 - 0.75;
        let count = u32(inst.params.w) * 2u;
        var inside = false;
        var distance = 1e8;
        for (var i = 0u; i < count; i += 1u) {
            let j = (i + 1u) % count;
            let ai = inst.aux.x - 1.57079633 + f32(i) * 6.2831853 / f32(count);
            let aj = inst.aux.x - 1.57079633 + f32(j) * 6.2831853 / f32(count);
            // Every other ray may be shorter.
            let ri = select(1.0,inst.aux.y,i % 4u == 2u);
            let rj = select(1.0,inst.aux.y,j % 4u == 2u);
            let a = vec2(cos(ai),sin(ai)) * radius * select(inst.params.y,ri,i % 2u == 0u);
            let b = vec2(cos(aj),sin(aj)) * radius * select(inst.params.y,rj,j % 2u == 0u);
            let ab = b-a;
            let q = a + ab * clamp(dot(p-a,ab)/max(dot(ab,ab),1e-6),0.0,1.0);
            distance = min(distance,length(p-q));
            if ((a.y > p.y) != (b.y > p.y)) {
                if (p.x < a.x + (p.y-a.y) * (b.x-a.x)/(b.y-a.y)) {inside = !inside;}
            }
        }
        if (inst.params.z > 0.0) {
            alpha = clamp(inst.params.z * 0.5 - distance + 0.5,0.0,1.0);
        } else {alpha = clamp(0.5 + select(-distance,distance,inside),0.0,1.0);}
    } else if (kind == KIND_TEXT) {
        let uv = inst.aux.xy + in.quad_uv * inst.aux.zw;
        let cov = textureSample(t_atlas, s_atlas, uv).r;
        alpha = cov;
    } else if (kind == KIND_VFADE) {
        let end_alpha = inst.params.w;
        // params.y > 0.5 marks vfade_up: the gradient runs bottom -> top.
        let t = select(in.quad_uv.y, 1.0 - in.quad_uv.y, inst.params.y > 0.5);
        alpha = mix(inst.color.a, end_alpha, t);
    } else if (kind == KIND_LINE) {
        // Segment SDF: absolute pixel position inside the padded bounding
        // box, distance to the aux.xy -> aux.zw segment, round caps.
        let p = inst.pos_size.xy + in.quad_uv * size;
        let a = inst.aux.xy;
        let ab = inst.aux.zw - inst.aux.xy;
        let len2 = max(dot(ab, ab), 1e-6);
        let t = clamp(dot(p - a, ab) / len2, 0.0, 1.0);
        let d = length(p - (a + ab * t));
        alpha = clamp(inst.params.y * 0.5 - d + 0.5, 0.0, 1.0);
    } else if (kind == KIND_ARC) {
        let half_size = size / 2.0;
        let r_outer = min(half_size.x, half_size.y);
        let r = length(px - half_size);
        let thickness = max(inst.params.z, 0.5);
        let aa = 1.0;
        let ring = clamp(r_outer - r + aa / 2.0, 0.0, aa)
                 - clamp(r_outer - thickness - r + aa / 2.0, 0.0, aa);
        // Angle from 12 o'clock, clockwise, 0..1.
        let dir = normalize(px - half_size + vec2(1e-5, 1e-5));
        var ang = atan2(dir.x, -dir.y); // -pi..pi, 0 at top
        ang = (ang / (2.0 * 3.14159265) + 1.0) % 1.0;
        let frac = inst.params.w;
        var mask = 1.0;
        if (frac < 1.0) {
            mask = step(ang, frac);
            // Avoid a hairline seam at the start.
            if (ang < 0.002 && frac > 0.002) { mask = 1.0; }
        }
        alpha = clamp(ring, 0.0, 1.0) * mask;
    } else if (kind == KIND_TRI) {
        // Filled triangle: vertices in aux (x0,y0,x1,y1) + params.zw (x2,y2).
        let p = inst.pos_size.xy + in.quad_uv * size;
        let v0 = inst.aux.xy;
        let v1 = inst.aux.zw;
        let v2 = inst.params.zw;
        alpha = tri_alpha(p, v0, v1, v2);
    } else if (kind == KIND_ELLIPSE) {
        // Ellipse after Inigo Quilez (iquilezles.org/articles/distfunctions): exact-ish fill
        // with a 1px feather.
        let half_size = size / 2.0 - vec2(0.5, 0.5);
        let pr = (px - size / 2.0) / half_size;
        let k0 = length(pr);
        let k1 = length(pr / half_size);
        let d = k0 * (k0 - 1.0) / max(k1, 1e-6);
        alpha = clamp(0.5 - d, 0.0, 1.0);
    } else if (kind == KIND_RRECT_STROKE) {
        // Border-only rounded rect.
        let feather = 0.5;
        let half_size = max(inst.aux.zw, vec2(0.5)) / 2.0 - vec2(feather, feather);
        let rad = min(inst.params.y, min(half_size.x, half_size.y));
        let local = inst.pos_size.xy + px - inst.aux.xy;
        let d = sd_round_box(local - half_size - vec2(feather, feather), half_size, rad);
        let border = max(inst.params.z, 0.5);
        alpha = clamp(border - abs(d) + 0.5, 0.0, 1.0);
    } else {
        // Rounded rect (KIND_RRECT).
        let feather = 0.5;
        let half_size = size / 2.0 - vec2(feather, feather);
        let rad = min(inst.params.y, min(half_size.x, half_size.y));
        let d = sd_round_box(px - half_size - vec2(feather, feather), half_size, rad);
        alpha = clamp(0.5 - d, 0.0, 1.0);
    }

    // For KIND_VFADE the mixed value already IS the final alpha (it starts
    // from inst.color.a); everywhere else `alpha` is shape coverage that
    // still needs the instance's straight alpha.
    var out_a = select(out_color.a * alpha, alpha, kind == KIND_VFADE);
    if (kind == KIND_GLOW) {
        // Stable sub-byte alpha dithering breaks up 8-bit bands without
        // animating noise or adding coverage beyond the glow's support.
        // Interleaved gradient noise after Jorge Jimenez.
        let noise = fract(52.9829189 * fract(dot(floor(in.pos.xy), vec2(0.06711056, 0.00583715)))) - 0.5;
        out_a = clamp(out_a + noise / 255.0 * clamp(out_a * 255.0, 0.0, 1.0), 0.0, 1.0);
    }
    return vec4(out_color.rgb, out_a);
}
