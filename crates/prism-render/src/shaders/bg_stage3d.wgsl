// Pass 1: Background (Custom Image / Cover Blur / Fluid Mesh) + True 3D Raymarched Stage
// Supports:
//  - style 0: GlassSlab (thick bevelled translucent acrylic/glass block with refracted album art)
//  - style 1: CdJewel (transparent jewel case + half-ejected spinning iridescent CD)
//  - style 2: VinylSleeve (matte sleeve + half-ejected spinning grooved vinyl record)
//  - style 3: RetroCassette (translucent retro cassette + dual rotating reels)
//  - True mirror floor reflection + soft contact shadow

struct StageUniforms {
    resolution: vec2<f32>,
    time: f32,
    beat: f32,

    bass: f32,
    mid: f32,
    treble: f32,
    bg_mode: u32, // 0 = CustomImage, 1 = CoverBlur, 2 = FluidMesh

    bg_blur: f32,
    bg_brightness: f32,
    bg_saturation: f32,
    bg_beat_zoom: f32,

    bg_drift: f32,
    stage_enabled: u32,
    stage_style: u32, // 0 = GlassSlab, 1 = CdJewel, 2 = Vinyl, 3 = Cassette
    stage_scale: f32,

    stage_pos: vec2<f32>,
    yaw_rad: f32,
    pitch_rad: f32,

    roll_rad: f32,
    slab_thickness: f32,
    corner_radius: f32,
    glass_ior: f32,

    glass_frosted: f32,
    rim_glow: f32,
    specular_sweep: f32,
    float_amp: f32,

    float_sway_rad: f32,
    beat_bounce: f32,
    floor_reflection: f32,
    floor_offset: f32,

    disc_extrude: f32,
    disc_rpm: f32,
    has_custom_bg: u32,
    bg_fit: u32, // 0 = FillCrop, 1 = AmbientGlow (流光扩图), 2 = SoftMirror (柔焦扩图)

    bg_c0: vec4<f32>,
    bg_c1: vec4<f32>,
    bg_c2: vec4<f32>,
    bg_c3: vec4<f32>,
    glass_tint: vec4<f32>,
    // x = active bg texture aspect (w/h), y = ambient_feather, z = ambient_glow, w = reserved
    ambient_params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: StageUniforms;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var cover_tex: texture_2d<f32>;
@group(0) @binding(3) var bg_tex: texture_2d<f32>;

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

fn sat_adjust(c: vec3<f32>, sat: f32) -> vec3<f32> {
    let l = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    return mix(vec3<f32>(l), c, sat);
}

fn rot2(a: f32) -> mat2x2<f32> {
    let c = cos(a);
    let s = sin(a);
    return mat2x2<f32>(c, -s, s, c);
}

fn rotate_y(p: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3<f32>(p.x * c + p.z * s, p.y, -p.x * s + p.z * c);
}

fn rotate_x(p: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3<f32>(p.x, p.y * c - p.z * s, p.y * s + p.z * c);
}

fn rotate_z(p: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3<f32>(p.x * c - p.y * s, p.x * s + p.y * c, p.z);
}

fn sample_tex_raw(uv: vec2<f32>, use_cover: bool) -> vec3<f32> {
    let suv = clamp(uv, vec2<f32>(0.002), vec2<f32>(0.998));
    if (use_cover) {
        return textureSampleLevel(cover_tex, samp, suv, 0.0).rgb;
    } else {
        return textureSampleLevel(bg_tex, samp, suv, 0.0).rgb;
    }
}

fn ign_noise(px: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(px, vec2<f32>(0.06711056, 0.00583715))));
}

fn sample_tex_vogel_blur(uv: vec2<f32>, use_cover: bool, radius: f32, tex_ar: f32, px: vec2<f32>, safe_inset: f32) -> vec3<f32> {
    let lo = vec2<f32>(safe_inset);
    let hi = vec2<f32>(1.0 - safe_inset);
    if (radius < 0.0008) {
        return sample_tex_raw(clamp(uv, lo, hi), use_cover);
    }
    let ar = vec2<f32>(1.0 / max(tex_ar, 0.25), 1.0);
    // Golden-angle Vogel disk rotated per pixel via Interleaved Gradient Noise -> zero ghosting / ringing
    let base_angle = ign_noise(px) * 6.2831853;
    let golden = 2.39996323;
    var acc = vec3<f32>(0.0);
    var wsum = 0.0;
    const TAPS: i32 = 24;
    for (var i = 0; i < TAPS; i = i + 1) {
        let fi = f32(i) + 0.5;
        let r_norm = sqrt(fi / f32(TAPS));
        let ang = fi * golden + base_angle;
        let off = vec2<f32>(cos(ang), sin(ang)) * (r_norm * radius) * ar;
        // Smooth Gaussian radial falloff weight
        let w = exp(-r_norm * r_norm * 2.1);
        let suv = clamp(uv + off, lo, hi);
        acc += sample_tex_raw(suv, use_cover) * w;
        wsum += w;
    }
    return acc / max(wsum, 0.0001);
}

fn mirror_fold_uv(p: vec2<f32>) -> vec2<f32> {
    // Seamless triangle-wave mirror across [0, 1] so boundary pixels match with 0 discontinuity
    return abs(fract((p + 1.0) * 0.5) * 2.0 - 1.0);
}

fn sample_bg_tex_blurred(uv_in: vec2<f32>, use_cover: bool, blur_amt: f32) -> vec3<f32> {
    let canvas_ar = u.resolution.x / max(u.resolution.y, 1.0);
    let tex_ar = max(u.ambient_params.x, 0.05);
    let ratio = canvas_ar / tex_ar;
    let px = uv_in * u.resolution;

    // Option 1/2: AmbientGlow (流光扩图) / SoftMirror (柔焦扩图) when image aspect mismatches canvas
    if (u.bg_fit != 0u && abs(ratio - 1.0) > 0.035) {
        let zoom = 1.0 + u.bg_beat_zoom * u.beat;
        let z_uv = (uv_in - 0.5) / zoom + 0.5;

        // Exact aspect-preserving CONTAIN coordinates so the entire album cover stays uncropped
        var fit_uv = z_uv;
        if (ratio > 1.0) {
            fit_uv.x = (z_uv.x - 0.5) * ratio + 0.5;
        } else {
            fit_uv.y = (z_uv.y - 0.5) / ratio + 0.5;
        }

        // Signed distance along ONLY the extended axis (left/right for 1:1 on 16:9, top/bottom for 16:9 on 9:16)
        let axis_sdf = select(
            abs(fit_uv.y - 0.5) - 0.5,
            abs(fit_uv.x - 0.5) - 0.5,
            ratio > 1.0
        );

        let feather = clamp(u.ambient_params.y, 0.008, 0.35);
        let is_glow = (u.bg_fit == 1u);
        let glow_amt = select(0.0, clamp(u.ambient_params.z, 0.0, 1.5), is_glow);

        // 1) Intact center image layer (crystal clear when blur == 0, or respects user blur)
        let center_col = sample_tex_vogel_blur(fit_uv, use_cover, blur_amt * 0.055, tex_ar, px, 0.002);

        // Early-out well inside the sharp center region to save GPU texture taps
        if (axis_sdf < -feather * 1.15) {
            return center_col;
        }

        // 2) Seamless edge-matched silky ambient wing outpaint
        let t = u.time * max(u.bg_drift, 0.24) * 0.72;
        let outward = smoothstep(-feather * 0.35, 0.40, axis_sdf);

        // Pull ambient sampling slightly inward past thin album borders (e.g. white frames/barcodes)
        // and stretch softly outward so colors flow continuously from the artwork's real edge tones
        var ext_uv = fit_uv;
        if (ratio > 1.0) {
            if (fit_uv.x < 0.0) {
                ext_uv.x = clamp(0.055 + (-fit_uv.x) * 0.42, 0.05, 0.42);
            } else if (fit_uv.x > 1.0) {
                ext_uv.x = clamp(0.945 - (fit_uv.x - 1.0) * 0.42, 0.58, 0.95);
            }
        } else {
            if (fit_uv.y < 0.0) {
                ext_uv.y = clamp(0.055 + (-fit_uv.y) * 0.42, 0.05, 0.42);
            } else if (fit_uv.y > 1.0) {
                ext_uv.y = clamp(0.945 - (fit_uv.y - 1.0) * 0.42, 0.58, 0.95);
            }
        }

        // Organic silk flow advection for 流光扩图 (zero distortion at seam, flowing smoothly outward)
        let flow_warp = vec2<f32>(
            sin(fit_uv.y * 3.2 + t * 1.05 + cos(fit_uv.x * 2.1 - t * 0.6)) * 0.095,
            cos(fit_uv.x * 2.9 - t * 0.85 + sin(fit_uv.y * 2.6 + t * 0.7)) * 0.095
        ) * outward * min(glow_amt, 1.3);

        let wing_uv = mirror_fold_uv(ext_uv + flow_warp);
        // Wide buttery Vogel bokeh radius: completely melts sharp pixel art / typography into pure creamy color clouds
        let wing_blur_r = max(blur_amt * 0.06, 0.065) + outward * (0.145 + 0.045 * glow_amt);
        var wing_col = sample_tex_vogel_blur(wing_uv, use_cover, wing_blur_r, tex_ar, px, 0.05);

        if (is_glow) {
            // Flowing luminous silk aurora (流光) combining edge-matched bokeh + organic fluid light ribbons
            let p_wing = (uv_in - 0.5) * vec2<f32>(canvas_ar, 1.0);
            let w1 = 0.5 + 0.5 * sin(p_wing.x * 3.1 - p_wing.y * 2.0 - t * 1.15 + sin(p_wing.y * 3.8 + t * 0.5) * 0.9);
            let w2 = 0.5 + 0.5 * cos(p_wing.x * 2.0 + p_wing.y * 3.5 + t * 0.82 - cos(p_wing.x * 2.9 - t * 0.4) * 0.7);
            let silk = pow(w1 * 0.62 + w2 * 0.38, 1.5);
            let highlight = pow(w1 * w2, 1.85);

            // Blend progressively with the cover's own 4-color FluidMesh aurora further out so wings glow like liquid light
            let aurora_col = eval_fluid_mesh(uv_in);
            let vivid_edge = sat_adjust(wing_col, 1.0 + 0.36 * glow_amt);
            let base_wing = mix(vivid_edge, aurora_col, 0.26 * outward * min(glow_amt, 1.0));

            wing_col = base_wing * (0.78 + 0.30 * silk * glow_amt + 0.10 * u.beat * glow_amt)
                     + mix(vivid_edge, aurora_col, 0.45) * (0.24 * highlight * glow_amt * outward);
        } else {
            // SoftMirror: calm, ultra-smooth creamy bokeh extension
            wing_col = sat_adjust(wing_col, 1.08) * 0.86;
        }

        // Gentle outer corner depth falloff so foreground typography & spectrum stay razor-crisp
        let far_fade = 1.0 - 0.15 * smoothstep(0.18, 0.75, axis_sdf);
        wing_col *= far_fade;

        // Ultra-smooth feathered transition melting intact image into outer luminous flow
        let wing_mask = smoothstep(-feather, feather * 0.48, axis_sdf);
        var blended = mix(center_col, wing_col, wing_mask);

        // Subtle luminous mist kiss right across the transition boundary
        let seam_halo = exp(-pow(axis_sdf / max(feather * 0.85, 0.02), 2.0)) * 0.055 * glow_amt;
        blended += sat_adjust(wing_col, 1.22) * seam_halo;
        return blended;
    }

    // Default Option 0: FillCrop (full-bleed aspect-correct crop for both cover & custom wallpaper)
    let drift_amp = smoothstep(0.0, 0.12, blur_amt) * 0.85 + 0.15;
    let zoom = 1.0 + u.bg_beat_zoom * u.beat + 0.024 * drift_amp * sin(u.time * u.bg_drift * 0.5);
    let drift = vec2<f32>(
        sin(u.time * u.bg_drift * 0.37) * 0.012,
        cos(u.time * u.bg_drift * 0.29) * 0.009
    ) * drift_amp;
    var uv = (uv_in - 0.5) / zoom + 0.5 + drift;

    if (use_cover) {
        uv = (uv - 0.5) / 1.10 + 0.5;
    }
    if (ratio > 1.0) {
        uv.y = (uv.y - 0.5) / ratio + 0.5;
    } else {
        uv.x = (uv.x - 0.5) * ratio + 0.5;
    }
    uv = clamp(uv, vec2<f32>(0.002), vec2<f32>(0.998));

    return sample_tex_vogel_blur(uv, use_cover, blur_amt * 0.055, tex_ar, px, 0.002);
}

fn eval_fluid_mesh(uv: vec2<f32>) -> vec3<f32> {
    let t = u.time * max(u.bg_drift, 0.15) * 0.55;
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (uv - 0.5) * vec2<f32>(aspect, 1.0);
    // Smooth domain warp
    let warp = vec2<f32>(
        sin(p.y * 2.1 + t * 1.1) * 0.28 + cos(p.x * 1.7 - t * 0.8) * 0.22,
        cos(p.x * 2.3 + t * 0.9) * 0.26 + sin(p.y * 1.9 + t * 1.2) * 0.20
    );
    p += warp * (0.75 + u.bass * 0.25);

    let o0 = vec2<f32>(cos(t * 0.7) * 0.55 - 0.25, sin(t * 0.5) * 0.35 + 0.15);
    let o1 = vec2<f32>(sin(t * 0.6) * 0.55 + 0.35, cos(t * 0.8) * 0.38 - 0.12);
    let o2 = vec2<f32>(cos(t * 0.5 + 2.1) * 0.50, sin(t * 0.7 + 1.4) * 0.45 - 0.25);
    let o3 = vec2<f32>(sin(t * 0.4 + 4.0) * 0.45, cos(t * 0.6 + 3.2) * 0.40 + 0.28);

    let w0 = exp(-dot(p - o0, p - o0) * 1.65);
    let w1 = exp(-dot(p - o1, p - o1) * 1.55);
    let w2 = exp(-dot(p - o2, p - o2) * 1.85);
    let w3 = exp(-dot(p - o3, p - o3) * 1.40) + 0.35;

    let col = (u.bg_c0.rgb * w0 + u.bg_c1.rgb * w1 + u.bg_c2.rgb * w2 + u.bg_c3.rgb * w3)
        / (w0 + w1 + w2 + w3);
    // Subtle luminous silk ribbons
    let ribbon = 0.5 + 0.5 * sin(p.x * 3.5 + p.y * 2.2 - t * 1.3);
    let boosted = col * (0.82 + 0.28 * ribbon + 0.12 * u.beat);
    return boosted;
}

fn eval_background(uv: vec2<f32>) -> vec3<f32> {
    var col: vec3<f32>;
    if (u.bg_mode == 2u) {
        col = eval_fluid_mesh(uv);
    } else if (u.bg_mode == 0u && u.has_custom_bg == 1u) {
        col = sample_bg_tex_blurred(uv, false, u.bg_blur);
    } else {
        col = sample_bg_tex_blurred(uv, true, u.bg_blur);
    }
    col = sat_adjust(col, u.bg_saturation) * u.bg_brightness;
    // Ambient studio horizon gradient for depth (suppressed on unblurred full-bleed wallpapers)
    let blur_fade = smoothstep(0.0, 0.14, u.bg_blur) + select(0.0, 1.0, u.bg_mode == 2u);
    let horizon = exp(-pow((uv.y - 0.58) * 3.2, 2.0)) * 0.08 * clamp(blur_fade, 0.0, 1.0);
    col += mix(u.bg_c0.rgb, u.bg_c1.rgb, uv.x) * horizon;
    return max(col, vec3<f32>(0.0));
}

// --- 3D Stage Transform & SDF Helpers ---

struct CardXform {
    center: vec3<f32>,
    yaw: f32,
    pitch: f32,
    roll: f32,
    scale: f32,
};

fn get_card_xform() -> CardXform {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let bob = sin(u.time * 1.35) * u.float_amp + u.beat * u.beat_bounce * 0.055;
    let sway_y = sin(u.time * 0.78) * u.float_sway_rad;
    let sway_p = cos(u.time * 0.62) * u.float_sway_rad * 0.55;
    let beat_z = u.beat * u.beat_bounce * 0.18;

    var xf: CardXform;
    xf.center = vec3<f32>(
        u.stage_pos.x * 1.08 * (aspect / 1.7777),
        u.stage_pos.y * 0.85 + bob,
        beat_z
    );
    xf.yaw = u.yaw_rad + sway_y;
    xf.pitch = u.pitch_rad + sway_p - u.beat * u.beat_bounce * 0.04;
    xf.roll = u.roll_rad + sin(u.time * 0.52) * u.float_sway_rad * 0.25;
    xf.scale = max(u.stage_scale, 0.25);
    return xf;
}

fn world_to_local(p: vec3<f32>, xf: CardXform) -> vec3<f32> {
    var q = (p - xf.center) / xf.scale;
    // Inverse of R = R_y(yaw) * R_x(pitch) * R_z(roll)
    q = rotate_y(q, -xf.yaw);
    q = rotate_x(q, -xf.pitch);
    q = rotate_z(q, -xf.roll);
    return q;
}

fn dir_world_to_local(d: vec3<f32>, xf: CardXform) -> vec3<f32> {
    var q = rotate_y(d, -xf.yaw);
    q = rotate_x(q, -xf.pitch);
    q = rotate_z(q, -xf.roll);
    return q;
}

fn dir_local_to_world(d: vec3<f32>, xf: CardXform) -> vec3<f32> {
    var q = rotate_z(d, xf.roll);
    q = rotate_x(q, xf.pitch);
    q = rotate_y(q, xf.yaw);
    return q;
}

fn sd_round_box(p: vec3<f32>, b: vec3<f32>, r: f32) -> f32 {
    let q = abs(p) - b + vec3<f32>(r);
    return length(max(q, vec3<f32>(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0) - r;
}

fn sd_disc_z(p: vec3<f32>, radius: f32, half_thick: f32, bevel: f32) -> f32 {
    let d_rad = length(p.xy) - (radius - bevel);
    let d_z = abs(p.z) - (half_thick - bevel);
    return length(max(vec2<f32>(d_rad, d_z), vec2<f32>(0.0))) + min(max(d_rad, d_z), 0.0) - bevel;
}

fn slab_half_extents() -> vec3<f32> {
    if (u.stage_style == 1u) {
        // CD Jewel Case (slightly wider for left spine)
        return vec3<f32>(0.68, 0.61, max(u.slab_thickness * 0.55, 0.028));
    } else if (u.stage_style == 2u) {
        // Vinyl Sleeve
        return vec3<f32>(0.63, 0.63, max(u.slab_thickness * 0.36, 0.022));
    } else if (u.stage_style == 3u) {
        // Retro Cassette (1.58:1 aspect)
        return vec3<f32>(0.76, 0.48, max(u.slab_thickness * 0.72, 0.045));
    }
    // GlassSlab
    return vec3<f32>(0.64, 0.64, max(u.slab_thickness * 0.5, 0.025));
}

fn slab_bevel_radius(ext: vec3<f32>) -> f32 {
    return min(u.corner_radius, min(ext.x, min(ext.y, ext.z * 0.92)));
}

// Returns vec2(signed_distance, material_id: 1.0 = slab/case, 2.0 = disc)
fn map_local(p: vec3<f32>) -> vec2<f32> {
    let ext = slab_half_extents();
    // Rounded corners in XY, sleek chamfered bevel in Z
    let xy_r = min(u.corner_radius, min(ext.x, ext.y) * 0.96);
    let z_bevel = min(ext.z * 0.34, 0.022);
    let q2 = abs(p.xy) - (ext.xy - vec2<f32>(xy_r));
    let d2 = length(max(q2, vec2<f32>(0.0))) + min(max(q2.x, q2.y), 0.0) - xy_r;
    let dz = abs(p.z) - (ext.z - z_bevel);
    let d_slab = length(max(vec2<f32>(d2, dz), vec2<f32>(0.0))) + min(max(d2, dz), 0.0) - z_bevel;

    var res = vec2<f32>(d_slab, 1.0);

    // Half-ejected spinning disc for CdJewel (1) and VinylSleeve (2)
    if ((u.stage_style == 1u || u.stage_style == 2u) && u.disc_extrude > 0.02) {
        let disc_r = select(0.585, 0.545, u.stage_style == 1u);
        let disc_x = ext.x * 0.14 + u.disc_extrude * 0.56;
        let disc_z = -ext.z * 0.18;
        let dp = p - vec3<f32>(disc_x, 0.0, disc_z);
        var d_disc = sd_disc_z(dp, disc_r, 0.011, 0.003);
        // Carve center spindle hole for CD / Vinyl
        let hole_r = select(0.032, 0.105, u.stage_style == 1u);
        let d_hole = hole_r - length(dp.xy);
        d_disc = max(d_disc, d_hole);

        if (d_disc < res.x) {
            res = vec2<f32>(d_disc, 2.0);
        }
    }
    return res;
}

fn calc_local_normal(p: vec3<f32>) -> vec3<f32> {
    let e = 0.0014;
    let k1 = vec3<f32>( 1.0, -1.0, -1.0);
    let k2 = vec3<f32>(-1.0, -1.0,  1.0);
    let k3 = vec3<f32>(-1.0,  1.0, -1.0);
    let k4 = vec3<f32>( 1.0,  1.0,  1.0);
    return normalize(
        k1 * map_local(p + k1 * e).x +
        k2 * map_local(p + k2 * e).x +
        k3 * map_local(p + k3 * e).x +
        k4 * map_local(p + k4 * e).x
    );
}

fn rainbow_iridescence(phase: f32) -> vec3<f32> {
    return 0.55 + 0.45 * cos(6.28318 * (phase + vec3<f32>(0.0, 0.33, 0.67)));
}

fn shade_hit(
    p_local: vec3<f32>,
    n_local: vec3<f32>,
    rd_local: vec3<f32>,
    mat_id: f32,
    screen_uv: vec2<f32>,
    xf: CardXform,
    is_reflection: bool
) -> vec4<f32> {
    let ext = slab_half_extents();
    let v = -rd_local;
    let ndotv = clamp(dot(n_local, v), 0.0, 1.0);
    let fresnel = pow(1.0 - ndotv, 3.2);

    // Studio 3-point lighting in world space transformed to local
    let l1 = normalize(dir_world_to_local(normalize(vec3<f32>(0.65, 0.78, 0.85)), xf));
    let l2 = normalize(dir_world_to_local(normalize(vec3<f32>(-0.80, 0.25, 0.55)), xf));
    let h1 = normalize(l1 + v);
    let h2 = normalize(l2 + v);
    let spec1 = pow(max(dot(n_local, h1), 0.0), 72.0);
    let spec2 = pow(max(dot(n_local, h2), 0.0), 36.0);

    // Animated diagonal studio specular sweep light across the glass surface
    let sweep_cycle = fract(u.time * 0.16 + 0.18) * 3.2 - 1.6;
    let diag = p_local.x * 0.75 + p_local.y * 0.65;
    let sweep_band = exp(-pow((diag - sweep_cycle) * 5.2, 2.0)) * u.specular_sweep * (0.45 + 0.55 * max(n_local.z, 0.0));
    let sweep_band2 = exp(-pow((diag - sweep_cycle + 0.24) * 14.0, 2.0)) * u.specular_sweep * 0.45 * max(n_local.z, 0.0);

    // --- MATERIAL 2: Spinning CD or Vinyl Disc ---
    if (mat_id > 1.5) {
        let disc_x = ext.x * 0.14 + u.disc_extrude * 0.56;
        let dp = p_local.xy - vec2<f32>(disc_x, 0.0);
        let r = length(dp);
        let spin = -u.time * (u.disc_rpm * 0.10472);
        let rdp = rot2(spin) * dp;
        let angle = atan2(dp.y, dp.x);
        let r_angle = atan2(rdp.y, rdp.x);

        if (u.stage_style == 1u) {
            // Rainbow iridescent metallic CD
            let inner_hub = 0.20;
            if (r < inner_hub) {
                // Transparent acrylic inner clamping ring
                let bg = eval_background(screen_uv + n_local.xy * 0.02);
                let col = mix(bg, vec3<f32>(0.88, 0.92, 0.98), 0.35 + fresnel * 0.55) + vec3<f32>(spec1 * 0.8);
                return vec4<f32>(col, 0.78);
            }
            let base_metal = vec3<f32>(0.76, 0.80, 0.86);
            let aniso = pow(abs(sin(angle * 2.0 - 0.65)), 5.0);
            let aniso2 = pow(abs(sin(angle * 2.0 + 0.85)), 9.0);
            let rainbow = rainbow_iridescence(angle * 0.48 + r * 1.4 + sin(u.time * 0.4) * 0.15);
            let groove_micro = 0.95 + 0.05 * sin(r * 240.0);
            // Subtle inner printed artwork tint ring
            let label_uv = rdp / 0.55 * 0.5 + 0.5;
            let art = textureSampleLevel(cover_tex, samp, clamp(label_uv, vec2<f32>(0.01), vec2<f32>(0.99)), 0.0).rgb;
            var col = mix(base_metal, art * 0.95, 0.24) * groove_micro;
            col += rainbow * (aniso * 0.72 + aniso2 * 0.45 + fresnel * 0.35);
            col += vec3<f32>(1.0) * (spec1 * 0.85 + spec2 * 0.30);
            return vec4<f32>(col, 1.0);
        } else {
            // Black grooved Vinyl Record with spinning center cover label!
            let label_r = 0.215;
            if (r < label_r) {
                let luv = rdp / (label_r * 2.0) + 0.5;
                let art = textureSampleLevel(cover_tex, samp, clamp(luv, vec2<f32>(0.01), vec2<f32>(0.99)), 0.0).rgb;
                let diff = 0.65 + 0.35 * max(dot(n_local, l1), 0.0);
                let col = art * diff + vec3<f32>(spec1 * 0.18);
                return vec4<f32>(col, 1.0);
            }
            // Concentric audio grooves & track gaps
            let grooves = 0.5 + 0.5 * sin(r * 310.0 + sin(r_angle * 3.0) * 0.25);
            let track_gap = smoothstep(0.006, 0.0, abs(r - 0.36)) + smoothstep(0.005, 0.0, abs(r - 0.48));
            let base_vinyl = vec3<f32>(0.035, 0.037, 0.042) * (0.85 + 0.30 * grooves);
            // Iconic butterfly anisotropic specular sheen
            let butterfly = pow(abs(sin(angle * 2.0 - 0.85)), 7.0) * (0.65 + 0.35 * grooves);
            let butterfly2 = pow(abs(sin(angle * 2.0 + 0.70)), 14.0) * 0.35;
            let sheen_tint = mix(vec3<f32>(0.82, 0.86, 0.95), u.glass_tint.rgb, 0.28);
            var col = base_vinyl + sheen_tint * (butterfly * 0.44 + butterfly2 * 0.32 + track_gap * 0.06);
            col += vec3<f32>(1.0) * spec1 * 0.32 + u.glass_tint.rgb * fresnel * 0.25;
            return vec4<f32>(col, 1.0);
        }
    }

    // --- MATERIAL 1: Slab / Jewel Case / Vinyl Sleeve / Retro Cassette ---
    let uv_raw = vec2<f32>(
        (p_local.x / ext.x) * 0.5 + 0.5,
        0.5 - (p_local.y / ext.y) * 0.5
    );
    let front_mask = smoothstep(0.35, 0.82, n_local.z);
    let side_mask = 1.0 - smoothstep(0.35, 0.85, abs(n_local.z));

    // === STYLE 3: RETRO TRANSLUCENT CASSETTE ===
    if (u.stage_style == 3u) {
        let bg_refr = eval_background(clamp(screen_uv + n_local.xy * 0.035, vec2<f32>(0.01), vec2<f32>(0.99)));
        // Smoked translucent acrylic shell
        var shell = mix(bg_refr * 0.55 + vec3<f32>(0.06, 0.065, 0.08), u.glass_tint.rgb * 0.25, 0.22);
        // Inner sticker artwork region (upper 68%)
        let in_label = uv_raw.x > 0.08 && uv_raw.x < 0.92 && uv_raw.y > 0.08 && uv_raw.y < 0.74;
        // Center transparent reel window
        let in_window = uv_raw.x > 0.21 && uv_raw.x < 0.79 && uv_raw.y > 0.33 && uv_raw.y < 0.59;

        if (front_mask > 0.2 && in_label && !in_window) {
            let luv = vec2<f32>((uv_raw.x - 0.08) / 0.84, (uv_raw.y - 0.08) / 0.66);
            let art = textureSampleLevel(cover_tex, samp, clamp(luv, vec2<f32>(0.01), vec2<f32>(0.99)), 0.0).rgb;
            let stripe = smoothstep(0.02, 0.0, abs(uv_raw.y - 0.20));
            shell = mix(shell, art * 0.92 + vec3<f32>(stripe * 0.12), front_mask * 0.92);
        }
        if (front_mask > 0.2 && in_window) {
            // Dark recessed window + dual rotating toothed tape reels!
            var win_col = vec3<f32>(0.03, 0.035, 0.045);
            let spin = -u.time * (u.disc_rpm * 0.10472) * 1.4;
            let reel_l = vec2<f32>(0.34, 0.46);
            let reel_r = vec2<f32>(0.66, 0.46);
            let aspect_c = ext.x / ext.y;
            let dl = (uv_raw - reel_l) * vec2<f32>(aspect_c, 1.0);
            let dr = (uv_raw - reel_r) * vec2<f32>(aspect_c, 1.0);
            let rl = length(dl);
            let rr = length(dr);
            // Magnetic tape pack rings (left fuller early, right fuller later)
            if (rl < 0.21 && rl > 0.095) {
                win_col = vec3<f32>(0.11, 0.08, 0.06) * (0.9 + 0.1 * sin(rl * 280.0));
            }
            if (rr < 0.175 && rr > 0.095) {
                win_col = vec3<f32>(0.11, 0.08, 0.06) * (0.9 + 0.1 * sin(rr * 280.0));
            }
            // White rotating toothed hubs
            let draw_hub = (rl < 0.095 && rl > 0.045) || (rr < 0.095 && rr > 0.045);
            if (draw_hub) {
                let d_use = select(dr, dl, rl < 0.095);
                let a = atan2(d_use.y, d_use.x) + spin;
                let teeth = smoothstep(0.25, 0.65, cos(a * 6.0));
                win_col = mix(vec3<f32>(0.88, 0.88, 0.84), vec3<f32>(0.25, 0.26, 0.28), teeth * 0.55);
            }
            shell = mix(shell, win_col, front_mask * 0.94);
        }
        // Bottom cassette bridge trapezoid accent
        if (front_mask > 0.2 && uv_raw.y > 0.78 && abs(uv_raw.x - 0.5) < 0.34) {
            shell = mix(shell, vec3<f32>(0.10, 0.10, 0.12), front_mask * 0.6);
        }
        shell += u.glass_tint.rgb * (fresnel * u.rim_glow * 0.55 + side_mask * 0.22);
        shell += vec3<f32>(1.0, 0.97, 0.92) * (spec1 * 0.75 + sweep_band * 0.45);
        return vec4<f32>(shell, 1.0);
    }

    // === STYLE 2: VINYL SLEEVE ===
    if (u.stage_style == 2u) {
        let art = textureSampleLevel(cover_tex, samp, clamp(uv_raw, vec2<f32>(0.004), vec2<f32>(0.996)), 0.0).rgb;
        let diff = 0.68 + 0.34 * max(dot(n_local, l1), 0.0) + 0.14 * max(dot(n_local, l2), 0.0);
        // Subtle matte cardboard wear/sheen on sleeve
        let spine_crease = smoothstep(0.012, 0.0, abs(uv_raw.x - 0.04)) * 0.12;
        var col = art * diff * (1.0 - spine_crease);
        // Side cardboard edge
        col = mix(col, art * 0.42 + vec3<f32>(0.10, 0.095, 0.09), side_mask * 0.75);
        col += vec3<f32>(1.0, 0.98, 0.95) * (spec1 * 0.22 + sweep_band * 0.16);
        col += u.glass_tint.rgb * fresnel * u.rim_glow * 0.28;
        return vec4<f32>(col, 1.0);
    }

    // === STYLE 0 (GLASS SLAB) & STYLE 1 (CD JEWEL CASE) ===
    // Snell's Law optical refraction through outer crystal glass layer onto embedded album artwork!
    let eta = 1.0 / max(u.glass_ior, 1.1);
    let refr_local = refract(rd_local, n_local, eta);
    let refr_depth = ext.z * 0.42;
    let refr_p = p_local + refr_local * (refr_depth / max(abs(refr_local.z), 0.35));

    // Booklet UV (for CdJewel, left 10% is clear ridged plastic spine)
    var art_uv = vec2<f32>(
        (refr_p.x / ext.x) * 0.5 + 0.5,
        0.5 - (refr_p.y / ext.y) * 0.5
    );
    var in_spine = false;
    if (u.stage_style == 1u) {
        if (uv_raw.x < 0.095) {
            in_spine = true;
        } else {
            art_uv.x = (art_uv.x - 0.095) / 0.905;
        }
    }

    // Inner artwork frame border (creates authentic thick clear acrylic border on thick glass slabs;
    // shrinks smoothly to 0 for thin flat editorial album jackets!)
    let glass_frame_factor = smoothstep(0.032, 0.075, u.slab_thickness);
    let border_pad = select(0.032 * glass_frame_factor, 0.015, u.stage_style == 1u);
    let inner_uv = (art_uv - border_pad) / (1.0 - 2.0 * border_pad);
    let inside_art = !in_spine
        && inner_uv.x >= 0.0 && inner_uv.x <= 1.0
        && inner_uv.y >= 0.0 && inner_uv.y <= 1.0;

    let art_sample = textureSampleLevel(
        cover_tex,
        samp,
        clamp(inner_uv, vec2<f32>(0.002), vec2<f32>(0.998)),
        0.0
    ).rgb;

    // Chromatic refracted background seen through the clear glass edges / acrylic sides!
    let refr_world = dir_local_to_world(refr_local, xf);
    let refr_uv_r = clamp(screen_uv + refr_world.xy * 0.055, vec2<f32>(0.004), vec2<f32>(0.996));
    let refr_uv_g = clamp(screen_uv + refr_world.xy * 0.062, vec2<f32>(0.004), vec2<f32>(0.996));
    let refr_uv_b = clamp(screen_uv + refr_world.xy * 0.070, vec2<f32>(0.004), vec2<f32>(0.996));
    let bg_refr = vec3<f32>(
        eval_background(refr_uv_r).r,
        eval_background(refr_uv_g).g,
        eval_background(refr_uv_b).b
    );

    // Internal acrylic edge glow picks up the album art's border color (real light piping effect!)
    let edge_art_col = textureSampleLevel(
        cover_tex,
        samp,
        clamp(uv_raw, vec2<f32>(0.02), vec2<f32>(0.98)),
        0.0
    ).rgb;

    // Glass rim / thick side-wall color: refracted background + internal light-piped cover color + acrylic tint
    let depth_band = 0.55 + 0.45 * cos((p_local.z / max(ext.z, 0.01)) * 3.14159);
    let frosted_mix = clamp(u.glass_frosted, 0.0, 1.0);
    var glass_edge_col = mix(bg_refr * 1.15, edge_art_col * 0.82 + u.glass_tint.rgb * 0.32, 0.42 + frosted_mix * 0.35);
    glass_edge_col *= (0.78 + 0.36 * depth_band);
    // Crisp internal bevel reflection lines along front & back glass edges
    let bevel_line = smoothstep(0.18, 0.92, abs(n_local.z)) * smoothstep(0.98, 0.65, abs(n_local.z));
    glass_edge_col += mix(vec3<f32>(0.85, 0.94, 1.0), u.glass_tint.rgb, 0.45) * bevel_line * (0.95 + 0.55 * u.rim_glow);

    var col: vec3<f32>;
    if (in_spine) {
        // Ridged transparent CD jewel case spine
        let ribs = 0.5 + 0.5 * sin(uv_raw.y * 190.0);
        col = mix(bg_refr * 0.7 + vec3<f32>(0.12), vec3<f32>(0.86, 0.90, 0.96), 0.25 + ribs * 0.22);
        col += vec3<f32>(spec1 * 0.7 + fresnel * 0.45);
    } else if (front_mask > 0.25 && inside_art) {
        // Crisp embedded album cover under clear polished glass!
        let art_lit = art_sample * (0.88 + 0.18 * max(dot(n_local, l1), 0.0));
        // Subtle soft fade right at inner acrylic frame border
        let frame_edge = min(
            min(inner_uv.x, 1.0 - inner_uv.x),
            min(inner_uv.y, 1.0 - inner_uv.y)
        );
        let art_alpha = smoothstep(0.0, 0.012, frame_edge) * front_mask;
        // Thin frosted glass veil over cover when glass_frosted is high
        let under_glass = mix(art_lit, mix(art_lit, u.glass_tint.rgb * 0.55 + bg_refr * 0.45, 0.14), frosted_mix * 0.5);
        col = mix(glass_edge_col, under_glass, art_alpha);
    } else {
        // Thick glass sidewall / bevel / clear acrylic outer rim
        col = glass_edge_col;
    }

    // Physical Fresnel glass reflection + studio specular + diagonal glass sweep highlight
    let env_refl = mix(u.bg_c0.rgb, vec3<f32>(0.92, 0.96, 1.0), 0.55);
    col = mix(col, env_refl, fresnel * (0.34 + 0.24 * u.rim_glow));
    col += mix(vec3<f32>(1.0), u.glass_tint.rgb, 0.35) * (fresnel * u.rim_glow * 0.48 * (0.85 + 0.35 * u.beat));
    col += vec3<f32>(1.0, 0.99, 0.98) * (spec1 * 0.85 + spec2 * 0.26 + sweep_band * 0.34 + sweep_band2 * 0.28);

    // Extra crisp double-glint along glass corners
    let corner_highlight = pow(side_mask, 1.4) * (0.35 + 0.65 * fresnel) * u.rim_glow;
    col += mix(vec3<f32>(0.9, 0.96, 1.0), u.glass_tint.rgb, 0.5) * corner_highlight * 0.42;

    if (is_reflection) {
        col *= 0.92;
    }
    return vec4<f32>(col, 1.0);
}

// Raymarch in world space against the transformed 3D card + disc
struct HitResult {
    hit: bool,
    t: f32,
    p_local: vec3<f32>,
    mat_id: f32,
};

fn trace_stage(ro: vec3<f32>, rd: vec3<f32>, xf: CardXform, max_t: f32) -> HitResult {
    var out: HitResult;
    out.hit = false;
    out.t = max_t;
    out.p_local = vec3<f32>(0.0);
    out.mat_id = 0.0;

    // Fast bounding sphere reject around card+disc
    let bs_center = xf.center + vec3<f32>(u.disc_extrude * 0.25 * xf.scale, 0.0, 0.0);
    let bs_r = 1.38 * xf.scale;
    let oc = ro - bs_center;
    let b = dot(oc, rd);
    let c = dot(oc, oc) - bs_r * bs_r;
    let disc = b * b - c;
    if (disc < 0.0) {
        return out;
    }
    let sqrt_d = sqrt(disc);
    var t = max(-b - sqrt_d, 0.05);
    let t_end = min(-b + sqrt_d, max_t);
    if (t > t_end) {
        return out;
    }

    for (var i = 0; i < 64; i = i + 1) {
        let p_world = ro + rd * t;
        let p_local = world_to_local(p_world, xf);
        let d_mat = map_local(p_local);
        let d_world = d_mat.x * xf.scale;
        if (d_world < 0.0009) {
            out.hit = true;
            out.t = t;
            out.p_local = p_local;
            out.mat_id = d_mat.y;
            return out;
        }
        t += max(d_world * 0.92, 0.002);
        if (t > t_end) {
            break;
        }
    }
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    var col = eval_background(in.uv);
    if (u.stage_enabled == 0u) {
        return vec4<f32>(col, 1.0);
    }

    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let ndc = vec2<f32>((in.uv.x * 2.0 - 1.0) * aspect, 1.0 - in.uv.y * 2.0);

    // Perspective studio camera (~34 deg vertical FOV)
    let ro = vec3<f32>(0.0, 0.02, 3.25);
    let rd = normalize(vec3<f32>(ndc * 0.56, -1.65));

    let xf = get_card_xform();

    // Subtle ambient backlight halo behind the floating glass slab
    let card_screen_x = xf.center.x / (3.25 * 0.56 / 1.65);
    let card_screen_y = xf.center.y / (3.25 * 0.56 / 1.65);
    let halo_d = length(ndc - vec2<f32>(card_screen_x, card_screen_y));
    let halo = exp(-halo_d * halo_d * 1.9) * (0.20 + 0.14 * u.beat) * u.rim_glow;
    col += mix(u.glass_tint.rgb, u.bg_c1.rgb, 0.35) * halo;

    // 1. Virtual glossy stage floor (contact shadow + true planar mirror reflection)
    let floor_y = xf.center.y - u.floor_offset * xf.scale;
    if (u.floor_reflection > 0.01 && rd.y < -0.002) {
        let t_floor = (floor_y - ro.y) / rd.y;
        if (t_floor > 0.1 && t_floor < 18.0) {
            let p_floor = ro + rd * t_floor;
            // Soft elliptical contact shadow under slanted floating slab
            let dx = (p_floor.x - (xf.center.x + u.disc_extrude * 0.18 * xf.scale)) / (0.85 * xf.scale);
            let dz = (p_floor.z - xf.center.z) / (0.58 * xf.scale);
            let shadow_d2 = dx * dx + dz * dz;
            let contact_shadow = exp(-shadow_d2 * 1.45) * 0.56 * u.floor_reflection;
            col *= (1.0 - contact_shadow);

            // Subtle floor horizon glow line
            let floor_fade = exp(-max(t_floor - 2.6, 0.0) * 0.32);
            let floor_fresnel = pow(1.0 - clamp(-rd.y, 0.0, 1.0), 2.5);

            // Cast reflected ray upward to reflect the 3D slanted glass slab + disc!
            let r_rd = reflect(rd, vec3<f32>(0.0, 1.0, 0.0));
            let r_hit = trace_stage(p_floor + vec3<f32>(0.0, 0.004, 0.0), r_rd, xf, 6.5);
            if (r_hit.hit) {
                let rn = calc_local_normal(r_hit.p_local);
                let r_rd_local = normalize(dir_world_to_local(r_rd, xf));
                let r_col = shade_hit(r_hit.p_local, rn, r_rd_local, r_hit.mat_id, in.uv, xf, true).rgb;
                let dist_fade = exp(-r_hit.t * 1.15);
                let refl_amt = clamp(u.floor_reflection * dist_fade * (0.48 + 0.52 * floor_fresnel) * floor_fade, 0.0, 0.85);
                col = mix(col, r_col, refl_amt);
            }
        }
    }

    // 2. Primary ray against 3D Glass Slab / CD / Vinyl / Cassette
    let hit = trace_stage(ro, rd, xf, 9.0);
    if (hit.hit) {
        let n_local = calc_local_normal(hit.p_local);
        let rd_local = normalize(dir_world_to_local(rd, xf));
        let shaded = shade_hit(hit.p_local, n_local, rd_local, hit.mat_id, in.uv, xf, false);
        col = mix(col, shaded.rgb, shaded.a);
    }

    return vec4<f32>(col, 1.0);
}
