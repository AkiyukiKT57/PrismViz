// Pass 4: PostFX — Soft Bloom Extract/Blur + Symmetry Mirror + Beat RGB Split + Radial Motion Blur + Vignette + Film Grain + ACES Filmic

struct PostUniforms {
    resolution: vec2<f32>,
    time: f32,
    beat: f32,

    bloom_strength: f32,
    bloom_threshold: f32,
    rgb_split: f32,
    motion_blur: f32,

    mirror_mode: u32, // 0 = None, 1 = Horiz, 2 = Vert, 3 = Quad
    film_grain: f32,
    vignette: f32,
    exposure: f32,

    blur_dir: vec2<f32>,
    _pad: vec2<f32>,
};

@group(0) @binding(0) var<uniform> u: PostUniforms;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var scene_tex: texture_2d<f32>;
@group(0) @binding(3) var bloom_tex: texture_2d<f32>;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var pts = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>( 3.0,  1.0),
        vec2<f32>(-1.0,  1.0)
    );
    let p = pts[vid];
    var out: VsOut;
    out.pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return out;
}

@fragment
fn fs_bloom_extract(in: VsOut) -> @location(0) vec4<f32> {
    let col = textureSample(scene_tex, samp, in.uv).rgb;
    let lum = dot(col, vec3<f32>(0.2126, 0.7152, 0.0722));
    let soft = smoothstep(u.bloom_threshold - 0.15, u.bloom_threshold + 0.35, lum);
    return vec4<f32>(col * soft, 1.0);
}

@fragment
fn fs_bloom_blur(in: VsOut) -> @location(0) vec4<f32> {
    let texel = u.blur_dir / max(u.resolution * 0.5, vec2<f32>(1.0));
    let weights = array<f32, 5>(0.227027, 0.1945946, 0.1216216, 0.054054, 0.016216);
    var acc = textureSample(scene_tex, samp, in.uv).rgb * weights[0];
    for (var i = 1; i < 5; i = i + 1) {
        let off = texel * f32(i) * 1.85;
        acc += textureSample(scene_tex, samp, clamp(in.uv + off, vec2<f32>(0.0), vec2<f32>(1.0))).rgb * weights[i];
        acc += textureSample(scene_tex, samp, clamp(in.uv - off, vec2<f32>(0.0), vec2<f32>(1.0))).rgb * weights[i];
    }
    return vec4<f32>(acc, 1.0);
}

fn apply_mirror(uv: vec2<f32>) -> vec2<f32> {
    var m = uv;
    if (u.mirror_mode == 1u || u.mirror_mode == 3u) {
        if (m.x > 0.5) { m.x = 1.0 - m.x; }
    }
    if (u.mirror_mode == 2u || u.mirror_mode == 3u) {
        if (m.y > 0.5) { m.y = 1.0 - m.y; }
    }
    return m;
}

fn sample_scene_motion(uv: vec2<f32>) -> vec3<f32> {
    let mb = u.motion_blur * (0.35 + 0.95 * u.beat);
    if (mb < 0.004) {
        return textureSample(scene_tex, samp, uv).rgb;
    }
    let dir = (uv - vec2<f32>(0.5)) * mb * 0.045;
    var acc = vec3<f32>(0.0);
    for (var i = 0; i < 6; i = i + 1) {
        let t = f32(i) / 5.0;
        let suv = clamp(uv - dir * t, vec2<f32>(0.001), vec2<f32>(0.999));
        acc += textureSample(scene_tex, samp, suv).rgb;
    }
    return acc / 6.0;
}

fn aces_tonemap(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

@fragment
fn fs_final(in: VsOut) -> @location(0) vec4<f32> {
    let uv = apply_mirror(in.uv);
    let split = u.rgb_split * 0.012;

    var col: vec3<f32>;
    if (split > 0.0002) {
        let dir = (uv - vec2<f32>(0.5)) * split * 2.2 + vec2<f32>(split * 0.65, 0.0);
        let r = sample_scene_motion(clamp(uv + dir, vec2<f32>(0.001), vec2<f32>(0.999))).r;
        let g = sample_scene_motion(uv).g;
        let b = sample_scene_motion(clamp(uv - dir, vec2<f32>(0.001), vec2<f32>(0.999))).b;
        col = vec3<f32>(r, g, b);
    } else {
        col = sample_scene_motion(uv);
    }

    // Add HDR Bloom
    let bloom = textureSample(bloom_tex, samp, uv).rgb;
    col += bloom * u.bloom_strength;

    // Vignette
    let v_d = length((in.uv - vec2<f32>(0.5)) * vec2<f32>(1.15, 1.0));
    let vig = 1.0 - smoothstep(0.42, 1.15, v_d) * u.vignette;
    col *= vig;

    // Exposure + smooth Filmic tone curve (preserves crisp glass & bright text readability)
    col *= u.exposure;
    let mapped = mix(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), aces_tonemap(col * 1.08), 0.55);

    // Subtle film grain / dither to eliminate gradient banding
    let n = (hash12(in.uv * u.resolution + vec2<f32>(u.time * 47.0, u.time * 19.0)) - 0.5) * u.film_grain;
    let out_col = clamp(mapped + vec3<f32>(n), vec3<f32>(0.0), vec3<f32>(1.0));

    return vec4<f32>(out_col, 1.0);
}
