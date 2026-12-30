// Pass 2: GPU Instanced Anti-Aliased SDF 2D Primitives
// Powers:
//  - Spectrum bars / rounded bars / sharp bars / circular & polygon spectrum
//  - Connected waveform / spectrum lines
//  - 2D / 3D perspective bokeh particles with velocity trails
//  - Analog VU meters (backlit dial + ballistic needle)
//  - Stereo Lissajous phase oscilloscope phosphor traces

struct PrimUniforms {
    resolution: vec2<f32>,
    time: f32,
    beat: f32,
};

struct PrimitiveInstance {
    // p0 = center (x,y) for box/particle/ring, OR start point (x0,y0) for line segment
    p0: vec2<f32>,
    // p1 = half-size (hx,hy) for box/particle/ring, OR end point (x1,y1) for line segment
    p1: vec2<f32>,
    // params = (kind, rotation_or_thickness, corner_radius_or_inner, glow_intensity)
    // kind: 0 = RoundRect/Bar, 1 = LineSegment, 2 = BokehParticle, 3 = RingArc
    params: vec4<f32>,
    color_a: vec4<f32>,
    color_b: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: PrimUniforms;
@group(0) @binding(1) var<storage, read> instances: array<PrimitiveInstance>;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) local_px: vec2<f32>,
    @location(1) half_px: vec2<f32>,
    @location(2) params: vec4<f32>,
    @location(3) color_a: vec4<f32>,
    @location(4) color_b: vec4<f32>,
};

@vertex
fn vs_main(
    @builtin(vertex_index) vid: u32,
    @builtin(instance_index) iid: u32,
) -> VsOut {
    let inst = instances[iid];
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0,  1.0)
    );
    let corner = corners[vid];
    let kind = inst.params.x;
    let glow_pad = max(inst.params.w * 14.0, 4.0);

    var center_px: vec2<f32>;
    var half_px: vec2<f32>;
    var rot = inst.params.y;

    if (kind > 0.5 && kind < 1.5) {
        // Line segment from p0 to p1 (in pixel coordinates)
        let delta = inst.p1 - inst.p0;
        let len = max(length(delta), 0.001);
        center_px = 0.5 * (inst.p0 + inst.p1);
        let thick = max(inst.params.y, 1.0);
        half_px = vec2<f32>(len * 0.5 + thick, thick);
        rot = atan2(delta.y, delta.x);
    } else {
        center_px = inst.p0;
        half_px = inst.p1;
    }

    let padded_half = half_px + vec2<f32>(glow_pad);
    let local_px = corner * padded_half;
    let c = cos(rot);
    let s = sin(rot);
    let world_px = center_px + vec2<f32>(
        local_px.x * c - local_px.y * s,
        local_px.x * s + local_px.y * c
    );

    let ndc = vec2<f32>(
        (world_px.x / u.resolution.x) * 2.0 - 1.0,
        1.0 - (world_px.y / u.resolution.y) * 2.0
    );

    var out: VsOut;
    out.clip_pos = vec4<f32>(ndc, 0.0, 1.0);
    out.local_px = local_px;
    out.half_px = half_px;
    out.params = inst.params;
    out.color_a = inst.color_a;
    out.color_b = inst.color_b;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let kind = in.params.x;
    let glow = in.params.w;

    // 0: Anti-aliased Rounded Rect / Spectrum Bar (with vertical gradient color_a -> color_b)
    if (kind < 0.5) {
        let r = min(in.params.z, min(in.half_px.x, in.half_px.y));
        let q = abs(in.local_px) - (in.half_px - vec2<f32>(r));
        let d = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;

        let core = 1.0 - smoothstep(-0.85, 0.85, d);
        let halo = exp(-max(d, 0.0) / max(glow * 7.5, 1.0)) * glow * 0.36;

        // Vertical gradient along bar (top = color_b, bottom = color_a)
        let t = clamp(0.5 - in.local_px.y / max(in.half_px.y * 2.0, 1.0), 0.0, 1.0);
        let col = mix(in.color_a.rgb, in.color_b.rgb, t);
        let alpha = clamp((core + halo) * mix(in.color_a.a, in.color_b.a, t), 0.0, 1.0);
        if (alpha < 0.002) { discard; }
        // Slight HDR boost on glowing peaks for Bloom pickup
        let hdr = col * (1.0 + core * glow * 0.45);
        return vec4<f32>(hdr * alpha, alpha);
    }

    // 1: Glowing Anti-Aliased Capsule Line Segment (Waveform / Lissajous / VU Needle / Trails)
    if (kind < 1.5) {
        let thick = max(in.params.y, 1.0);
        let seg_half = max(in.half_px.x - thick, 0.0);
        let px = abs(in.local_px.x) - seg_half;
        let d = length(vec2<f32>(max(px, 0.0), in.local_px.y)) - thick;

        let core = 1.0 - smoothstep(-0.75, 0.85, d);
        let halo = exp(-max(d, 0.0) / max(glow * 6.0, 1.2)) * glow * 0.45;
        let t = clamp(in.local_px.x / max(in.half_px.x * 2.0, 1.0) + 0.5, 0.0, 1.0);
        let col = mix(in.color_a.rgb, in.color_b.rgb, t);
        let alpha = clamp((core + halo) * mix(in.color_a.a, in.color_b.a, t), 0.0, 1.0);
        if (alpha < 0.002) { discard; }
        let hdr = col * (1.0 + core * glow * 0.55);
        return vec4<f32>(hdr * alpha, alpha);
    }

    // 2: Soft Bokeh Particle Orb (supports elliptical velocity trail stretch via half_px)
    if (kind < 2.5) {
        let p = in.local_px / max(in.half_px, vec2<f32>(0.5));
        let r2 = dot(p, p);
        if (r2 > 2.8) { discard; }
        let core = exp(-r2 * 2.8);
        let bokeh_ring = exp(-pow((sqrt(r2) - 0.68) * 6.0, 2.0)) * 0.25;
        let halo = exp(-r2 * 0.9) * glow * 0.32;
        let intensity = core + bokeh_ring + halo;
        let col = mix(in.color_a.rgb, in.color_b.rgb, clamp(r2 * 0.6, 0.0, 1.0));
        let alpha = clamp(intensity * in.color_a.a, 0.0, 1.0);
        if (alpha < 0.002) { discard; }
        return vec4<f32>(col * (1.0 + core * glow * 0.5) * alpha, alpha);
    }

    // 3: Crisp Glowing Circle Ring / Gauge Border
    let r_outer = max(in.half_px.x, 1.0);
    let thickness = max(in.params.z, 1.5);
    let dist = abs(length(in.local_px) - (r_outer - thickness * 0.5)) - thickness * 0.5;
    let core = 1.0 - smoothstep(-0.8, 0.85, dist);
    let halo = exp(-max(dist, 0.0) / max(glow * 5.0, 1.0)) * glow * 0.35;
    let alpha = clamp((core + halo) * in.color_a.a, 0.0, 1.0);
    if (alpha < 0.002) { discard; }
    let col = in.color_a.rgb * (1.0 + core * glow * 0.4);
    return vec4<f32>(col * alpha, alpha);
}
