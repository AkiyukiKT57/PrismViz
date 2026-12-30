use crate::lyrics::{Lyrics, parse_lyrics};
use image::{Rgba, RgbaImage};
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::{Accessor, ItemKey};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TrackMetadata {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub format_badge: String,
    #[serde(skip)]
    pub cover_art: Option<RgbaImage>,
    #[serde(skip)]
    pub embedded_lyrics: Option<String>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct ColorPalette {
    pub primary: [f32; 3],
    pub secondary: [f32; 3],
    pub accent: [f32; 3],
    pub deep: [f32; 3],
}

impl Default for ColorPalette {
    fn default() -> Self {
        Self {
            primary: [0.35, 0.72, 1.00],
            secondary: [0.85, 0.36, 0.96],
            accent: [0.22, 0.95, 0.85],
            deep: [0.06, 0.08, 0.16],
        }
    }
}

pub fn read_metadata(path: &Path) -> TrackMetadata {
    let mut meta = TrackMetadata::default();
    let Ok(probe) = Probe::open(path) else {
        return meta;
    };
    let Ok(tagged_file) = probe.read() else {
        return meta;
    };

    let props = tagged_file.properties();
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("AUDIO")
        .to_uppercase();
    let sr_khz = props
        .sample_rate()
        .map(|sr| format!("{:.1}kHz", sr as f32 / 1000.0))
        .unwrap_or_default();
    let bit_str = props
        .bit_depth()
        .map(|b| format!("{b}bit"))
        .or_else(|| props.audio_bitrate().map(|k| format!("{k}kbps")))
        .unwrap_or_default();

    meta.format_badge = match (bit_str.is_empty(), sr_khz.is_empty()) {
        (false, false) => format!("{ext} · {bit_str} / {sr_khz}"),
        (false, true) => format!("{ext} · {bit_str}"),
        (true, false) => format!("{ext} · {sr_khz}"),
        (true, true) => ext,
    };

    if let Some(tag) = tagged_file
        .primary_tag()
        .or_else(|| tagged_file.first_tag())
    {
        meta.title = tag.title().map(|s| s.to_string()).unwrap_or_default();
        meta.artist = tag.artist().map(|s| s.to_string()).unwrap_or_default();
        meta.album = tag.album().map(|s| s.to_string()).unwrap_or_default();

        // Check standard Lyrics item plus common Vorbis/ID3 custom lyric tags (LYRICS, SYNCEDLYRICS, UNSYNCEDLYRICS)
        if let Some(lyrics_item) = tag.get_string(&ItemKey::Lyrics) {
            meta.embedded_lyrics = Some(lyrics_item.to_string());
        } else {
            for item in tag.items() {
                if let ItemKey::Unknown(k) = item.key() {
                    let ku = k.to_ascii_uppercase();
                    if ku.contains("LYRIC") || ku == "SYLT" || ku == "USLT" {
                        if let Some(txt) = item.value().text() {
                            if !txt.trim().is_empty() {
                                meta.embedded_lyrics = Some(txt.to_string());
                                break;
                            }
                        }
                    }
                }
            }
        }

        if let Some(pic) = tag.pictures().first() {
            if let Ok(dyn_img) = image::load_from_memory(pic.data()) {
                meta.cover_art = Some(dyn_img.to_rgba8());
            }
        }
    }
    meta
}

/// Extract a harmonious 4-color palette from album art using hue/saturation binning.
pub fn extract_palette(img: &RgbaImage) -> ColorPalette {
    let w = img.width().max(1);
    let h = img.height().max(1);
    let step_x = (w / 48).max(1);
    let step_y = (h / 48).max(1);

    // 12 hue buckets + dark bucket
    let mut buckets = [(0.0f32, 0.0f32, 0.0f32, 0.0f32); 12];
    let mut deep_acc = (0.0f32, 0.0f32, 0.0f32, 0.0f32);

    for y in (0..h).step_by(step_y as usize) {
        for x in (0..w).step_by(step_x as usize) {
            let p = img.get_pixel(x, y);
            let r = p[0] as f32 / 255.0;
            let g = p[1] as f32 / 255.0;
            let b = p[2] as f32 / 255.0;
            let max_c = r.max(g).max(b);
            let min_c = r.min(g).min(b);
            let delta = max_c - min_c;
            let sat = if max_c > 1e-4 { delta / max_c } else { 0.0 };
            let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;

            if lum < 0.35 {
                let w_dark = 1.0 - lum;
                deep_acc.0 += r * w_dark;
                deep_acc.1 += g * w_dark;
                deep_acc.2 += b * w_dark;
                deep_acc.3 += w_dark;
            }

            if delta > 0.06 && lum > 0.12 && lum < 0.94 {
                let hue = if (max_c - r).abs() < 1e-5 {
                    ((g - b) / delta).rem_euclid(6.0)
                } else if (max_c - g).abs() < 1e-5 {
                    (b - r) / delta + 2.0
                } else {
                    (r - g) / delta + 4.0
                };
                let bin = ((hue / 6.0 * 12.0) as usize).min(11);
                let weight = (sat * sat + 0.15) * (1.0 - (lum - 0.55).abs());
                buckets[bin].0 += r * weight;
                buckets[bin].1 += g * weight;
                buckets[bin].2 += b * weight;
                buckets[bin].3 += weight;
            }
        }
    }

    let mut ranked: Vec<(usize, f32, [f32; 3])> = buckets
        .iter()
        .enumerate()
        .filter(|(_, b)| b.3 > 0.01)
        .map(|(idx, b)| (idx, b.3, [b.0 / b.3, b.1 / b.3, b.2 / b.3]))
        .collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));

    let def = ColorPalette::default();
    let primary = ranked.first().map(|x| boost_vibrance(x.2)).unwrap_or(def.primary);
    let secondary = ranked
        .iter()
        .skip(1)
        .find(|x| hue_dist(x.0, ranked[0].0) >= 2)
        .or_else(|| ranked.get(1))
        .map(|x| boost_vibrance(x.2))
        .unwrap_or(def.secondary);
    let accent = ranked
        .iter()
        .skip(1)
        .find(|x| hue_dist(x.0, ranked[0].0) >= 4)
        .or_else(|| ranked.get(2))
        .map(|x| boost_vibrance(x.2))
        .unwrap_or(def.accent);
    let deep = if deep_acc.3 > 0.01 {
        [
            (deep_acc.0 / deep_acc.3 * 0.55).clamp(0.03, 0.18),
            (deep_acc.1 / deep_acc.3 * 0.55).clamp(0.03, 0.18),
            (deep_acc.2 / deep_acc.3 * 0.55).clamp(0.05, 0.24),
        ]
    } else {
        [primary[0] * 0.12, primary[1] * 0.12, primary[2] * 0.16]
    };

    ColorPalette {
        primary,
        secondary,
        accent,
        deep,
    }
}

fn hue_dist(a: usize, b: usize) -> usize {
    let d = a.abs_diff(b);
    d.min(12 - d)
}

fn boost_vibrance(c: [f32; 3]) -> [f32; 3] {
    let avg = (c[0] + c[1] + c[2]) / 3.0;
    [
        (avg + (c[0] - avg) * 1.25).clamp(0.10, 1.0),
        (avg + (c[1] - avg) * 1.25).clamp(0.10, 1.0),
        (avg + (c[2] - avg) * 1.25).clamp(0.10, 1.0),
    ]
}

/// Generate a high-resolution procedural modern cover artwork (768x768) for instant demo preview.
pub fn generate_demo_cover() -> RgbaImage {
    let size = 768u32;
    let mut img = RgbaImage::new(size, size);
    let s = size as f32;

    for y in 0..size {
        for x in 0..size {
            let u = x as f32 / s;
            let v = y as f32 / s;
            let px = u * 2.0 - 1.0;
            let py = 1.0 - v * 2.0; // +Y up

            // Deep cosmic twilight backdrop
            let mut r = 0.05 + 0.14 * (1.0 - v) + 0.24 * (-((px + 0.35).powi(2) + (py - 0.30).powi(2)) * 2.2).exp();
            let mut g = 0.06 + 0.10 * (1.0 - v) + 0.42 * (-((px - 0.38).powi(2) + (py + 0.15).powi(2)) * 2.4).exp();
            let mut b = 0.14 + 0.24 * (1.0 - v) + 0.58 * (-((px + 0.15).powi(2) + (py + 0.25).powi(2)) * 1.8).exp();

            // Glowing synth sun / moon orb
            let sun_d = ((px - 0.04).powi(2) + (py - 0.12).powi(2)).sqrt();
            let sun_glow = (-sun_d * 3.4).exp() * 0.72;
            r += sun_glow * 1.05;
            g += sun_glow * 0.42;
            b += sun_glow * 0.85;

            if sun_d < 0.34 {
                let edge = ((0.34 - sun_d) * 35.0).clamp(0.0, 1.0);
                let grad = ((py - 0.12 + 0.34) / 0.68).clamp(0.0, 1.0);
                // Horizon scanline slices in lower half of sun
                let stripe = if py < 0.08 {
                    let wave = ((py * 28.0).sin() + 0.35).clamp(0.0, 1.0);
                    if wave < 0.18 { 0.15 } else { 1.0 }
                } else {
                    1.0
                };
                let sr = 1.0;
                let sg = 0.28 + 0.64 * grad;
                let sb = 0.68 - 0.26 * grad;
                r = r * (1.0 - edge * stripe) + sr * (edge * stripe);
                g = g * (1.0 - edge * stripe) + sg * (edge * stripe);
                b = b * (1.0 - edge * stripe) + sb * (edge * stripe);
            }

            // Glass prism triangle silhouette + rainbow dispersion beam
            let tri_h = 0.46;
            let ty = py + 0.14;
            let in_tri = ty > -0.18 && ty < tri_h && px.abs() < (tri_h - ty) * 0.62;
            let tri_dist = ((px.abs() - (tri_h - ty) * 0.62).abs())
                .min((ty + 0.18).abs())
                .min((tri_h - ty).abs());
            if in_tri {
                let facet = 0.45 + 0.55 * (px * 1.8 + 0.5).clamp(0.0, 1.0);
                r = r * 0.45 + 0.18 * facet + 0.25 * (1.0 - (tri_dist * 18.0).min(1.0));
                g = g * 0.45 + 0.55 * facet + 0.40 * (1.0 - (tri_dist * 18.0).min(1.0));
                b = b * 0.45 + 0.78 * facet + 0.50 * (1.0 - (tri_dist * 18.0).min(1.0));
            }
            if ty > -0.20 && ty < tri_h + 0.02 && px.abs() < (tri_h - ty) * 0.65 + 0.03 {
                let rim = (-tri_dist * 75.0).exp();
                r += rim * 0.85;
                g += rim * 0.95;
                b += rim * 1.10;
            }

            // Dispersed spectrum beam leaving right side of prism
            if px > 0.08 {
                let beam_center = -0.02 - (px - 0.08) * 0.18;
                let beam_w = 0.03 + (px - 0.08) * 0.22;
                let d_beam = (py - beam_center) / beam_w;
                if d_beam.abs() < 1.3 {
                    let intensity = (-d_beam * d_beam * 2.2).exp() * (1.0 - px * 0.25) * 0.78;
                    let t_spec = (d_beam * 0.5 + 0.5).clamp(0.0, 1.0);
                    r += intensity * (1.0 - t_spec * 0.8).clamp(0.0, 1.0);
                    g += intensity * (1.0 - (t_spec - 0.5).abs() * 2.0).clamp(0.0, 1.0);
                    b += intensity * (t_spec * 1.1).clamp(0.0, 1.0);
                }
            }

            // Reflective cyber horizon grid at bottom
            if py < -0.30 {
                let depth = (-0.28 - py).max(0.01);
                let gx = (px / depth * 1.6).fract().abs();
                let gz = (0.35 / depth).fract().abs();
                let line = ((-gx.min(1.0 - gx) * 35.0).exp() + (-gz.min(1.0 - gz) * 28.0).exp())
                    .min(1.0)
                    * ((-depth * 2.4).exp() * 0.85);
                r += line * 0.25;
                g += line * 0.82;
                b += line * 1.0;
            }

            // Subtle frame inner hairline border
            let border = u.min(1.0 - u).min(v.min(1.0 - v));
            if border > 0.035 && border < 0.039 {
                r += 0.28;
                g += 0.32;
                b += 0.40;
            }

            let to_u8 = |val: f32| (val.clamp(0.0, 1.0).powf(1.0 / 1.12) * 255.0) as u8;
            img.put_pixel(x, y, Rgba([to_u8(r), to_u8(g), to_u8(b), 255]));
        }
    }
    img
}

pub fn generate_demo_lyrics() -> Lyrics {
    parse_lyrics(
        r#"
[00:01.000]<00:01.000>夜<00:01.350>色<00:01.700>漫<00:02.050>过<00:02.450>折<00:02.850>射<00:03.200>的<00:03.500>棱<00:03.850>镜<00:04.200>边<00:04.550>缘<00:04.950>
[00:01.000]Nightlight bends across the prism edge
[00:05.200]<00:05.200>低<00:05.550>音<00:05.900>在<00:06.250>悬<00:06.600>浮<00:06.950>玻<00:07.300>璃<00:07.650>板<00:08.000>间<00:08.350>轻<00:08.700>颤<00:09.100>
[00:05.200]Sub-bass shimmers through floating glass
[00:09.400]<00:09.400>Neon <00:09.850>waves <00:10.300>drift <00:10.750>across <00:11.200>the <00:11.550>midnight <00:12.150>glass<00:12.850>
[00:09.400]霓虹声浪掠过午夜玻璃
[00:13.200]<00:13.200>每<00:13.550>一<00:13.850>帧<00:14.200>声<00:14.600>波<00:14.950>都<00:15.300>在<00:15.650>光<00:16.050>影<00:16.400>里<00:16.750>盛<00:17.100>开<00:17.650>
[00:13.200]Every frame blooms in light and sound
[00:18.000]<00:18.000>Stereo <00:18.600>echoes <00:19.200>spinning <00:19.850>into <00:20.400>gold<00:21.300>
[00:18.000]立体声回响旋转成金色流光
"#,
    )
}
