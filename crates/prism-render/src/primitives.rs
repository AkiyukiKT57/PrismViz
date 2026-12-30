use bytemuck::{Pod, Zeroable};
use prism_audio::AudioFrame;
use prism_scene::{BarStyle, RetroMetersConfig, SpectrumConfig, SpectrumLayout};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct PrimitiveInstance {
    pub p0: [f32; 2],
    pub p1: [f32; 2],
    /// (kind, rot_or_thick, corner_or_ring_thick, glow)
    /// kind: 0.0 = RoundRect/Bar, 1.0 = LineSeg, 2.0 = BokehParticle, 3.0 = CircleRing
    pub params: [f32; 4],
    pub color_a: [f32; 4],
    pub color_b: [f32; 4],
}

pub fn emit_spectrum(
    cfg: &SpectrumConfig,
    audio: &AudioFrame,
    width: f32,
    height: f32,
    out: &mut Vec<PrimitiveInstance>,
) {
    if !cfg.enabled || audio.spectrum.is_empty() {
        return;
    }

    match cfg.layout {
        SpectrumLayout::RightDocked | SpectrumLayout::BottomFull => {
            emit_linear_spectrum(cfg, audio, width, height, out);
        }
        SpectrumLayout::CircleCenter => {
            emit_circular_spectrum(cfg, audio, width, height, false, out);
        }
        SpectrumLayout::CircleHalo => {
            emit_circle_halo_8d(cfg, audio, width, height, out);
        }
        SpectrumLayout::PolygonCenter => {
            emit_circular_spectrum(cfg, audio, width, height, true, out);
        }
        SpectrumLayout::WaveformLine => {
            emit_waveform_line(cfg, audio, width, height, out);
        }
    }

    if cfg.mini_waveform_under_cover {
        emit_mini_waveform_under_cover(audio, width, height, out);
    }
}

fn emit_linear_spectrum(
    cfg: &SpectrumConfig,
    audio: &AudioFrame,
    width: f32,
    height: f32,
    out: &mut Vec<PrimitiveInstance>,
) {
    let n = audio.spectrum.len();
    let x0 = cfg.anchor[0] * width;
    let base_y = cfg.anchor[1] * height;
    let total_w = cfg.extent[0] * width;
    let max_h = cfg.extent[1] * height * cfg.height_scale;
    let step = total_w / n.max(1) as f32;

    if cfg.style == BarStyle::Line {
        let thick = (height * 0.0032).max(1.8);
        let mut prev: Option<(f32, f32, [f32; 3])> = None;
        for (i, &val) in audio.spectrum.iter().enumerate() {
            let t = i as f32 / (n.saturating_sub(1).max(1)) as f32;
            let x = x0 + (i as f32 + 0.5) * step;
            let y = base_y - val.clamp(0.0, 1.35) * max_h;
            let col = lerp_rgb(cfg.color_from, cfg.color_to, t);
            if let Some((px, py, pcol)) = prev {
                out.push(PrimitiveInstance {
                    p0: [px, py],
                    p1: [x, y],
                    params: [1.0, thick, 0.0, cfg.glow],
                    color_a: [pcol[0], pcol[1], pcol[2], cfg.opacity],
                    color_b: [col[0], col[1], col[2], cfg.opacity],
                });
            }
            prev = Some((x, y, col));
        }
        return;
    }

    let bar_w = (step * cfg.bar_width_ratio.clamp(0.15, 0.95)).max(2.0);
    let half_w = bar_w * 0.5;
    let mirror = cfg.style == BarStyle::MirrorBars;

    for (i, &val) in audio.spectrum.iter().enumerate() {
        let t = i as f32 / (n.saturating_sub(1).max(1)) as f32;
        let h = (val.clamp(0.0, 1.35) * max_h).max(bar_w * 0.55);
        let cx = x0 + (i as f32 + 0.5) * step;
        let cy = if mirror { base_y } else { base_y - h * 0.5 };
        let half_h = if mirror { h * 0.55 } else { h * 0.5 };
        let corner = match cfg.style {
            BarStyle::RoundBars | BarStyle::MirrorBars => half_w.min(half_h),
            BarStyle::SharpBars => 0.0,
            _ => (half_w * 0.25).min(3.0),
        };
        let rot = if cfg.style == BarStyle::SharpBars { 0.10 } else { 0.0 };

        let c_base = lerp_rgb(cfg.color_from, cfg.color_to, t);
        let c_tip = [
            (c_base[0] * 1.25 + 0.12).min(1.0),
            (c_base[1] * 1.25 + 0.12).min(1.0),
            (c_base[2] * 1.25 + 0.12).min(1.0),
        ];

        out.push(PrimitiveInstance {
            p0: [cx, cy],
            p1: [half_w, half_h],
            params: [0.0, rot, corner, cfg.glow * (0.55 + 0.45 * val.min(1.0))],
            color_a: [c_base[0] * 0.72, c_base[1] * 0.72, c_base[2] * 0.80, cfg.opacity * 0.85],
            color_b: [c_tip[0], c_tip[1], c_tip[2], cfg.opacity],
        });
    }
}

fn emit_circular_spectrum(
    cfg: &SpectrumConfig,
    audio: &AudioFrame,
    width: f32,
    height: f32,
    polygon: bool,
    out: &mut Vec<PrimitiveInstance>,
) {
    let n = audio.spectrum.len();
    let cx = cfg.anchor[0] * width;
    let cy = cfg.anchor[1] * height;
    let base_r = cfg.extent[0] * height * (1.0 + audio.beat * cfg.beat_radius_pulse);
    let max_bar = cfg.extent[1] * height * cfg.height_scale;
    let rot_offset = audio.time_sec * cfg.rotation_speed - FRAC_PI_2;
    let sides = cfg.polygon_sides.max(3) as f32;

    // Glowing inner ring accent
    out.push(PrimitiveInstance {
        p0: [cx, cy],
        p1: [base_r, base_r],
        params: [3.0, 0.0, (height * 0.0028).max(2.0), cfg.glow * 0.9],
        color_a: [
            cfg.color_from[0],
            cfg.color_from[1],
            cfg.color_from[2],
            cfg.opacity * 0.58,
        ],
        color_b: [cfg.color_to[0], cfg.color_to[1], cfg.color_to[2], cfg.opacity * 0.58],
    });

    let radius_at = |angle: f32| -> f32 {
        if !polygon {
            base_r
        } else {
            let sector = TAU / sides;
            let local = ((angle - rot_offset).rem_euclid(sector)) - sector * 0.5;
            base_r * (PI / sides).cos() / local.cos().max(0.25)
        }
    };

    if cfg.style == BarStyle::Line {
        let thick = (height * 0.0030).max(1.8);
        let mut pts = Vec::with_capacity(n);
        for (i, &val) in audio.spectrum.iter().enumerate() {
            let t = i as f32 / n.max(1) as f32;
            let ang = rot_offset + t * TAU;
            let r = radius_at(ang) + val.clamp(0.0, 1.35) * max_bar;
            pts.push((cx + ang.cos() * r, cy + ang.sin() * r, lerp_rgb(cfg.color_from, cfg.color_to, t)));
        }
        for i in 0..pts.len() {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            out.push(PrimitiveInstance {
                p0: [a.0, a.1],
                p1: [b.0, b.1],
                params: [1.0, thick, 0.0, cfg.glow],
                color_a: [a.2[0], a.2[1], a.2[2], cfg.opacity],
                color_b: [b.2[0], b.2[1], b.2[2], cfg.opacity],
            });
        }
        return;
    }

    let circum = TAU * base_r;
    let bar_w = (circum / n.max(1) as f32 * cfg.bar_width_ratio.clamp(0.2, 0.9)).max(2.0);
    let half_w = bar_w * 0.5;

    for (i, &val) in audio.spectrum.iter().enumerate() {
        let t = i as f32 / n.max(1) as f32;
        let ang = rot_offset + t * TAU;
        let r0 = radius_at(ang);
        let bar_len = (val.clamp(0.0, 1.35) * max_bar).max(bar_w * 0.75);
        let mid_r = r0 + bar_len * 0.5 + 3.0;
        let px = cx + ang.cos() * mid_r;
        let py = cy + ang.sin() * mid_r;

        // Local Y axis of box points outward along radial angle
        let box_rot = ang + FRAC_PI_2;
        let corner = match cfg.style {
            BarStyle::RoundBars | BarStyle::MirrorBars => half_w.min(bar_len * 0.5),
            BarStyle::SharpBars => 0.0,
            _ => (half_w * 0.25).min(2.5),
        };
        let c_base = lerp_rgb(cfg.color_from, cfg.color_to, (t * 2.0 - 1.0).abs());
        let c_tip = [
            (c_base[0] * 1.25 + 0.14).min(1.0),
            (c_base[1] * 1.25 + 0.14).min(1.0),
            (c_base[2] * 1.25 + 0.14).min(1.0),
        ];

        out.push(PrimitiveInstance {
            p0: [px, py],
            p1: [half_w, bar_len * 0.5],
            params: [0.0, box_rot, corner, cfg.glow * (0.55 + 0.45 * val.min(1.0))],
            color_a: [c_base[0] * 0.78, c_base[1] * 0.78, c_base[2] * 0.85, cfg.opacity * 0.9],
            color_b: [c_tip[0], c_tip[1], c_tip[2], cfg.opacity],
        });
    }
}

/// 8D Sky Halo dual-symmetric radial spectrum + inner sparkling particle bead ring.
fn emit_circle_halo_8d(
    cfg: &SpectrumConfig,
    audio: &AudioFrame,
    width: f32,
    height: f32,
    out: &mut Vec<PrimitiveInstance>,
) {
    let n = audio.spectrum.len().max(16);
    let cx = cfg.anchor[0] * width;
    let cy = cfg.anchor[1] * height;
    let base_r = cfg.extent[0] * height * (1.0 + audio.beat * cfg.beat_radius_pulse);
    let max_bar = cfg.extent[1] * height * cfg.height_scale;
    let rot_offset = audio.time_sec * cfg.rotation_speed - FRAC_PI_2;

    // 1. Soft luminous inner circumference rim
    out.push(PrimitiveInstance {
        p0: [cx, cy],
        p1: [base_r, base_r],
        params: [3.0, 0.0, (height * 0.0022).max(1.6), cfg.glow * 0.75],
        color_a: [
            cfg.color_from[0],
            cfg.color_from[1],
            cfg.color_from[2],
            cfg.opacity * 0.45,
        ],
        color_b: [cfg.color_to[0], cfg.color_to[1], cfg.color_to[2], cfg.opacity * 0.45],
    });

    // 2. Massive sweeping radial bars with smooth 4-lobe symmetry (iconic 8D cloud-halo silhouette!)
    let circum = TAU * base_r;
    let bar_w = (circum / n as f32 * cfg.bar_width_ratio.clamp(0.28, 0.85)).max(1.8);
    let half_w = bar_w * 0.5;
    let spec_len = audio.spectrum.len();

    for i in 0..n {
        let t = i as f32 / n as f32;
        let ang = rot_offset + t * TAU;
        // Fold spectrum smoothly across 2 mirrored halves (top-left/bottom-right sweeping petals)
        let folded = (t * 2.0).fract();
        let sym_u = if folded < 0.5 { folded * 2.0 } else { (1.0 - folded) * 2.0 };
        let f_idx = sym_u * (spec_len.saturating_sub(1)) as f32;
        let i0 = (f_idx.floor() as usize).min(spec_len - 1);
        let i1 = (i0 + 1).min(spec_len - 1);
        let frac = f_idx - f_idx.floor();
        let val = audio.spectrum[i0] * (1.0 - frac) + audio.spectrum[i1] * frac;

        // Smooth angular wave envelope adds organic blooming petals while staying audio-reactive
        let petal = 0.45 + 0.55 * ((ang * 2.0 - 0.6 + audio.time_sec * 0.15).cos().abs());
        let bar_len = ((0.14 + val.clamp(0.0, 1.35) * 1.15) * petal * max_bar).max(height * 0.016);
        let mid_r = base_r + bar_len * 0.5 + 2.0;
        let px = cx + ang.cos() * mid_r;
        let py = cy + ang.sin() * mid_r;
        let box_rot = ang + FRAC_PI_2;

        // Vertical screen-position color tint (top deep electric blue -> bottom bright sky cyan)
        let grad_t = (0.5 - ang.sin() * 0.5).clamp(0.0, 1.0);
        let c_inner = lerp_rgb(cfg.color_from, cfg.color_to, grad_t * 0.72);
        let c_tip = lerp_rgb(cfg.color_from, [0.90, 0.99, 1.0], 0.35);

        out.push(PrimitiveInstance {
            p0: [px, py],
            p1: [half_w, bar_len * 0.5],
            params: [0.0, box_rot, half_w.min(bar_len * 0.5), cfg.glow * (0.48 + 0.52 * val.min(1.0))],
            color_a: [c_inner[0], c_inner[1], c_inner[2], cfg.opacity * 0.84],
            color_b: [c_tip[0], c_tip[1], c_tip[2], cfg.opacity * 0.96],
        });
    }

    // 3. Signature inner sparkling dotted bead ring hugging inside the circle!
    let bead_count = 96usize;
    for b in 0..bead_count {
        let bt = b as f32 / bead_count as f32;
        let ang = -rot_offset * 0.65 + bt * TAU;
        let s_idx = ((bt * 2.0).fract() * (spec_len - 1) as f32) as usize;
        let s_val = audio.spectrum[s_idx.min(spec_len - 1)];
        let jitter_r = (ang * 7.0 + audio.time_sec * 1.4).sin() * (height * 0.008)
            - s_val * (height * 0.018);
        let r_bead = base_r - height * 0.015 + jitter_r;
        let bx = cx + ang.cos() * r_bead;
        let by = cy + ang.sin() * r_bead;
        let rad = (height * (0.0028 + 0.0042 * ((b % 5) as f32 / 4.0) + s_val * 0.003)).clamp(1.6, 9.0);
        let col = lerp_rgb(cfg.color_from, [0.95, 0.99, 1.0], (b % 3) as f32 * 0.3);
        let alpha = (0.42 + 0.52 * s_val.min(1.0)) * cfg.opacity;

        out.push(PrimitiveInstance {
            p0: [bx, by],
            p1: [rad, rad],
            params: [2.0, 0.0, 0.0, cfg.glow * 0.85],
            color_a: [col[0], col[1], col[2], alpha],
            color_b: [cfg.color_to[0], cfg.color_to[1], cfg.color_to[2], alpha * 0.6],
        });
    }
}

/// Crisp pure-white mini waveform dancing directly under the left flat square album cover
/// (signature detail of Editorial Serif OST Showcase).
fn emit_mini_waveform_under_cover(
    audio: &AudioFrame,
    width: f32,
    height: f32,
    out: &mut Vec<PrimitiveInstance>,
) {
    let n = audio.waveform.len();
    if n < 2 {
        return;
    }
    // Aligned horizontally with the left flat square album jacket (`x ~ 5.6%..27.2%`, `y ~ 73.2%`)
    let x0 = width * 0.056;
    let total_w = width * 0.218;
    let cy = height * 0.722;
    let amp = height * 0.022;
    let thick = (height * 0.0016).max(1.25);

    let step = (n / 128).max(1);
    let mut prev: Option<[f32; 2]> = None;
    for i in (0..n).step_by(step) {
        let t = i as f32 / (n - 1) as f32;
        // Gentle tapered ends so waveform merges cleanly with cover corners
        let env = (t * PI).sin().powf(0.35);
        let pt = [x0 + t * total_w, cy - audio.waveform[i] * amp * env];
        if let Some(p0) = prev {
            out.push(PrimitiveInstance {
                p0,
                p1: pt,
                params: [1.0, thick, 0.0, 0.35],
                color_a: [0.96, 0.97, 1.0, 0.92],
                color_b: [1.0, 1.0, 1.0, 0.92],
            });
        }
        prev = Some(pt);
    }
}

fn emit_waveform_line(
    cfg: &SpectrumConfig,
    audio: &AudioFrame,
    width: f32,
    height: f32,
    out: &mut Vec<PrimitiveInstance>,
) {
    let n = audio.waveform.len();
    if n < 2 {
        return;
    }
    let x0 = cfg.anchor[0] * width;
    let cy = cfg.anchor[1] * height;
    let total_w = cfg.extent[0] * width;
    let amp = cfg.extent[1] * height * cfg.height_scale * 0.55;
    let thick = (height * 0.0028).max(1.8);

    for i in 0..n - 1 {
        let t0 = i as f32 / (n - 1) as f32;
        let t1 = (i + 1) as f32 / (n - 1) as f32;
        let p0 = [x0 + t0 * total_w, cy - audio.waveform[i] * amp];
        let p1 = [x0 + t1 * total_w, cy - audio.waveform[i + 1] * amp];
        let c0 = lerp_rgb(cfg.color_from, cfg.color_to, t0);
        let c1 = lerp_rgb(cfg.color_from, cfg.color_to, t1);
        out.push(PrimitiveInstance {
            p0,
            p1,
            params: [1.0, thick, 0.0, cfg.glow],
            color_a: [c0[0], c0[1], c0[2], cfg.opacity],
            color_b: [c1[0], c1[1], c1[2], cfg.opacity],
        });
    }
}

/// Emit Analog Dual-Channel VU Meters & Real-Time Stereo Lissajous Phase Oscilloscope.
pub fn emit_retro_meters(
    cfg: &RetroMetersConfig,
    audio: &AudioFrame,
    width: f32,
    height: f32,
    out: &mut Vec<PrimitiveInstance>,
) {
    let s = height * 0.115 * cfg.scale;

    if cfg.show_vu {
        let base_x = cfg.vu_anchor[0] * width;
        let base_y = cfg.vu_anchor[1] * height;
        let card_w = s * 1.18;
        let card_h = s * 0.88;
        let gap = s * 0.16;

        for (idx, level) in [audio.vu_left, audio.vu_right].into_iter().enumerate() {
            let cx = base_x + card_w * 0.5 + idx as f32 * (card_w + gap);
            let cy = base_y;

            // Warm vintage amber backlit VU housing
            out.push(PrimitiveInstance {
                p0: [cx, cy],
                p1: [card_w * 0.5, card_h * 0.5],
                params: [0.0, 0.0, 10.0, 0.25],
                color_a: [0.18, 0.12, 0.06, 0.84],
                color_b: [0.28, 0.19, 0.09, 0.88],
            });
            // Subtle glass rim border
            out.push(PrimitiveInstance {
                p0: [cx, cy],
                p1: [card_w * 0.49, card_h * 0.48],
                params: [0.0, 0.0, 9.0, 0.0],
                color_a: [0.95, 0.72, 0.34, 0.16],
                color_b: [1.0, 0.84, 0.48, 0.22],
            });

            // Scale tick marks along fan arc
            let pivot_y = cy + card_h * 0.36;
            let arc_r = card_h * 0.64;
            for tick in 0..=10 {
                let f = tick as f32 / 10.0;
                let ang = -FRAC_PI_2 - 0.82 + f * 1.64;
                let inner = arc_r * if tick % 2 == 0 { 0.86 } else { 0.91 };
                let outer = arc_r * 1.02;
                let p0 = [cx + ang.cos() * inner, pivot_y + ang.sin() * inner];
                let p1 = [cx + ang.cos() * outer, pivot_y + ang.sin() * outer];
                let is_red = f >= 0.75;
                let tc = if is_red {
                    [1.0, 0.28, 0.22, 0.95]
                } else {
                    [1.0, 0.88, 0.62, 0.85]
                };
                out.push(PrimitiveInstance {
                    p0,
                    p1,
                    params: [1.0, if tick % 2 == 0 { 2.0 } else { 1.3 }, 0.0, 0.35],
                    color_a: tc,
                    color_b: tc,
                });
            }

            // Ballistic VU Needle
            let clamped = level.clamp(0.0, 1.0);
            let needle_ang = -FRAC_PI_2 - 0.82 + clamped * 1.64;
            let tip = [
                cx + needle_ang.cos() * (arc_r * 1.04),
                pivot_y + needle_ang.sin() * (arc_r * 1.04),
            ];
            let needle_col = if clamped > 0.76 {
                [1.0, 0.36, 0.24, 1.0]
            } else {
                [1.0, 0.95, 0.82, 1.0]
            };
            out.push(PrimitiveInstance {
                p0: [cx, pivot_y],
                p1: tip,
                params: [1.0, 2.2, 0.0, 0.75],
                color_a: [0.95, 0.55, 0.22, 0.95],
                color_b: needle_col,
            });
            // Pivot cap
            out.push(PrimitiveInstance {
                p0: [cx, pivot_y],
                p1: [5.5, 5.5],
                params: [2.0, 0.0, 0.0, 0.4],
                color_a: [1.0, 0.82, 0.45, 1.0],
                color_b: [0.4, 0.25, 0.1, 0.9],
            });
        }
    }

    if cfg.show_lissajous && audio.stereo_xy.len() >= 2 {
        let cx = cfg.lissajous_anchor[0] * width;
        let cy = cfg.lissajous_anchor[1] * height;
        let rad = s * 0.74;
        let pcol = cfg.phosphor_color;

        // Dark CRT oscilloscope bezel & graticule rings
        out.push(PrimitiveInstance {
            p0: [cx, cy],
            p1: [rad, rad],
            params: [2.0, 0.0, 0.0, 0.1],
            color_a: [0.02, 0.06, 0.05, 0.82],
            color_b: [0.01, 0.03, 0.03, 0.78],
        });
        out.push(PrimitiveInstance {
            p0: [cx, cy],
            p1: [rad, rad],
            params: [3.0, 0.0, 2.0, 0.55],
            color_a: [pcol[0], pcol[1], pcol[2], 0.55],
            color_b: [pcol[0], pcol[1], pcol[2], 0.55],
        });
        out.push(PrimitiveInstance {
            p0: [cx, cy],
            p1: [rad * 0.52, rad * 0.52],
            params: [3.0, 0.0, 1.2, 0.2],
            color_a: [pcol[0], pcol[1], pcol[2], 0.22],
            color_b: [pcol[0], pcol[1], pcol[2], 0.22],
        });

        // Crosshair axes (Mid = vertical, Side = horizontal)
        out.push(PrimitiveInstance {
            p0: [cx - rad * 0.86, cy],
            p1: [cx + rad * 0.86, cy],
            params: [1.0, 1.0, 0.0, 0.1],
            color_a: [pcol[0], pcol[1], pcol[2], 0.18],
            color_b: [pcol[0], pcol[1], pcol[2], 0.18],
        });
        out.push(PrimitiveInstance {
            p0: [cx, cy - rad * 0.86],
            p1: [cx, cy + rad * 0.86],
            params: [1.0, 1.0, 0.0, 0.1],
            color_a: [pcol[0], pcol[1], pcol[2], 0.18],
            color_b: [pcol[0], pcol[1], pcol[2], 0.18],
        });

        // Glowing stereo X-Y phosphor beam rotated by 45 deg (standard audio goniometer!)
        let c45 = FRAC_PI_4.cos();
        let s45 = FRAC_PI_4.sin();
        let n = audio.stereo_xy.len();
        let step = (n / 128).max(1);
        let mut prev: Option<[f32; 2]> = None;
        for i in (0..n).step_by(step) {
            let [l, r] = audio.stereo_xy[i];
            let gx = (r - l) * s45;
            let gy = (r + l) * c45;
            let pt = [
                cx + (gx * rad * 0.78).clamp(-rad * 0.92, rad * 0.92),
                cy - (gy * rad * 0.78).clamp(-rad * 0.92, rad * 0.92),
            ];
            if let Some(p0) = prev {
                let fade = i as f32 / n as f32;
                let a = (0.18 + 0.75 * fade).clamp(0.0, 1.0);
                out.push(PrimitiveInstance {
                    p0,
                    p1: pt,
                    params: [1.0, 1.75, 0.0, 0.95],
                    color_a: [pcol[0], pcol[1], pcol[2], a * 0.8],
                    color_b: [(pcol[0] + 0.25).min(1.0), (pcol[1] + 0.15).min(1.0), (pcol[2] + 0.2).min(1.0), a],
                });
            }
            prev = Some(pt);
        }
    }
}

fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}
