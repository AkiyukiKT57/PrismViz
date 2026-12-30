use fontdue::{Font, FontSettings, Metrics};
use image::RgbaImage;
use prism_audio::{AudioFrame, AudioTrack, LyricLine, LyricPlaybackState, LyricWord};
use prism_scene::{InfoLayout, InfoPanelConfig};
use std::collections::HashMap;
use std::path::Path;

struct CachedGlyph {
    metrics: Metrics,
    bitmap: Vec<u8>,
}

/// Crisp CJK-capable typography, frosted glass card, Hi-Res badge, progress bar,
/// word-wrapped bilingual lyrics, instrumental interlude indicator, pixel-level karaoke wipe,
/// plus Minority lower-third, 8D center orb player, and Editorial Serif OST layouts.
pub struct TextOverlayRenderer {
    font: Option<Font>,
    font_bold: Option<Font>,
    font_serif: Option<Font>,
    glyph_cache: HashMap<(char, u16, u8), CachedGlyph>,
    cache_key: String,
    cached_size: (u32, u32),
    buffer: RgbaImage,
}

const FONT_REGULAR: u8 = 0;
const FONT_BOLD: u8 = 1;
const FONT_SERIF: u8 = 2;

#[derive(Clone, Debug)]
struct RenderSpan {
    text: String,
    start_sec: f32,
    end_sec: f32,
    width: f32,
    has_timing: bool,
}

impl TextOverlayRenderer {
    pub fn new(width: u32, height: u32) -> Self {
        let font = load_system_cjk_font(&[
            "/usr/share/fonts/sarasa-gothic/Noto Sans SC (TrueType).otf",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/sarasa-gothic/Sarasa-Regular.ttc",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/usr/share/fonts/dejavu/DejaVuSans.ttf",
        ]);
        let font_bold = load_system_cjk_font(&[
            "/usr/share/fonts/sarasa-gothic/Sarasa-Bold.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc",
            "/usr/share/fonts/sarasa-gothic/Noto Sans SC (TrueType).otf",
            "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
        ]);
        let font_serif = load_system_cjk_font(&[
            "/usr/share/fonts/noto-cjk/NotoSerifCJK-Regular.ttc",
            "/usr/share/fonts/noto/NotoSerif-Regular.ttf",
            "/usr/share/fonts/TTF/DejaVuSerif.ttf",
            "/usr/share/fonts/dejavu/DejaVuSerif.ttf",
            "/usr/share/fonts/wps-fonts/georgia.ttf",
        ]);

        Self {
            font,
            font_bold,
            font_serif,
            glyph_cache: HashMap::with_capacity(2048),
            cache_key: String::new(),
            cached_size: (width, height),
            buffer: RgbaImage::new(width.max(1), height.max(1)),
        }
    }

    /// Re-rasterize overlay when text, progress, or karaoke sweep state changed.
    /// Returns `Some(&RgbaImage)` when texture needs GPU upload.
    pub fn update(
        &mut self,
        width: u32,
        height: u32,
        cfg: &InfoPanelConfig,
        track: &AudioTrack,
        audio: &AudioFrame,
        meters_visible: bool,
    ) -> Option<&RgbaImage> {
        let title = if cfg.title_override.is_empty() {
            &track.metadata.title
        } else {
            &cfg.title_override
        };
        let artist = if cfg.artist_override.is_empty() {
            &track.metadata.artist
        } else {
            &cfg.artist_override
        };
        let album = if cfg.album_override.is_empty() {
            &track.metadata.album
        } else {
            &cfg.album_override
        };
        let badge = if cfg.badge_override.is_empty() {
            &track.metadata.format_badge
        } else {
            &cfg.badge_override
        };

        let lyric_t = (audio.time_sec + cfg.lyric_offset_sec).max(0.0);
        let lyric_state = if cfg.show_lyrics && !track.lyrics.is_empty() && !meters_visible {
            track.lyrics.playback_state(lyric_t)
        } else {
            None
        };

        // Use fine 30Hz buckets during active karaoke word sweeps, line transitions, or intro breathing dots
        let lyric_anim_bucket: i32 = match lyric_state {
            Some(LyricPlaybackState::Active { index, since_start }) => {
                let has_words = track.lyrics.lines[index].has_word_timings();
                if (cfg.karaoke_wipe && has_words) || since_start < 0.40 {
                    (lyric_t * 30.0) as i32
                } else {
                    index as i32
                }
            }
            Some(LyricPlaybackState::InstrumentalIntro { .. })
            | Some(LyricPlaybackState::Interlude { .. }) => (audio.time_sec * 15.0) as i32,
            None => -1,
        };

        let sec_cur = audio.time_sec as u32;
        let prog_bucket = (audio.progress * 360.0) as u32;
        // Minority lower-third has live 3-bar mini EQ emblem that animates smoothly with bass/mid/treble
        let eq_bucket: u32 = if cfg.layout == InfoLayout::MinorityLowerThird {
            ((audio.bass * 12.0) as u32) * 256
                + ((audio.mid * 12.0) as u32) * 16
                + ((audio.treble * 12.0) as u32)
        } else {
            0
        };

        let key = format!(
            "{width}x{height}|{:?}|{}|{}|{}|{}|{}|{}|{}|{sec_cur}|{prog_bucket}|{lyric_anim_bucket}|{eq_bucket}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{:?}|{:?}",
            cfg.layout,
            cfg.enabled,
            cfg.glass_card_bg,
            (cfg.glass_opacity * 100.0) as u32,
            title,
            artist,
            album,
            badge,
            cfg.show_title,
            cfg.show_artist,
            cfg.show_album,
            cfg.show_badge,
            cfg.show_progress,
            cfg.show_lyrics,
            cfg.karaoke_wipe,
            cfg.show_translation,
            (cfg.lyric_offset_sec * 20.0) as i32,
            meters_visible,
            to_rgba(cfg.accent_color, 1.0),
            to_rgba(cfg.text_color, 1.0)
        );

        if key == self.cache_key && self.cached_size == (width, height) {
            return None;
        }
        self.cache_key = key;
        self.cached_size = (width, height);
        if self.buffer.width() != width.max(1) || self.buffer.height() != height.max(1) {
            self.buffer = RgbaImage::new(width.max(1), height.max(1));
        } else {
            self.buffer.as_mut().fill(0);
        }

        if !cfg.enabled || cfg.layout == InfoLayout::Hidden {
            return Some(&self.buffer);
        }

        let w = width as f32;
        let h = height as f32;
        let accent = to_rgba(cfg.accent_color, 1.0);
        let text_col = to_rgba(cfg.text_color, 1.0);
        let muted_col = to_rgba(cfg.text_color, 0.72);
        let faint_col = to_rgba(cfg.text_color, 0.44);

        match cfg.layout {
            InfoLayout::RightOfCover | InfoLayout::GlassCardRight => {
                let card_x = (w * 0.540) as i32;
                let card_w = (w * 0.412) as i32;
                let card_y = (h * 0.135) as i32;
                let card_h = if meters_visible {
                    (h * 0.305) as i32
                } else if cfg.layout == InfoLayout::GlassCardRight {
                    (h * 0.725) as i32
                } else {
                    (h * 0.565) as i32
                };

                if cfg.glass_card_bg {
                    draw_glass_card(
                        &mut self.buffer,
                        card_x,
                        card_y,
                        card_w,
                        card_h,
                        (h * 0.024) as i32,
                        cfg.glass_opacity,
                        cfg.accent_color,
                    );
                }

                let pad_x = (w * 0.025) as i32;
                let x = card_x + pad_x;
                let max_text_w = (card_w - pad_x * 2).max(80) as f32;
                let card_bottom = (card_y + card_h - (h * 0.024) as i32) as f32;
                let mut y = card_y as f32 + h * 0.032;

                // Hi-Res / Audio format pill badge
                if cfg.show_badge && !badge.is_empty() {
                    let b_size = (h * 0.0170).max(12.0);
                    let bw = self.measure_text(badge, b_size, false) + h * 0.026;
                    let bh = b_size * 1.82;
                    draw_rounded_rect(
                        &mut self.buffer,
                        x,
                        y as i32,
                        bw as i32,
                        bh as i32,
                        (bh * 0.5) as i32,
                        to_rgba(cfg.accent_color, 0.22),
                        Some(to_rgba(cfg.accent_color, 0.65)),
                    );
                    self.draw_text(
                        badge,
                        x as f32 + h * 0.013,
                        y + bh * 0.22,
                        b_size,
                        accent,
                        false,
                        max_text_w,
                    );
                    y += bh + h * 0.020;
                }

                // Track title
                if cfg.show_title && !title.is_empty() {
                    let sz = (h * 0.045).max(20.0);
                    self.draw_text_shadow(title, x as f32, y, sz, text_col, true, max_text_w);
                    y += sz * 1.24;
                }

                // Artist & Album
                if cfg.show_artist && !artist.is_empty() {
                    let sz = (h * 0.025).max(14.0);
                    let line = if cfg.show_album && !album.is_empty() {
                        format!("{artist}  ·  {album}")
                    } else {
                        artist.to_string()
                    };
                    self.draw_text_shadow(&line, x as f32, y, sz, muted_col, false, max_text_w);
                    y += sz * 1.52;
                }

                // Capsule Progress Bar + Timecodes
                if cfg.show_progress {
                    let bar_w = max_text_w as i32;
                    let bar_h = (h * 0.0082).max(5.0) as i32;
                    draw_rounded_rect(
                        &mut self.buffer,
                        x,
                        y as i32,
                        bar_w,
                        bar_h,
                        bar_h / 2,
                        [255, 255, 255, 42],
                        None,
                    );
                    let fill_w = ((bar_w as f32 * audio.progress) as i32).max(bar_h);
                    draw_rounded_rect(
                        &mut self.buffer,
                        x,
                        y as i32,
                        fill_w.min(bar_w),
                        bar_h,
                        bar_h / 2,
                        accent,
                        None,
                    );
                    let knob_r = (bar_h as f32 * 0.95) as i32;
                    let kx = (x + fill_w).min(x + bar_w);
                    draw_filled_circle(
                        &mut self.buffer,
                        kx,
                        y as i32 + bar_h / 2,
                        knob_r,
                        [255, 255, 255, 245],
                    );

                    let ts_sz = (h * 0.0165).max(11.0);
                    let cur_str = format_mmss(audio.time_sec);
                    let tot_str = format_mmss(audio.duration_sec);
                    let tot_w = self.measure_text(&tot_str, ts_sz, false);
                    let ts_y = y + bar_h as f32 + h * 0.009;
                    self.draw_text(&cur_str, x as f32, ts_y, ts_sz, muted_col, false, 140.0);
                    self.draw_text(
                        &tot_str,
                        x as f32 + max_text_w - tot_w,
                        ts_y,
                        ts_sz,
                        faint_col,
                        false,
                        140.0,
                    );
                    y += bar_h as f32 + ts_sz * 1.85 + h * 0.016;
                }

                // Synced Line & Word-by-Word Karaoke Lyrics Waterfall
                if let Some(state) = lyric_state {
                    // Subtle divider
                    draw_rounded_rect(
                        &mut self.buffer,
                        x,
                        y as i32,
                        (max_text_w * 0.26) as i32,
                        2,
                        1,
                        to_rgba(cfg.accent_color, 0.48),
                        None,
                    );
                    y += h * 0.022;

                    let is_hero = cfg.layout == InfoLayout::GlassCardRight;
                    let active_sz = if is_hero {
                        (h * 0.032).max(18.0)
                    } else {
                        (h * 0.0255).max(15.0)
                    };
                    let trans_sz = (active_sz * 0.68).max(12.0);
                    let sub_sz = (active_sz * 0.74).max(13.0);
                    let sub_trans_sz = (sub_sz * 0.74).max(11.0);

                    self.draw_lyrics_section(
                        &track.lyrics.lines,
                        state,
                        lyric_t,
                        audio.time_sec,
                        x as f32,
                        y,
                        max_text_w,
                        card_bottom,
                        active_sz,
                        trans_sz,
                        sub_sz,
                        sub_trans_sz,
                        is_hero,
                        cfg,
                    );
                }
            }

            InfoLayout::BottomBar | InfoLayout::CenterOverlay => {
                let sz_t = (h * 0.036).max(16.0);
                let sz_a = (h * 0.021).max(12.0);
                let y_base = if cfg.layout == InfoLayout::BottomBar {
                    h * 0.855
                } else {
                    h * 0.78
                };
                if cfg.show_title && !title.is_empty() {
                    let tw = self.measure_text(title, sz_t, true);
                    self.draw_text_shadow(
                        title,
                        (w - tw) * 0.5,
                        y_base,
                        sz_t,
                        text_col,
                        true,
                        w * 0.85,
                    );
                }
                if cfg.show_artist && !artist.is_empty() {
                    let sub = if cfg.show_badge && !badge.is_empty() {
                        format!("{artist}  ·  {badge}")
                    } else {
                        artist.to_string()
                    };
                    let aw = self.measure_text(&sub, sz_a, false);
                    self.draw_text_shadow(
                        &sub,
                        (w - aw) * 0.5,
                        y_base + sz_t * 1.25,
                        sz_a,
                        muted_col,
                        false,
                        w * 0.85,
                    );
                }
                if cfg.show_progress {
                    let bw = (w * 0.38) as i32;
                    let bh = (h * 0.0055).max(4.0) as i32;
                    let bx = (w as i32 - bw) / 2;
                    let by = (y_base + sz_t * 1.25 + sz_a * 1.55) as i32;
                    draw_rounded_rect(
                        &mut self.buffer,
                        bx,
                        by,
                        bw,
                        bh,
                        bh / 2,
                        [255, 255, 255, 45],
                        None,
                    );
                    let fw = ((bw as f32 * audio.progress) as i32).max(bh);
                    draw_rounded_rect(
                        &mut self.buffer,
                        bx,
                        by,
                        fw.min(bw),
                        bh,
                        bh / 2,
                        accent,
                        None,
                    );
                }
            }

            InfoLayout::MinorityLowerThird => {
                // High-contrast lower-third broadcast tag card:
                // Left slate square with live 3-bar equalizer emblem + flush pure-white Artist/Title block
                // + full-width dark slate footer bar (Format/Genre on left, Album on right, hairline progress).
                let x0 = (w * 0.016).round() as i32;
                let y0 = (h * 0.832).round() as i32;
                let card_w = (w * 0.436).round() as i32;
                let main_h = (h * 0.108).round() as i32;
                let foot_h = (h * 0.031).round() as i32;
                let sq_w = main_h;
                let slate = to_rgba(cfg.accent_color, 0.96);
                let white = [255, 255, 255, 252];
                let ink = [16, 20, 28, 255];

                // 1. Left slate square icon box + live 3-bar white equalizer emblem
                draw_rounded_rect(&mut self.buffer, x0, y0, sq_w, main_h, 0, slate, None);
                let eq_vals = [
                    (0.32 + audio.bass * 0.68).clamp(0.25, 1.0),
                    (0.24 + audio.mid * 0.72).clamp(0.20, 1.0),
                    (0.30 + audio.treble * 0.68).clamp(0.22, 1.0),
                ];
                let eq_pad = (sq_w as f32 * 0.17).round() as i32;
                let eq_inner_w = sq_w - eq_pad * 2;
                let eq_inner_h = main_h - eq_pad * 2;
                let gap = (eq_inner_w as f32 * 0.12).max(3.0) as i32;
                let bar_w = ((eq_inner_w - gap * 2) / 3).max(4);
                for (i, &lv) in eq_vals.iter().enumerate() {
                    let bh = ((eq_inner_h as f32 * lv) as i32).max(6);
                    let bx = x0 + eq_pad + i as i32 * (bar_w + gap);
                    let by = y0 + main_h - eq_pad - bh;
                    draw_rounded_rect(&mut self.buffer, bx, by, bar_w, bh, 0, white, None);
                }

                // 2. Right crisp pure-white Artist + Title bar
                let white_x = x0 + sq_w;
                let white_w = (card_w - sq_w).max(60);
                draw_rounded_rect(&mut self.buffer, white_x, y0, white_w, main_h, 0, white, None);

                let text_x = white_x as f32 + h * 0.018;
                let max_tw = (white_w as f32 - h * 0.032).max(40.0);
                if cfg.show_artist && !artist.is_empty() {
                    let art_up = artist.to_uppercase();
                    let sz_a = (h * 0.034).max(16.0);
                    self.draw_text_styled(
                        &art_up,
                        text_x,
                        y0 as f32 + main_h as f32 * 0.14,
                        sz_a,
                        ink,
                        FONT_BOLD,
                        max_tw,
                    );
                }
                if cfg.show_title && !title.is_empty() {
                    let tit_up = title.to_uppercase();
                    let sz_t = (h * 0.031).max(15.0);
                    self.draw_text_styled(
                        &tit_up,
                        text_x,
                        y0 as f32 + main_h as f32 * 0.52,
                        sz_t,
                        ink,
                        FONT_REGULAR,
                        max_tw,
                    );
                }

                // 3. Bottom flush dark slate footer strip (Badge left, Album right, thin progress bottom)
                let foot_y = y0 + main_h;
                draw_rounded_rect(&mut self.buffer, x0, foot_y, card_w, foot_h, 0, slate, None);
                let sz_f = (h * 0.0185).max(11.0);
                let f_pad = h * 0.010;
                let f_ty = foot_y as f32 + (foot_h as f32 - sz_f) * 0.42;
                if cfg.show_badge && !badge.is_empty() {
                    let b_up = badge.to_uppercase();
                    self.draw_text_styled(
                        &b_up,
                        x0 as f32 + f_pad,
                        f_ty,
                        sz_f,
                        [242, 246, 252, 242],
                        FONT_REGULAR,
                        card_w as f32 * 0.52,
                    );
                }
                if cfg.show_album && !album.is_empty() {
                    let al_up = album.to_uppercase();
                    let al_w = self.measure_text_styled(&al_up, sz_f, FONT_REGULAR).min(card_w as f32 * 0.44);
                    self.draw_text_styled(
                        &al_up,
                        (x0 + card_w) as f32 - f_pad - al_w,
                        f_ty,
                        sz_f,
                        [242, 246, 252, 242],
                        FONT_REGULAR,
                        card_w as f32 * 0.45,
                    );
                }
                if cfg.show_progress {
                    let ph = (h * 0.0032).max(2.0) as i32;
                    let fw = ((card_w as f32 * audio.progress) as i32).clamp(0, card_w);
                    draw_rounded_rect(
                        &mut self.buffer,
                        x0,
                        foot_y + foot_h - ph,
                        fw,
                        ph,
                        0,
                        [255, 255, 255, 235],
                        None,
                    );
                }
            }

            InfoLayout::CenterRingPlayer => {
                // Iconic 8D Sky Halo center floating player:
                // Centered glowing white Title + Artist + horizontal hairline track
                // + sliding circular album-art orb + elapsed & remaining timecodes!
                let cx = w * 0.50;
                let max_tw = w * 0.36;

                if cfg.show_title && !title.is_empty() {
                    let sz_t = (h * 0.044).max(20.0);
                    let tw = self.measure_text_styled(title, sz_t, FONT_BOLD).min(max_tw);
                    // Soft cyan ambient text glow behind crisp white title
                    let glow_col = to_rgba(cfg.accent_color, 0.55);
                    self.draw_text_styled(title, cx - tw * 0.5 + 1.5, h * 0.398 + 1.5, sz_t, glow_col, FONT_BOLD, max_tw);
                    self.draw_text_shadow(title, cx - tw * 0.5, h * 0.398, sz_t, text_col, true, max_tw);
                }
                if cfg.show_artist && !artist.is_empty() {
                    let sz_a = (h * 0.024).max(13.0);
                    let aw = self.measure_text_styled(artist, sz_a, FONT_REGULAR).min(max_tw);
                    self.draw_text_shadow(artist, cx - aw * 0.5, h * 0.456, sz_a, to_rgba(cfg.text_color, 0.92), false, max_tw);
                }

                // Horizontal progress line + sliding circular album-art disc knob
                let track_w = (w * 0.255) as i32;
                let track_x = (cx - track_w as f32 * 0.5).round() as i32;
                let track_y = (h * 0.514).round() as i32;
                let track_h = (h * 0.0024).max(2.0) as i32;
                if cfg.show_progress {
                    draw_rounded_rect(
                        &mut self.buffer,
                        track_x,
                        track_y,
                        track_w,
                        track_h,
                        1,
                        [255, 255, 255, 115],
                        None,
                    );
                    let fill_w = ((track_w as f32 * audio.progress) as i32).clamp(0, track_w);
                    draw_rounded_rect(
                        &mut self.buffer,
                        track_x,
                        track_y,
                        fill_w,
                        track_h,
                        1,
                        [255, 255, 255, 240],
                        None,
                    );
                    // Sliding circular album-art orb knob!
                    let orb_r = (h * 0.026).max(14.0) as i32;
                    let orb_x = track_x + fill_w;
                    let orb_y = track_y + track_h / 2;
                    draw_circular_cover_orb(
                        &mut self.buffer,
                        &track.cover_art,
                        orb_x,
                        orb_y,
                        orb_r,
                        to_rgba(cfg.accent_color, 0.90),
                    );
                }

                // Elapsed & Remaining timestamps centered below track (e.g. `01:15   02:03`)
                let rem_sec = (audio.duration_sec - audio.time_sec).max(0.0);
                let ts_line = format!("{}   {}", format_mmss(audio.time_sec), format_mmss(rem_sec));
                let sz_ts = (h * 0.032).max(15.0);
                let ts_w = self.measure_text_styled(&ts_line, sz_ts, FONT_REGULAR);
                self.draw_text_shadow(
                    &ts_line,
                    cx - ts_w * 0.5,
                    h * 0.548,
                    sz_ts,
                    [255, 255, 255, 245],
                    false,
                    max_tw,
                );
            }

            InfoLayout::EditorialHeader => {
                // Editorial Serif OST showcase layout:
                // 1. Full-width translucent frosted top bar (`From: <Album>` Serif left, stylized Artist right)
                let bar_h = (h * 0.146).round() as i32;
                draw_rounded_rect(
                    &mut self.buffer,
                    0,
                    0,
                    width as i32,
                    bar_h,
                    0,
                    [210, 214, 224, 62],
                    None,
                );
                // Crisp subtle bottom hairline on top banner
                draw_rounded_rect(
                    &mut self.buffer,
                    0,
                    bar_h - 1,
                    width as i32,
                    1,
                    0,
                    [255, 255, 255, 70],
                    None,
                );

                let top_pad_x = w * 0.022;
                if cfg.show_album || cfg.show_badge {
                    let from_src = if !album.is_empty() { album } else { badge };
                    if !from_src.is_empty() {
                        let from_str = format!("From: {from_src}");
                        let sz_from = (h * 0.046).max(20.0);
                        self.draw_text_shadow_styled(
                            &from_str,
                            top_pad_x,
                            (bar_h as f32 - sz_from) * 0.44,
                            sz_from,
                            [255, 255, 255, 248],
                            FONT_SERIF,
                            w * 0.62,
                        );
                    }
                }
                if cfg.show_artist && !artist.is_empty() {
                    let mark = artist.to_uppercase();
                    let sz_mark = (h * 0.044).max(18.0);
                    let mw = self.measure_text_styled(&mark, sz_mark, FONT_BOLD).min(w * 0.30);
                    self.draw_text_shadow_styled(
                        &mark,
                        w - top_pad_x - mw,
                        (bar_h as f32 - sz_mark) * 0.44,
                        sz_mark,
                        [255, 255, 255, 248],
                        FONT_BOLD,
                        w * 0.31,
                    );
                }

                // 2. Hero Giant Serif Track Title & Artist sitting directly below right spectrum baseline
                let hero_x = w * 0.318;
                let hero_max_w = w * 0.642;
                let mut hero_y = h * 0.518;
                if cfg.show_title && !title.is_empty() {
                    // Auto-fit huge Serif title cleanly across the right 64% without ever clipping!
                    let mut sz_t = (h * 0.092).max(28.0);
                    let measured = self.measure_text_styled(title, sz_t, FONT_SERIF);
                    if measured > hero_max_w && measured > 1.0 {
                        sz_t = (sz_t * (hero_max_w / measured)).max(h * 0.048);
                    }
                    self.draw_text_shadow_styled(
                        title,
                        hero_x,
                        hero_y,
                        sz_t,
                        [255, 255, 255, 252],
                        FONT_SERIF,
                        hero_max_w + 4.0,
                    );
                    hero_y += sz_t * 1.15;
                }
                if cfg.show_artist && !artist.is_empty() {
                    let sz_a = (h * 0.052).max(18.0);
                    self.draw_text_shadow_styled(
                        artist,
                        hero_x,
                        hero_y,
                        sz_a,
                        [248, 250, 255, 242],
                        FONT_SERIF,
                        hero_max_w,
                    );
                    hero_y += sz_a * 1.45;
                }

                // Optional subtle active synced lyric line near bottom-right when lyrics are present
                if let Some(LyricPlaybackState::Active { index, .. }) = lyric_state {
                    if let Some(line) = track.lyrics.lines.get(index) {
                        let l_sz = (h * 0.026).max(14.0);
                        let ly = hero_y.max(h * 0.78).min(h * 0.87);
                        self.draw_text_shadow_styled(
                            &line.text,
                            hero_x,
                            ly,
                            l_sz,
                            [255, 255, 255, 220],
                            FONT_SERIF,
                            hero_max_w,
                        );
                        if cfg.show_translation && !line.translations.is_empty() {
                            self.draw_text_shadow_styled(
                                &line.translations[0],
                                hero_x,
                                ly + l_sz * 1.32,
                                l_sz * 0.78,
                                [230, 236, 248, 175],
                                FONT_REGULAR,
                                hero_max_w,
                            );
                        }
                    }
                }

                // Subtle hairline progress bar along very bottom edge of the screen
                if cfg.show_progress {
                    let ph = (h * 0.0038).max(3.0) as i32;
                    let fw = ((w * audio.progress) as i32).clamp(0, width as i32);
                    draw_rounded_rect(&mut self.buffer, 0, height as i32 - ph, width as i32, ph, 0, [255, 255, 255, 34], None);
                    draw_rounded_rect(&mut self.buffer, 0, height as i32 - ph, fw, ph, 0, [255, 255, 255, 210], None);
                }
            }

            InfoLayout::Hidden => {}
        }

        Some(&self.buffer)
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_lyrics_section(
        &mut self,
        lines: &[LyricLine],
        state: LyricPlaybackState,
        lyric_t: f32,
        real_t: f32,
        x: f32,
        mut y: f32,
        max_w: f32,
        bottom_limit: f32,
        active_sz: f32,
        trans_sz: f32,
        sub_sz: f32,
        sub_trans_sz: f32,
        is_hero: bool,
        cfg: &InfoPanelConfig,
    ) {
        match state {
            LyricPlaybackState::InstrumentalIntro {
                next_index,
                until_next_sec,
            }
            | LyricPlaybackState::Interlude {
                next_index: Some(next_index),
                until_next_sec,
                ..
            } => {
                // Draw sleek Apple-Music-style breathing 3-dot instrumental/interlude indicator
                let dot_r = (active_sz * 0.17).max(3.5);
                let dot_gap = dot_r * 3.4;
                let dot_y = y + active_sz * 0.55;
                for i in 0..3 {
                    let phase = real_t * 2.6 - i as f32 * 0.75;
                    let wave = 0.5 + 0.5 * phase.sin();
                    // Countdown cue in final 3.0 seconds before verse enters
                    let countdown = if until_next_sec < 3.0 {
                        let slot = 3.0 - until_next_sec;
                        ((slot - i as f32 * 0.85) / 0.6).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let alpha = (0.28 + 0.42 * wave + 0.30 * countdown).clamp(0.2, 1.0);
                    let r = (dot_r * (0.85 + 0.25 * wave + 0.18 * countdown)).round() as i32;
                    let col = if countdown > 0.3 {
                        to_rgba(cfg.accent_color, alpha)
                    } else {
                        to_rgba(cfg.text_color, alpha)
                    };
                    draw_filled_circle(
                        &mut self.buffer,
                        (x + dot_r + i as f32 * dot_gap) as i32,
                        dot_y as i32,
                        r,
                        col,
                    );
                }
                y += active_sz * 1.45;

                // Softly preview upcoming lines below the interlude indicator
                let preview_count = if is_hero { 3 } else { 2 };
                for k in 0..preview_count {
                    let Some(line) = lines.get(next_index + k) else {
                        break;
                    };
                    let alpha = if k == 0 { 0.48 } else { 0.25 };
                    y = self.draw_passive_lyric_entry(
                        line,
                        x,
                        y,
                        max_w,
                        bottom_limit,
                        sub_sz,
                        sub_trans_sz,
                        alpha,
                        cfg,
                    );
                    if y >= bottom_limit {
                        break;
                    }
                }
            }

            LyricPlaybackState::Interlude {
                prev_index,
                next_index: None,
                ..
            } => {
                // Instrumental outro after the last lyric
                if let Some(last_line) = lines.get(prev_index) {
                    let _ = self.draw_passive_lyric_entry(
                        last_line,
                        x,
                        y,
                        max_w,
                        bottom_limit,
                        sub_sz,
                        sub_trans_sz,
                        0.36,
                        cfg,
                    );
                }
            }

            LyricPlaybackState::Active { index, since_start } => {
                // Smooth ease-out-cubic upward slide-in over the first 0.28s of a new line
                let slide_t = (since_start / 0.28).clamp(0.0, 1.0);
                let ease = 1.0 - (1.0 - slide_t).powi(3);
                let slide_offset = (1.0 - ease) * (active_sz * 0.45);
                y += slide_offset;

                // 1. Previous line (dimmed context, max 1 wrapped line so active stays prominent)
                if index > 0 {
                    let prev = &lines[index - 1];
                    let prev_rows = self.wrap_plain_text(&prev.text, sub_sz, false, max_w, 1);
                    let prev_col = to_rgba(cfg.text_color, 0.34);
                    for row in prev_rows {
                        if y + sub_sz > bottom_limit {
                            break;
                        }
                        self.draw_text(&row, x, y, sub_sz, prev_col, false, max_w);
                        y += sub_sz * 1.38;
                    }
                    y += sub_sz * 0.25;
                }

                // 2. Active line (word-wrapped + true pixel-level karaoke wipe sweep!)
                let cur = &lines[index];
                let wrapped_rows = self.wrap_lyric_spans(cur, active_sz, true, max_w, 3);
                for row in &wrapped_rows {
                    if y + active_sz > bottom_limit {
                        break;
                    }
                    if cfg.karaoke_wipe && cur.has_word_timings() {
                        self.draw_karaoke_row(row, x, y, active_sz, lyric_t, cfg);
                    } else {
                        // Line-level smooth luminous highlight
                        let entry_alpha = (0.65 + 0.35 * ease).clamp(0.0, 1.0);
                        let line_text: String = row.iter().map(|s| s.text.as_str()).collect();
                        self.draw_text_shadow(
                            &line_text,
                            x,
                            y,
                            active_sz,
                            to_rgba(cfg.text_color, entry_alpha),
                            true,
                            max_w + 4.0,
                        );
                    }
                    y += active_sz * 1.34;
                }

                // Bilingual translation(s) directly under the active line
                if cfg.show_translation {
                    let trans_col = to_rgba(cfg.text_color, 0.78);
                    for tr in &cur.translations {
                        let tr_rows = self.wrap_plain_text(tr, trans_sz, false, max_w, 2);
                        for trow in tr_rows {
                            if y + trans_sz > bottom_limit {
                                break;
                            }
                            self.draw_text_shadow(&trow, x, y, trans_sz, trans_col, false, max_w);
                            y += trans_sz * 1.38;
                        }
                    }
                }
                y += active_sz * 0.42;

                // 3. Upcoming lines (gracefully faded preview waterfall)
                let next_count = if is_hero { 3 } else { 2 };
                for k in 1..=next_count {
                    let Some(next_line) = lines.get(index + k) else {
                        break;
                    };
                    if y + sub_sz > bottom_limit {
                        break;
                    }
                    let alpha = match k {
                        1 => 0.46,
                        2 => 0.28,
                        _ => 0.17,
                    };
                    y = self.draw_passive_lyric_entry(
                        next_line,
                        x,
                        y,
                        max_w,
                        bottom_limit,
                        sub_sz,
                        sub_trans_sz,
                        alpha,
                        cfg,
                    );
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_passive_lyric_entry(
        &mut self,
        line: &LyricLine,
        x: f32,
        mut y: f32,
        max_w: f32,
        bottom_limit: f32,
        sz: f32,
        trans_sz: f32,
        alpha: f32,
        cfg: &InfoPanelConfig,
    ) -> f32 {
        let col = to_rgba(cfg.text_color, alpha);
        let rows = self.wrap_plain_text(&line.text, sz, false, max_w, 2);
        for row in rows {
            if y + sz > bottom_limit {
                return bottom_limit;
            }
            self.draw_text(&row, x, y, sz, col, false, max_w);
            y += sz * 1.34;
        }
        if cfg.show_translation && !line.translations.is_empty() {
            let tcol = to_rgba(cfg.text_color, alpha * 0.72);
            let trows = self.wrap_plain_text(&line.translations[0], trans_sz, false, max_w, 1);
            for trow in trows {
                if y + trans_sz > bottom_limit {
                    return bottom_limit;
                }
                self.draw_text(&trow, x, y, trans_sz, tcol, false, max_w);
                y += trans_sz * 1.32;
            }
        }
        y + sz * 0.28
    }

    /// Render a single wrapped row with smooth pixel-level horizontal karaoke wipe & glowing frontier.
    fn draw_karaoke_row(
        &mut self,
        row: &[RenderSpan],
        x0: f32,
        y0: f32,
        size: f32,
        lyric_t: f32,
        cfg: &InfoPanelConfig,
    ) {
        let size_key = (size * 2.0).round() as u16;
        let baseline = y0 + size * 0.85;
        let img_w = self.buffer.width() as i32;
        let img_h = self.buffer.height() as i32;

        let unsung_rgb = cfg.text_color;
        let sung_rgb = cfg.text_color;
        let accent_rgb = cfg.accent_color;
        let unsung_alpha = 0.36f32;
        let shadow_off = (size * 0.055).max(1.2);
        let feather_px = (size * 0.45).clamp(8.0, 20.0);

        let mut pen_x = x0;
        for span in row {
            let wx0 = pen_x;
            let wx1 = pen_x + span.width.max(1.0);

            // Cap visual wipe duration so long instrumental gaps inside a sustained word
            // (like `feels` -> 11s gap -> `like` in Alone.flac) sweep naturally instead of crawling.
            let raw_dur = (span.end_sec - span.start_sec).max(0.06);
            let char_count = span.text.trim().chars().count().max(1);
            let max_natural_dur = if char_count <= 2 { 1.15 } else { 1.80 };
            let sweep_dur = raw_dur.min(max_natural_dur).max(0.08);

            let progress = if !span.has_timing {
                1.0
            } else if lyric_t <= span.start_sec {
                0.0
            } else if lyric_t >= span.start_sec + sweep_dur {
                1.0
            } else {
                ((lyric_t - span.start_sec) / sweep_dur).clamp(0.0, 1.0)
            };

            let is_sweeping = progress > 0.0 && progress < 1.0;
            let wipe_x = wx0 + (wx1 - wx0) * progress;
            // Subtle Apple-Music-style physical micro-lift on the currently singing word
            let lift_y = if is_sweeping {
                -(progress * std::f32::consts::PI).sin() * (size * 0.075)
            } else {
                0.0
            };

            let mut char_x = pen_x;
            for ch in span.text.chars() {
                self.ensure_glyph_cached(ch, size, size_key, FONT_BOLD);
                let Some(cached) = self.glyph_cache.get(&(ch, size_key, FONT_BOLD)) else {
                    continue;
                };
                let metrics = cached.metrics;
                let gx0 = (char_x + metrics.xmin as f32).round() as i32;
                let gy0 = (baseline + lift_y - metrics.height as f32 - metrics.ymin as f32).round() as i32;

                // Soft shadow pass (stronger on sung pixels)
                let sh_gx0 = gx0 + shadow_off.round() as i32;
                let sh_gy0 = gy0 + shadow_off.round() as i32;
                let shadow_strength = 0.25 + 0.36 * progress;

                for row_i in 0..metrics.height {
                    let py = gy0 + row_i as i32;
                    let spy = sh_gy0 + row_i as i32;
                    for col_i in 0..metrics.width {
                        let cov = cached.bitmap[row_i * metrics.width + col_i] as f32 / 255.0;
                        if cov < 0.008 {
                            continue;
                        }
                        let px = gx0 + col_i as i32;
                        let spx = sh_gx0 + col_i as i32;

                        if spx >= 0 && spx < img_w && spy >= 0 && spy < img_h {
                            blend_premul_pixel(
                                &mut self.buffer,
                                spx as u32,
                                spy as u32,
                                [0, 0, 0, 255],
                                cov * shadow_strength,
                            );
                        }

                        if px < 0 || px >= img_w || py < 0 || py >= img_h {
                            continue;
                        }

                        let lit = if progress <= 0.0 {
                            0.0
                        } else if progress >= 1.0 {
                            1.0
                        } else {
                            ((wipe_x - px as f32) / feather_px + 0.5).clamp(0.0, 1.0)
                        };

                        // Luminous accent glint right at the sweeping frontier
                        let frontier = if is_sweeping {
                            (1.0 - (lit - 0.5).abs() * 2.0).max(0.0) * 0.45
                        } else {
                            0.0
                        };

                        let r = unsung_rgb[0] * (1.0 - lit)
                            + (sung_rgb[0] * (1.0 - frontier) + accent_rgb[0] * frontier) * lit;
                        let g = unsung_rgb[1] * (1.0 - lit)
                            + (sung_rgb[1] * (1.0 - frontier) + accent_rgb[1] * frontier) * lit;
                        let b = unsung_rgb[2] * (1.0 - lit)
                            + (sung_rgb[2] * (1.0 - frontier) + accent_rgb[2] * frontier) * lit;
                        let alpha = unsung_alpha + (1.0 - unsung_alpha) * lit;

                        let rgba = [
                            (r.clamp(0.0, 1.0) * 255.0) as u8,
                            (g.clamp(0.0, 1.0) * 255.0) as u8,
                            (b.clamp(0.0, 1.0) * 255.0) as u8,
                            255,
                        ];
                        blend_premul_pixel(
                            &mut self.buffer,
                            px as u32,
                            py as u32,
                            rgba,
                            cov * alpha,
                        );
                    }
                }
                char_x += metrics.advance_width;
            }
            pen_x = char_x;
        }
    }

    /// Word-aware wrapping for timed lyric lines (preserves exact per-word start/end timestamps).
    fn wrap_lyric_spans(
        &mut self,
        line: &LyricLine,
        size: f32,
        bold: bool,
        max_w: f32,
        max_rows: usize,
    ) -> Vec<Vec<RenderSpan>> {
        let raw_words: Vec<LyricWord> = if !line.words.is_empty() {
            line.words.clone()
        } else {
            vec![LyricWord {
                start_sec: line.start_sec,
                end_sec: line.end_sec,
                text: line.text.clone(),
            }]
        };
        let has_timing = line.has_word_timings();

        // Further break any very long single span (e.g. plain line or CJK phrase) into wrappable pieces
        let mut atomic_spans: Vec<RenderSpan> = Vec::new();
        for w in raw_words {
            let w_px = self.measure_text(&w.text, size, bold);
            if w_px <= max_w || w.text.chars().count() <= 1 {
                atomic_spans.push(RenderSpan {
                    text: w.text,
                    start_sec: w.start_sec,
                    end_sec: w.end_sec,
                    width: w_px,
                    has_timing,
                });
            } else {
                // Split into word/CJK pieces interpolating timing proportionally
                let pieces = split_wrappable_pieces(&w.text);
                let total_chars = w.text.chars().count().max(1) as f32;
                let mut acc_chars = 0.0f32;
                let dur = (w.end_sec - w.start_sec).max(0.05);
                for piece in pieces {
                    let pc = piece.chars().count().max(1) as f32;
                    let s0 = w.start_sec + dur * (acc_chars / total_chars);
                    acc_chars += pc;
                    let s1 = w.start_sec + dur * (acc_chars / total_chars);
                    let pw = self.measure_text(&piece, size, bold);
                    atomic_spans.push(RenderSpan {
                        text: piece,
                        start_sec: s0,
                        end_sec: s1,
                        width: pw,
                        has_timing,
                    });
                }
            }
        }

        let mut rows: Vec<Vec<RenderSpan>> = Vec::new();
        let mut cur_row: Vec<RenderSpan> = Vec::new();
        let mut cur_w = 0.0f32;

        for span in atomic_spans {
            if !cur_row.is_empty() && cur_w + span.width > max_w {
                rows.push(std::mem::take(&mut cur_row));
                if rows.len() >= max_rows {
                    return rows;
                }
                // Trim leading space at start of wrapped visual line
                let trimmed = span.text.trim_start().to_string();
                let tw = self.measure_text(&trimmed, size, bold);
                cur_w = tw;
                if !trimmed.is_empty() {
                    cur_row.push(RenderSpan {
                        text: trimmed,
                        width: tw,
                        ..span
                    });
                }
            } else {
                cur_w += span.width;
                cur_row.push(span);
            }
        }
        if !cur_row.is_empty() && rows.len() < max_rows {
            rows.push(cur_row);
        }
        rows
    }

    /// Word-aware wrapping for plain text (translations, neighbor lines).
    fn wrap_plain_text(
        &mut self,
        text: &str,
        size: f32,
        bold: bool,
        max_w: f32,
        max_rows: usize,
    ) -> Vec<String> {
        let pieces = split_wrappable_pieces(text);
        let mut rows: Vec<String> = Vec::new();
        let mut cur = String::new();
        let mut cur_w = 0.0f32;

        for piece in pieces {
            let pw = self.measure_text(&piece, size, bold);
            if !cur.is_empty() && cur_w + pw > max_w {
                rows.push(cur.trim_end().to_string());
                if rows.len() >= max_rows {
                    // Add subtle ellipsis if truncated beyond max_rows
                    if let Some(last) = rows.last_mut() {
                        if !last.ends_with('…') {
                            last.push('…');
                        }
                    }
                    return rows;
                }
                let trimmed = piece.trim_start();
                cur = trimmed.to_string();
                cur_w = self.measure_text(&cur, size, bold);
            } else {
                cur.push_str(&piece);
                cur_w += pw;
            }
        }
        if !cur.trim().is_empty() && rows.len() < max_rows {
            rows.push(cur.trim_end().to_string());
        }
        rows
    }

    fn ensure_glyph_cached(&mut self, ch: char, size: f32, size_key: u16, style: u8) {
        if self.glyph_cache.contains_key(&(ch, size_key, style)) {
            return;
        }
        // Prevent unbounded memory growth if user sweeps font sizes continuously
        if self.glyph_cache.len() > 8192 {
            self.glyph_cache.clear();
        }
        let font = match style {
            FONT_BOLD => self.font_bold.as_ref().or(self.font.as_ref()),
            FONT_SERIF => self.font_serif.as_ref().or(self.font.as_ref()),
            _ => self.font.as_ref(),
        };
        if let Some(f) = font {
            let (metrics, bitmap) = f.rasterize(ch, size);
            self.glyph_cache
                .insert((ch, size_key, style), CachedGlyph { metrics, bitmap });
        }
    }

    fn measure_text(&mut self, text: &str, size: f32, bold: bool) -> f32 {
        self.measure_text_styled(text, size, if bold { FONT_BOLD } else { FONT_REGULAR })
    }

    fn measure_text_styled(&mut self, text: &str, size: f32, style: u8) -> f32 {
        let size_key = (size * 2.0).round() as u16;
        let mut w = 0.0f32;
        for ch in text.chars() {
            self.ensure_glyph_cached(ch, size, size_key, style);
            if let Some(g) = self.glyph_cache.get(&(ch, size_key, style)) {
                w += g.metrics.advance_width;
            } else {
                w += size * 0.6;
            }
        }
        w
    }

    fn draw_text_shadow(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        color: [u8; 4],
        bold: bool,
        max_w: f32,
    ) {
        self.draw_text_shadow_styled(text, x, y, size, color, if bold { FONT_BOLD } else { FONT_REGULAR }, max_w);
    }

    fn draw_text_shadow_styled(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        color: [u8; 4],
        style: u8,
        max_w: f32,
    ) {
        let off = (size * 0.055).max(1.5);
        self.draw_text_styled(text, x + off, y + off, size, [0, 0, 0, 150], style, max_w);
        self.draw_text_styled(text, x, y, size, color, style, max_w);
    }

    fn draw_text(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        color: [u8; 4],
        bold: bool,
        max_w: f32,
    ) {
        self.draw_text_styled(text, x, y, size, color, if bold { FONT_BOLD } else { FONT_REGULAR }, max_w);
    }

    fn draw_text_styled(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        color: [u8; 4],
        style: u8,
        max_w: f32,
    ) {
        let size_key = (size * 2.0).round() as u16;
        let baseline = y + size * 0.85;
        let mut pen_x = x;
        let img_w = self.buffer.width() as i32;
        let img_h = self.buffer.height() as i32;

        for ch in text.chars() {
            self.ensure_glyph_cached(ch, size, size_key, style);
            let Some(cached) = self.glyph_cache.get(&(ch, size_key, style)) else {
                continue;
            };
            let metrics = cached.metrics;
            if pen_x - x + metrics.advance_width > max_w {
                break;
            }
            let gx0 = (pen_x + metrics.xmin as f32).round() as i32;
            let gy0 = (baseline - metrics.height as f32 - metrics.ymin as f32).round() as i32;

            for row in 0..metrics.height {
                let py = gy0 + row as i32;
                if py < 0 || py >= img_h {
                    continue;
                }
                for col_i in 0..metrics.width {
                    let px = gx0 + col_i as i32;
                    if px < 0 || px >= img_w {
                        continue;
                    }
                    let cov = cached.bitmap[row * metrics.width + col_i] as f32 / 255.0;
                    if cov < 0.005 {
                        continue;
                    }
                    let src_a = cov * (color[3] as f32 / 255.0);
                    blend_premul_pixel(&mut self.buffer, px as u32, py as u32, color, src_a);
                }
            }
            pen_x += metrics.advance_width;
        }
    }
}

/// Split text into wrappable units: Latin words keep trailing spaces intact, CJK characters break individually.
fn split_wrappable_pieces(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut buf = String::new();

    for ch in text.chars() {
        if is_cjk_char(ch) {
            if !buf.is_empty() {
                out.push(std::mem::take(&mut buf));
            }
            out.push(ch.to_string());
        } else if ch.is_whitespace() {
            buf.push(ch);
            out.push(std::mem::take(&mut buf));
        } else {
            buf.push(ch);
        }
    }
    if !buf.is_empty() {
        out.push(buf);
    }
    out
}

fn is_cjk_char(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3000..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xAC00..=0xD7AF | 0xFF00..=0xFFEF
    )
}

fn load_system_cjk_font(paths: &[&str]) -> Option<Font> {
    for p in paths {
        if Path::new(p).exists() {
            if let Ok(bytes) = std::fs::read(p) {
                if let Ok(font) = Font::from_bytes(bytes, FontSettings::default()) {
                    return Some(font);
                }
            }
        }
    }
    None
}

fn format_mmss(sec: f32) -> String {
    let s = sec.max(0.0) as u32;
    format!("{:02}:{:02}", s / 60, s % 60)
}

fn to_rgba(rgb: [f32; 3], a: f32) -> [u8; 4] {
    [
        (rgb[0].clamp(0.0, 1.0) * 255.0) as u8,
        (rgb[1].clamp(0.0, 1.0) * 255.0) as u8,
        (rgb[2].clamp(0.0, 1.0) * 255.0) as u8,
        (a.clamp(0.0, 1.0) * 255.0) as u8,
    ]
}

#[inline]
fn blend_premul_pixel(img: &mut RgbaImage, x: u32, y: u32, color: [u8; 4], src_a: f32) {
    let dst = img.get_pixel_mut(x, y);
    let sr = (color[0] as f32 / 255.0) * src_a;
    let sg = (color[1] as f32 / 255.0) * src_a;
    let sb = (color[2] as f32 / 255.0) * src_a;

    let inv = 1.0 - src_a;
    let dr = dst[0] as f32 / 255.0;
    let dg = dst[1] as f32 / 255.0;
    let db = dst[2] as f32 / 255.0;
    let da = dst[3] as f32 / 255.0;

    dst[0] = ((sr + dr * inv).clamp(0.0, 1.0) * 255.0) as u8;
    dst[1] = ((sg + dg * inv).clamp(0.0, 1.0) * 255.0) as u8;
    dst[2] = ((sb + db * inv).clamp(0.0, 1.0) * 255.0) as u8;
    dst[3] = ((src_a + da * inv).clamp(0.0, 1.0) * 255.0) as u8;
}

fn draw_glass_card(
    img: &mut RgbaImage,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    radius: i32,
    opacity: f32,
    accent: [f32; 3],
) {
    let fill = [
        (14.0 + accent[0] * 24.0) as u8,
        (18.0 + accent[1] * 24.0) as u8,
        (28.0 + accent[2] * 30.0) as u8,
        (opacity.clamp(0.04, 0.72) * 255.0) as u8,
    ];
    let border = [255, 255, 255, ((0.22 + opacity * 0.45).min(0.65) * 255.0) as u8];
    draw_rounded_rect(img, x, y, w, h, radius, fill, Some(border));
}

fn draw_rounded_rect(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
    radius: i32,
    fill: [u8; 4],
    border: Option<[u8; 4]>,
) {
    if w <= 0 || h <= 0 {
        return;
    }
    let img_w = img.width() as i32;
    let img_h = img.height() as i32;
    let r = (radius as f32).min(w as f32 * 0.5).min(h as f32 * 0.5);
    let cx = x0 as f32 + w as f32 * 0.5;
    let cy = y0 as f32 + h as f32 * 0.5;
    let hx = w as f32 * 0.5 - r;
    let hy = h as f32 * 0.5 - r;

    let min_x = (x0 - 2).max(0);
    let max_x = (x0 + w + 2).min(img_w - 1);
    let min_y = (y0 - 2).max(0);
    let max_y = (y0 + h + 2).min(img_h - 1);

    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let qx = (px as f32 - cx).abs() - hx;
            let qy = (py as f32 - cy).abs() - hy;
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
            if d > 1.2 {
                continue;
            }
            let cov = (0.5 - d).clamp(0.0, 1.0);
            if cov > 0.005 {
                let a = cov * (fill[3] as f32 / 255.0);
                blend_premul_pixel(img, px as u32, py as u32, fill, a);
            }
            if let Some(bcol) = border {
                let edge_d = (d + 0.8).abs();
                if edge_d < 1.3 {
                    let bcov = (1.0 - edge_d / 1.3).clamp(0.0, 1.0);
                    let top_boost = 1.0 - ((py - y0) as f32 / h.max(1) as f32).clamp(0.0, 1.0);
                    let ba = bcov * (bcol[3] as f32 / 255.0) * (0.45 + 0.55 * top_boost);
                    blend_premul_pixel(img, px as u32, py as u32, bcol, ba);
                }
            }
        }
    }
}

fn draw_filled_circle(img: &mut RgbaImage, cx: i32, cy: i32, r: i32, color: [u8; 4]) {
    let img_w = img.width() as i32;
    let img_h = img.height() as i32;
    let rf = r as f32;
    for py in (cy - r - 1).max(0)..=(cy + r + 1).min(img_h - 1) {
        for px in (cx - r - 1).max(0)..=(cx + r + 1).min(img_w - 1) {
            let d = ((px - cx) as f32).hypot((py - cy) as f32) - rf;
            if d < 1.0 {
                let cov = (0.5 - d).clamp(0.0, 1.0);
                blend_premul_pixel(
                    img,
                    px as u32,
                    py as u32,
                    color,
                    cov * (color[3] as f32 / 255.0),
                );
            }
        }
    }
}

/// Draw a glossy circular album-cover orb with glowing rim (used by 8D Sky Halo progress slider).
fn draw_circular_cover_orb(
    dst: &mut RgbaImage,
    cover: &RgbaImage,
    cx: i32,
    cy: i32,
    r: i32,
    rim_col: [u8; 4],
) {
    let img_w = dst.width() as i32;
    let img_h = dst.height() as i32;
    let cw = cover.width().max(1) as f32;
    let ch = cover.height().max(1) as f32;
    let rf = r.max(2) as f32;
    let glow_pad = (rf * 0.45).ceil() as i32;

    for py in (cy - r - glow_pad).max(0)..=(cy + r + glow_pad).min(img_h - 1) {
        for px in (cx - r - glow_pad).max(0)..=(cx + r + glow_pad).min(img_w - 1) {
            let dx = (px - cx) as f32;
            let dy = (py - cy) as f32;
            let dist = dx.hypot(dy);
            let sd = dist - rf;

            // Soft cyan/white outer glow halo around the circular disc orb
            if sd >= 0.0 {
                let halo = (-sd / (rf * 0.28)).exp() * 0.48;
                if halo > 0.01 {
                    blend_premul_pixel(dst, px as u32, py as u32, rim_col, halo);
                }
                continue;
            }

            // Sample album art clipped cleanly inside circle
            let u = (dx / (rf * 2.0) + 0.5).clamp(0.0, 0.999);
            let v = (dy / (rf * 2.0) + 0.5).clamp(0.0, 0.999);
            let sx = (u * (cw - 1.0)) as u32;
            let sy = (v * (ch - 1.0)) as u32;
            let cp = cover.get_pixel(sx, sy);

            // Subtle glossy top-left sheen + crisp center spindle dot (CD/Vinyl orb feel!)
            let sheen = (1.0 - ((dx + rf * 0.35).hypot(dy + rf * 0.35) / (rf * 1.4))).clamp(0.0, 1.0) * 0.28;
            let center_ring = ((dist - rf * 0.20).abs() < rf * 0.08) as u8 as f32 * 0.55;
            let cr = ((cp[0] as f32 / 255.0 + sheen + center_ring).clamp(0.0, 1.0) * 255.0) as u8;
            let cg = ((cp[1] as f32 / 255.0 + sheen + center_ring).clamp(0.0, 1.0) * 255.0) as u8;
            let cb = ((cp[2] as f32 / 255.0 + sheen + center_ring).clamp(0.0, 1.0) * 255.0) as u8;

            let cov = (-sd).clamp(0.0, 1.0);
            blend_premul_pixel(dst, px as u32, py as u32, [cr, cg, cb, 255], cov);

            // Crisp glowing rim stroke
            let rim_d = (dist - (rf - 1.2)).abs();
            if rim_d < 1.8 {
                let ra = (1.0 - rim_d / 1.8) * 0.92;
                blend_premul_pixel(dst, px as u32, py as u32, [255, 255, 255, 255], ra);
            }
        }
    }
}
