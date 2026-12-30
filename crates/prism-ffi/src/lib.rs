use image::RgbaImage;
use prism_audio::{
    AudioAnalyzer, AudioPlayer, AudioTrack, extract_palette, generate_demo_track, load_audio_file,
    load_lyrics_file,
};
use prism_export::{
    ExportOutcome, ExportSettings, dsp_config_from_scene, export_video_cancellable,
    render_snapshot_png,
};
use prism_render::PrismRenderer;
use prism_scene::{BackgroundMode, PresetId, SceneConfig, preset_scene};
use serde::Serialize;
use std::ffi::{CStr, CString, c_char};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, Once};

static INIT_TRACING: Once = Once::new();

fn init_tracing_once() {
    INIT_TRACING.call_once(|| {
        let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,wgpu=warn,naga=warn"));
        let _ = tracing_subscriber::fmt()
            .with_env_filter(env_filter)
            .with_target(false)
            .try_init();
    });
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct PrismTelemetry {
    pub time_sec: f32,
    pub duration_sec: f32,
    pub beat: f32,
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub agc_gain: f32,
    pub vu_left: f32,
    pub vu_right: f32,
    pub active_lyric_idx: i32,
    pub playing: bool,
    pub preview_width: u32,
    pub preview_height: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct PrismExportProgress {
    pub running: bool,
    pub current_frame: u32,
    pub total_frames: u32,
    pub last_ok: bool,
    pub last_cancelled: bool,
}

#[derive(Serialize)]
struct LyricLineDto<'a> {
    start_sec: f32,
    end_sec: f32,
    text: &'a str,
    translation: String,
    has_words: bool,
}

#[derive(Serialize)]
struct TrackInfoDto<'a> {
    title: &'a str,
    artist: &'a str,
    album: &'a str,
    format_badge: &'a str,
    duration_sec: f32,
    reference_rms: f32,
    source_path: Option<String>,
    lyrics: Vec<LyricLineDto<'a>>,
}

struct ExportJobState {
    running: Arc<AtomicBool>,
    cancel_flag: Arc<AtomicBool>,
    current: Arc<AtomicU32>,
    total: Arc<AtomicU32>,
    last_ok: Arc<AtomicBool>,
    last_cancelled: Arc<AtomicBool>,
    output_ext: Arc<Mutex<String>>,
    status_msg: Arc<Mutex<String>>,
}

impl ExportJobState {
    fn new() -> Self {
        Self {
            running: Arc::new(AtomicBool::new(false)),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            current: Arc::new(AtomicU32::new(0)),
            total: Arc::new(AtomicU32::new(1)),
            last_ok: Arc::new(AtomicBool::new(false)),
            last_cancelled: Arc::new(AtomicBool::new(false)),
            output_ext: Arc::new(Mutex::new(String::new())),
            status_msg: Arc::new(Mutex::new(String::new())),
        }
    }
}

pub struct PrismContext {
    scene: SceneConfig,
    track: Arc<AudioTrack>,
    custom_bg: Option<RgbaImage>,
    player: AudioPlayer,
    analyzer: AudioAnalyzer,
    renderer: PrismRenderer,
    thumb_renderer: Option<PrismRenderer>,
    manual_time: f32,
    volume: f32,
    last_error: Option<String>,
    export_job: ExportJobState,
}

impl PrismContext {
    fn set_error(&mut self, msg: impl Into<String>) {
        let m = msg.into();
        tracing::warn!("prism-ffi error: {m}");
        self.last_error = Some(m);
    }

    fn clear_error(&mut self) {
        self.last_error = None;
    }

    fn sync_palette_from_cover(&mut self) {
        let p = self.track.palette;
        self.scene
            .apply_palette([p.primary, p.secondary, p.accent, p.deep]);
    }

    fn scene_json_ptr(&mut self) -> *mut c_char {
        match serde_json::to_string(&self.scene) {
            Ok(json) => {
                self.clear_error();
                string_to_c(json)
            }
            Err(e) => {
                self.set_error(format!("Failed to serialize scene JSON: {e}"));
                std::ptr::null_mut()
            }
        }
    }

    fn track_info_json_ptr(&mut self) -> *mut c_char {
        let dto = TrackInfoDto {
            title: &self.track.metadata.title,
            artist: &self.track.metadata.artist,
            album: &self.track.metadata.album,
            format_badge: &self.track.metadata.format_badge,
            duration_sec: self.track.duration_sec,
            reference_rms: self.track.reference_rms,
            source_path: self
                .track
                .source_path
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned()),
            lyrics: self
                .track
                .lyrics
                .lines
                .iter()
                .map(|line| LyricLineDto {
                    start_sec: line.start_sec,
                    end_sec: line.end_sec,
                    text: &line.text,
                    translation: line.translations.join(" / "),
                    has_words: line.has_word_timings(),
                })
                .collect(),
        };
        match serde_json::to_string(&dto) {
            Ok(json) => {
                self.clear_error();
                string_to_c(json)
            }
            Err(e) => {
                self.set_error(format!("Failed to serialize track info JSON: {e}"));
                std::ptr::null_mut()
            }
        }
    }

    fn apply_new_track(&mut self, track: AudioTrack, start_playing: bool, start_time: f32) {
        self.track = Arc::new(track);
        self.renderer.set_cover_image(&self.track.cover_art);
        self.player = AudioPlayer::new(Arc::clone(&self.track));
        self.player.set_volume(self.volume);
        let clamped_t = start_time.clamp(0.0, self.track.duration_sec.max(0.0));
        self.manual_time = clamped_t;
        self.player.seek_sec(clamped_t);
        self.player.set_playing(start_playing);
        self.analyzer.reset();
        self.sync_palette_from_cover();
    }
}

fn string_to_c(s: String) -> *mut c_char {
    match CString::new(s) {
        Ok(cs) => cs.into_raw(),
        Err(_) => {
            // Strip interior NUL bytes so FFI never panics.
            let fallback = CString::new("").unwrap_or_default();
            fallback.into_raw()
        }
    }
}

unsafe fn c_str_to_string(ptr: *const c_char, label: &str) -> Result<String, String> {
    if ptr.is_null() {
        return Err(format!("{label} pointer is null"));
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_str()
        .map(|s| s.to_owned())
        .map_err(|e| format!("{label} is not valid UTF-8: {e}"))
}

// --- Lifecycle ---

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_create(
    preview_width: u32,
    preview_height: u32,
) -> *mut PrismContext {
    init_tracing_once();

    let w = preview_width.max(64);
    let h = preview_height.max(64);

    let mut renderer = match PrismRenderer::new_headless(w, h) {
        Ok(r) => r,
        Err(e) => {
            tracing::error!("prism_create failed to initialize PrismRenderer: {e:#}");
            return std::ptr::null_mut();
        }
    };

    let track = Arc::new(generate_demo_track(30.0));
    renderer.set_cover_image(&track.cover_art);

    let mut scene = preset_scene(PresetId::GlassShowcase);
    let p = track.palette;
    scene.apply_palette([p.primary, p.secondary, p.accent, p.deep]);

    let initial_time = 4.6_f32.min(track.duration_sec.max(0.0));
    let volume = 0.85_f32;
    let player = AudioPlayer::new(Arc::clone(&track));
    player.set_volume(volume);
    player.seek_sec(initial_time);
    player.set_playing(false);

    let ctx = Box::new(PrismContext {
        scene,
        track,
        custom_bg: None,
        player,
        analyzer: AudioAnalyzer::new(2048),
        renderer,
        thumb_renderer: None,
        manual_time: initial_time,
        volume,
        last_error: None,
        export_job: ExportJobState::new(),
    });
    Box::into_raw(ctx)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_destroy(ctx: *mut PrismContext) {
    if !ctx.is_null() {
        unsafe {
            drop(Box::from_raw(ctx));
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_free_string(s: *mut c_char) {
    if !s.is_null() {
        unsafe {
            drop(CString::from_raw(s));
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_take_last_error(ctx: *mut PrismContext) -> *mut c_char {
    if ctx.is_null() {
        return std::ptr::null_mut();
    }
    let ctx = unsafe { &mut *ctx };
    match ctx.last_error.take() {
        Some(err) => string_to_c(err.replace('\0', " ")),
        None => std::ptr::null_mut(),
    }
}

// --- Preview resize ---

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_resize_preview(ctx: *mut PrismContext, width: u32, height: u32) {
    if ctx.is_null() {
        return;
    }
    let ctx = unsafe { &mut *ctx };
    ctx.renderer.resize(width, height);
}

// --- Scene JSON get/set ---

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_get_scene_json(ctx: *mut PrismContext) -> *mut c_char {
    if ctx.is_null() {
        return std::ptr::null_mut();
    }
    let ctx = unsafe { &mut *ctx };
    ctx.scene_json_ptr()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_set_scene_json(
    ctx: *mut PrismContext,
    scene_json: *const c_char,
) -> bool {
    if ctx.is_null() {
        return false;
    }
    let ctx = unsafe { &mut *ctx };
    let json = match unsafe { c_str_to_string(scene_json, "scene_json") } {
        Ok(s) => s,
        Err(e) => {
            ctx.set_error(e);
            return false;
        }
    };
    match serde_json::from_str::<SceneConfig>(&json) {
        Ok(scene) => {
            ctx.scene = scene;
            ctx.clear_error();
            true
        }
        Err(e) => {
            ctx.set_error(format!("Invalid scene JSON: {e}"));
            false
        }
    }
}

// --- Presets & Palette ---

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_apply_preset(
    ctx: *mut PrismContext,
    slug: *const c_char,
) -> *mut c_char {
    if ctx.is_null() {
        return std::ptr::null_mut();
    }
    let ctx = unsafe { &mut *ctx };
    let slug_str = match unsafe { c_str_to_string(slug, "slug") } {
        Ok(s) => s,
        Err(e) => {
            ctx.set_error(e);
            return std::ptr::null_mut();
        }
    };
    let Some(pid) = PresetId::from_slug(&slug_str) else {
        ctx.set_error(format!("Unknown preset slug: {slug_str}"));
        return std::ptr::null_mut();
    };
    ctx.scene = preset_scene(pid);
    if ctx.custom_bg.is_some() && pid != PresetId::FluidGlassLyrics {
        ctx.scene.background.mode = BackgroundMode::CustomImage;
    }
    ctx.sync_palette_from_cover();
    ctx.scene_json_ptr()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_sync_palette(ctx: *mut PrismContext) -> *mut c_char {
    if ctx.is_null() {
        return std::ptr::null_mut();
    }
    let ctx = unsafe { &mut *ctx };
    ctx.sync_palette_from_cover();
    ctx.scene_json_ptr()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_render_preset_thumb(
    ctx: *mut PrismContext,
    slug: *const c_char,
    width: u32,
    height: u32,
    out_rgba: *mut u8,
    buf_bytes: u32,
) -> bool {
    if ctx.is_null() || out_rgba.is_null() || width == 0 || height == 0 {
        return false;
    }
    let ctx = unsafe { &mut *ctx };
    let Some(needed) = width.checked_mul(height).and_then(|px| px.checked_mul(4)) else {
        ctx.set_error("Thumbnail dimensions overflow buffer size");
        return false;
    };
    if buf_bytes < needed {
        ctx.set_error(format!(
            "Thumbnail buffer too small: got {buf_bytes} bytes, need {needed}"
        ));
        return false;
    }

    let slug_str = match unsafe { c_str_to_string(slug, "slug") } {
        Ok(s) => s,
        Err(e) => {
            ctx.set_error(e);
            return false;
        }
    };
    let Some(pid) = PresetId::from_slug(&slug_str) else {
        ctx.set_error(format!("Unknown preset slug: {slug_str}"));
        return false;
    };

    let rw = width.max(64);
    let rh = height.max(64);
    if let Some(ref mut r) = ctx.thumb_renderer {
        r.resize(rw, rh);
    } else {
        match PrismRenderer::new_headless(rw, rh) {
            Ok(r) => ctx.thumb_renderer = Some(r),
            Err(e) => {
                ctx.set_error(format!("Failed to initialize thumbnail renderer: {e:#}"));
                return false;
            }
        }
    }

    let Some(ref mut r) = ctx.thumb_renderer else {
        return false;
    };
    r.reset_simulation();
    r.set_cover_image(&ctx.track.cover_art);
    if let Some(ref bg) = ctx.custom_bg {
        r.set_background_image(bg);
    } else {
        r.clear_background_image();
    }

    let mut thumb_scene = preset_scene(pid);
    if ctx.custom_bg.is_some() && pid != PresetId::FluidGlassLyrics {
        thumb_scene.background.mode = BackgroundMode::CustomImage;
    }
    let p = ctx.track.palette;
    thumb_scene.apply_palette([p.primary, p.secondary, p.accent, p.deep]);

    let dsp_cfg = dsp_config_from_scene(&thumb_scene);
    let mut analyzer = AudioAnalyzer::new(dsp_cfg.fft_size);
    let target_t = 4.6_f32.min(ctx.track.duration_sec * 0.25);
    let dt = 1.0_f32 / 60.0;

    for step in (0..8).rev() {
        let t = (target_t - step as f32 * dt).max(0.0);
        let frame = analyzer.analyze(&ctx.track, t, dt, &dsp_cfg);
        r.render_frame(&thumb_scene, &ctx.track, &frame, dt);
    }

    let rgba = match r.readback_rgba() {
        Ok(px) => px,
        Err(e) => {
            ctx.set_error(format!("Thumbnail GPU readback failed: {e:#}"));
            return false;
        }
    };

    let final_bytes = if rw == width && rh == height {
        rgba
    } else {
        let Some(img) = RgbaImage::from_raw(rw, rh, rgba) else {
            ctx.set_error("Failed to build thumbnail image buffer");
            return false;
        };
        image::imageops::resize(&img, width, height, image::imageops::FilterType::Triangle)
            .into_raw()
    };

    if final_bytes.len() < needed as usize {
        ctx.set_error("Thumbnail readback returned fewer bytes than expected");
        return false;
    }

    unsafe {
        std::ptr::copy_nonoverlapping(final_bytes.as_ptr(), out_rgba, needed as usize);
    }
    ctx.clear_error();
    true
}

// --- Media loading ---

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_load_audio(
    ctx: *mut PrismContext,
    path_utf8: *const c_char,
) -> *mut c_char {
    if ctx.is_null() {
        return std::ptr::null_mut();
    }
    let ctx = unsafe { &mut *ctx };
    let path = match unsafe { c_str_to_string(path_utf8, "path_utf8") } {
        Ok(s) => s,
        Err(e) => {
            ctx.set_error(e);
            return std::ptr::null_mut();
        }
    };
    match load_audio_file(Path::new(&path)) {
        Ok(track) => {
            ctx.apply_new_track(track, true, 0.0);
            ctx.track_info_json_ptr()
        }
        Err(e) => {
            ctx.set_error(format!("Failed to load audio '{path}': {e:#}"));
            std::ptr::null_mut()
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_load_demo(ctx: *mut PrismContext) -> *mut c_char {
    if ctx.is_null() {
        return std::ptr::null_mut();
    }
    let ctx = unsafe { &mut *ctx };
    let track = generate_demo_track(30.0);
    let initial_t = 4.6_f32.min(track.duration_sec.max(0.0));
    ctx.apply_new_track(track, false, initial_t);
    ctx.track_info_json_ptr()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_get_track_info_json(ctx: *mut PrismContext) -> *mut c_char {
    if ctx.is_null() {
        return std::ptr::null_mut();
    }
    let ctx = unsafe { &mut *ctx };
    ctx.track_info_json_ptr()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_load_background(
    ctx: *mut PrismContext,
    path_utf8: *const c_char,
) -> bool {
    if ctx.is_null() {
        return false;
    }
    let ctx = unsafe { &mut *ctx };
    let path = match unsafe { c_str_to_string(path_utf8, "path_utf8") } {
        Ok(s) => s,
        Err(e) => {
            ctx.set_error(e);
            return false;
        }
    };
    match image::open(&path) {
        Ok(dyn_img) => {
            let rgba = dyn_img.to_rgba8();
            ctx.renderer.set_background_image(&rgba);
            ctx.custom_bg = Some(rgba);
            ctx.scene.background.mode = BackgroundMode::CustomImage;
            ctx.clear_error();
            true
        }
        Err(e) => {
            ctx.set_error(format!("Failed to load background image '{path}': {e}"));
            false
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_clear_background(ctx: *mut PrismContext) {
    if ctx.is_null() {
        return;
    }
    let ctx = unsafe { &mut *ctx };
    ctx.custom_bg = None;
    ctx.renderer.clear_background_image();
    if ctx.scene.background.mode == BackgroundMode::CustomImage {
        ctx.scene.background.mode = BackgroundMode::CoverBlur;
    }
    ctx.clear_error();
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_load_cover(
    ctx: *mut PrismContext,
    path_utf8: *const c_char,
) -> *mut c_char {
    if ctx.is_null() {
        return std::ptr::null_mut();
    }
    let ctx = unsafe { &mut *ctx };
    let path = match unsafe { c_str_to_string(path_utf8, "path_utf8") } {
        Ok(s) => s,
        Err(e) => {
            ctx.set_error(e);
            return std::ptr::null_mut();
        }
    };
    match image::open(&path) {
        Ok(dyn_img) => {
            let rgba = dyn_img.to_rgba8();
            let palette = extract_palette(&rgba);
            ctx.renderer.set_cover_image(&rgba);
            let track = Arc::make_mut(&mut ctx.track);
            track.cover_art = rgba;
            track.palette = palette;
            ctx.sync_palette_from_cover();
            ctx.scene_json_ptr()
        }
        Err(e) => {
            ctx.set_error(format!("Failed to load cover image '{path}': {e}"));
            std::ptr::null_mut()
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_load_lyrics(
    ctx: *mut PrismContext,
    path_utf8: *const c_char,
) -> *mut c_char {
    if ctx.is_null() {
        return std::ptr::null_mut();
    }
    let ctx = unsafe { &mut *ctx };
    let path = match unsafe { c_str_to_string(path_utf8, "path_utf8") } {
        Ok(s) => s,
        Err(e) => {
            ctx.set_error(e);
            return std::ptr::null_mut();
        }
    };
    match load_lyrics_file(Path::new(&path)) {
        Ok(lyrics) => {
            let track = Arc::make_mut(&mut ctx.track);
            track.lyrics = lyrics;
            ctx.track_info_json_ptr()
        }
        Err(e) => {
            ctx.set_error(format!("Failed to load lyrics '{path}': {e:#}"));
            std::ptr::null_mut()
        }
    }
}

// --- Waveform envelope ---

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_get_waveform_peaks(
    ctx: *mut PrismContext,
    num_bins: u32,
    out_peaks: *mut f32,
) -> u32 {
    if ctx.is_null() || out_peaks.is_null() || num_bins == 0 {
        return 0;
    }
    let ctx = unsafe { &*ctx };
    let total_frames = ctx.track.frame_count();
    if total_frames == 0 {
        return 0;
    }

    let bins = num_bins as usize;
    let samples = &ctx.track.samples;
    let mut peaks = vec![0.0_f32; bins];
    let mut max_peak = 0.0_f32;

    for (b, slot) in peaks.iter_mut().enumerate() {
        let start = (b as u64 * total_frames as u64 / bins as u64) as usize;
        let end = (((b + 1) as u64 * total_frames as u64) / bins as u64)
            .max(start as u64 + 1)
            .min(total_frames as u64) as usize;
        let stride = ((end - start) / 256).max(1);
        let mut p = 0.0_f32;
        let mut i = start;
        while i < end {
            let base = i * 2;
            if base + 1 < samples.len() {
                let amp = samples[base].abs().max(samples[base + 1].abs());
                if amp > p {
                    p = amp;
                }
            }
            i += stride;
        }
        *slot = p;
        if p > max_peak {
            max_peak = p;
        }
    }

    let inv_max = if max_peak > 1e-6 {
        1.0 / max_peak
    } else {
        0.0
    };
    for (b, &p) in peaks.iter().enumerate() {
        let v = (p * inv_max).clamp(0.0, 1.0).sqrt();
        unsafe {
            out_peaks.add(b).write(v);
        }
    }
    num_bins
}

// --- Playback transport ---

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_set_playing(ctx: *mut PrismContext, playing: bool) {
    if ctx.is_null() {
        return;
    }
    let ctx = unsafe { &mut *ctx };
    if playing {
        ctx.player.seek_sec(ctx.manual_time);
    } else {
        ctx.manual_time = ctx.player.position_sec();
    }
    ctx.player.set_playing(playing);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_toggle_playing(ctx: *mut PrismContext) {
    if ctx.is_null() {
        return;
    }
    let ctx = unsafe { &mut *ctx };
    let next = !ctx.player.is_playing();
    if next {
        ctx.player.seek_sec(ctx.manual_time);
    } else {
        ctx.manual_time = ctx.player.position_sec();
    }
    ctx.player.set_playing(next);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_seek(ctx: *mut PrismContext, time_sec: f32) {
    if ctx.is_null() {
        return;
    }
    let ctx = unsafe { &mut *ctx };
    let clamped = time_sec.clamp(0.0, ctx.track.duration_sec.max(0.0));
    ctx.manual_time = clamped;
    ctx.player.seek_sec(clamped);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_set_volume(ctx: *mut PrismContext, volume: f32) {
    if ctx.is_null() {
        return;
    }
    let ctx = unsafe { &mut *ctx };
    let clamped = volume.clamp(0.0, 1.5);
    ctx.volume = clamped;
    ctx.player.set_volume(clamped);
}

// --- Frame rendering ---

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_render_frame(
    ctx: *mut PrismContext,
    dt_sec: f32,
    out_rgba: *mut u8,
    buf_bytes: u32,
    out_telemetry: *mut PrismTelemetry,
) -> bool {
    if ctx.is_null() || out_rgba.is_null() {
        return false;
    }
    let ctx = unsafe { &mut *ctx };
    let (w, h) = ctx.renderer.size();
    let Some(needed) = w.checked_mul(h).and_then(|px| px.checked_mul(4)) else {
        ctx.set_error("Preview dimensions overflow buffer size");
        return false;
    };
    if buf_bytes < needed {
        ctx.set_error(format!(
            "Preview buffer too small: got {buf_bytes} bytes, need {needed}"
        ));
        return false;
    }

    let playing = ctx.player.is_playing();
    let time_sec = if playing {
        let mut t = ctx.player.position_sec();
        if ctx.track.duration_sec > 0.0 && t >= ctx.track.duration_sec {
            ctx.player.seek_sec(0.0);
            t = 0.0;
        }
        ctx.manual_time = t;
        t
    } else {
        ctx.manual_time
    };

    let dt = if dt_sec.is_finite() {
        dt_sec.clamp(1.0 / 240.0, 0.1)
    } else {
        1.0 / 60.0
    };

    let dsp_cfg = dsp_config_from_scene(&ctx.scene);
    let audio = ctx.analyzer.analyze(&ctx.track, time_sec, dt, &dsp_cfg);
    ctx.renderer.render_frame(&ctx.scene, &ctx.track, &audio, dt);

    let rgba = match ctx.renderer.readback_rgba() {
        Ok(px) => px,
        Err(e) => {
            ctx.set_error(format!("Frame GPU readback failed: {e:#}"));
            return false;
        }
    };

    if rgba.len() < needed as usize {
        ctx.set_error("GPU readback returned fewer bytes than expected");
        return false;
    }

    unsafe {
        std::ptr::copy_nonoverlapping(rgba.as_ptr(), out_rgba, needed as usize);
    }

    if !out_telemetry.is_null() {
        let lyric_t = (time_sec + ctx.scene.info_panel.lyric_offset_sec).max(0.0);
        let active_lyric_idx = ctx
            .track
            .lyrics
            .active_index(lyric_t)
            .map(|i| i as i32)
            .unwrap_or(-1);
        let telemetry = PrismTelemetry {
            time_sec,
            duration_sec: ctx.track.duration_sec,
            beat: audio.beat,
            bass: audio.bass,
            mid: audio.mid,
            treble: audio.treble,
            agc_gain: audio.agc_gain,
            vu_left: audio.vu_left,
            vu_right: audio.vu_right,
            active_lyric_idx,
            playing,
            preview_width: w,
            preview_height: h,
        };
        unsafe {
            out_telemetry.write(telemetry);
        }
    }

    ctx.clear_error();
    true
}

// --- Snapshot export ---

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_save_snapshot(
    ctx: *mut PrismContext,
    output_path_utf8: *const c_char,
    width: u32,
    height: u32,
) -> bool {
    if ctx.is_null() {
        return false;
    }
    let ctx = unsafe { &mut *ctx };
    let path = match unsafe { c_str_to_string(output_path_utf8, "output_path_utf8") } {
        Ok(s) => s,
        Err(e) => {
            ctx.set_error(e);
            return false;
        }
    };
    let time_sec = if ctx.player.is_playing() {
        ctx.player.position_sec()
    } else {
        ctx.manual_time
    };
    match render_snapshot_png(
        &ctx.scene,
        &ctx.track,
        ctx.custom_bg.as_ref(),
        time_sec,
        width.max(64),
        height.max(64),
        Path::new(&path),
    ) {
        Ok(()) => {
            ctx.clear_error();
            true
        }
        Err(e) => {
            ctx.set_error(format!("Failed to save snapshot '{path}': {e:#}"));
            false
        }
    }
}

// --- Background offline video export ---

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_export_video_start(
    ctx: *mut PrismContext,
    settings_json: *const c_char,
) -> bool {
    if ctx.is_null() {
        return false;
    }
    let ctx = unsafe { &mut *ctx };
    if ctx.export_job.running.load(Ordering::Acquire) {
        ctx.set_error("A video export job is already running");
        return false;
    }

    let json = match unsafe { c_str_to_string(settings_json, "settings_json") } {
        Ok(s) => s,
        Err(e) => {
            ctx.set_error(e);
            return false;
        }
    };
    let settings: ExportSettings = match serde_json::from_str(&json) {
        Ok(s) => s,
        Err(e) => {
            ctx.set_error(format!("Invalid export settings JSON: {e}"));
            return false;
        }
    };

    let scene = ctx.scene.clone();
    let track = Arc::clone(&ctx.track);
    let custom_bg = ctx.custom_bg.clone();
    let output_display = settings.output_path.display().to_string();
    let out_ext = settings
        .output_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("mp4")
        .to_ascii_lowercase();

    let running = Arc::clone(&ctx.export_job.running);
    let cancel_flag = Arc::clone(&ctx.export_job.cancel_flag);
    let current = Arc::clone(&ctx.export_job.current);
    let total = Arc::clone(&ctx.export_job.total);
    let last_ok = Arc::clone(&ctx.export_job.last_ok);
    let last_cancelled = Arc::clone(&ctx.export_job.last_cancelled);
    let status_msg = Arc::clone(&ctx.export_job.status_msg);

    cancel_flag.store(false, Ordering::Release);
    current.store(0, Ordering::Relaxed);
    total.store(1, Ordering::Relaxed);
    last_ok.store(false, Ordering::Relaxed);
    last_cancelled.store(false, Ordering::Relaxed);
    if let Ok(mut ext_slot) = ctx.export_job.output_ext.lock() {
        *ext_slot = out_ext;
    }
    if let Ok(mut m) = status_msg.lock() {
        *m = format!("正在 GPU 渲染导出 -> {output_display}");
    }
    running.store(true, Ordering::Release);

    std::thread::spawn(move || {
        let res = export_video_cancellable(
            &scene,
            &track,
            custom_bg.as_ref(),
            &settings,
            &cancel_flag,
            |c, t| {
                current.store(c, Ordering::Relaxed);
                total.store(t, Ordering::Relaxed);
            },
        );
        let (ok, cancelled, message) = match res {
            Ok(ExportOutcome::Completed { .. }) => {
                (true, false, format!("视频导出完成：{output_display}"))
            }
            Ok(ExportOutcome::CancelledKept {
                frames,
                duration_sec,
            }) => (
                true,
                true,
                format!(
                    "已强制终止，已封装并保留 MKV 片段（{frames} 帧 / {duration_sec:.1}s）：{output_display}"
                ),
            ),
            Ok(ExportOutcome::CancelledDeleted { frames }) => (
                false,
                true,
                format!("已强制终止导出并删除未完成文件（中断于第 {frames} 帧）"),
            ),
            Err(e) => (false, false, format!("导出失败：{e:#}")),
        };
        if let Ok(mut m) = status_msg.lock() {
            *m = message;
        }
        last_ok.store(ok, Ordering::Relaxed);
        last_cancelled.store(cancelled, Ordering::Relaxed);
        running.store(false, Ordering::Release);
    });

    ctx.clear_error();
    true
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_export_video_cancel(ctx: *mut PrismContext) {
    if ctx.is_null() {
        return;
    }
    let ctx = unsafe { &*ctx };
    if !ctx.export_job.running.load(Ordering::Acquire) {
        return;
    }
    ctx.export_job.cancel_flag.store(true, Ordering::Release);
    let is_mkv = ctx
        .export_job
        .output_ext
        .lock()
        .map(|e| e.as_str() == "mkv")
        .unwrap_or(false);
    if let Ok(mut m) = ctx.export_job.status_msg.lock() {
        *m = if is_mkv {
            "正在终止导出并安全封装已导出的 MKV 片段…".to_string()
        } else {
            "正在强制终止导出并清理未完成文件…".to_string()
        };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_export_poll(ctx: *mut PrismContext) -> PrismExportProgress {
    if ctx.is_null() {
        return PrismExportProgress::default();
    }
    let ctx = unsafe { &*ctx };
    let running = ctx.export_job.running.load(Ordering::Acquire);
    let current_frame = ctx.export_job.current.load(Ordering::Relaxed);
    let total_frames = ctx.export_job.total.load(Ordering::Relaxed);
    let last_ok = ctx.export_job.last_ok.load(Ordering::Relaxed);
    let last_cancelled = ctx.export_job.last_cancelled.load(Ordering::Relaxed);
    PrismExportProgress {
        running,
        current_frame,
        total_frames,
        last_ok,
        last_cancelled,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_export_status_message(ctx: *mut PrismContext) -> *mut c_char {
    if ctx.is_null() {
        return std::ptr::null_mut();
    }
    let ctx = unsafe { &*ctx };
    let msg = ctx
        .export_job
        .status_msg
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();
    string_to_c(msg.replace('\0', " "))
}
