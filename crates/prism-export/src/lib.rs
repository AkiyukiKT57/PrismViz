use anyhow::{Context, Result, anyhow};
use image::{ImageBuffer, Rgba, RgbaImage};
use prism_audio::{AudioAnalyzer, AudioTrack, BeatMode, DspConfig};
use prism_render::PrismRenderer;
use prism_scene::{SceneBeatMode, SceneConfig};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Outcome of an offline video export job.
#[derive(Clone, Debug, PartialEq)]
pub enum ExportOutcome {
    /// Export finished all frames normally.
    Completed { frames: u32 },
    /// Export was force-stopped by user; Matroska (.mkv) output was finalized and preserved.
    CancelledKept { frames: u32, duration_sec: f32 },
    /// Export was force-stopped by user; incomplete non-MKV (e.g. .mp4) output was removed.
    CancelledDeleted { frames: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VideoCodec {
    H264Nvenc,
    HevcNvenc,
    Av1Nvenc,
    LibSvtAv1,
    LibAomAv1,
    LibX264,
    LibX265,
    ProRes4444,
}

impl VideoCodec {
    pub const ALL: [VideoCodec; 8] = [
        VideoCodec::H264Nvenc,
        VideoCodec::HevcNvenc,
        VideoCodec::Av1Nvenc,
        VideoCodec::LibSvtAv1,
        VideoCodec::LibAomAv1,
        VideoCodec::LibX264,
        VideoCodec::LibX265,
        VideoCodec::ProRes4444,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::H264Nvenc => "H.264 硬编 (NVIDIA NVENC)",
            Self::HevcNvenc => "H.265 / HEVC 硬编 (NVIDIA NVENC)",
            Self::Av1Nvenc => "AV1 硬编 (NVIDIA NVENC)",
            Self::LibSvtAv1 => "AV1 软编 (CPU SVT-AV1 · 推荐)",
            Self::LibAomAv1 => "AV1 软编 (CPU libaom-av1)",
            Self::LibX264 => "H.264 软编 (CPU libx264)",
            Self::LibX265 => "H.265 软编 (CPU libx265)",
            Self::ProRes4444 => "Apple ProRes 4444 (无损母版)",
        }
    }

    pub fn is_nvenc(self) -> bool {
        matches!(self, Self::H264Nvenc | Self::HevcNvenc | Self::Av1Nvenc)
    }

    pub fn is_av1_soft(self) -> bool {
        matches!(self, Self::LibSvtAv1 | Self::LibAomAv1)
    }

    pub fn supports_rate_control(self) -> bool {
        self != Self::ProRes4444
    }

    /// Name of the constant-quality parameter used by this encoder (`CQ` for NVENC, `CRF` for CPU).
    pub fn quality_param_name(self) -> &'static str {
        if self.is_nvenc() {
            "CQ"
        } else {
            "CRF"
        }
    }

    pub fn quality_range(self) -> (u32, u32) {
        match self {
            Self::Av1Nvenc | Self::LibSvtAv1 | Self::LibAomAv1 => (0, 63),
            Self::H264Nvenc | Self::HevcNvenc => (1, 51),
            Self::LibX264 | Self::LibX265 => (0, 51),
            Self::ProRes4444 => (0, 0),
        }
    }

    pub fn default_quality(self) -> u32 {
        match self {
            Self::H264Nvenc => 19,
            Self::HevcNvenc => 21,
            Self::Av1Nvenc => 24,
            Self::LibSvtAv1 => 26,
            Self::LibAomAv1 => 28,
            Self::LibX264 => 18,
            Self::LibX265 => 20,
            Self::ProRes4444 => 0,
        }
    }

    pub fn from_cli(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "h264_nvenc" | "nvenc" => Self::H264Nvenc,
            "hevc_nvenc" | "h265_nvenc" => Self::HevcNvenc,
            "av1_nvenc" => Self::Av1Nvenc,
            "svtav1" | "libsvtav1" | "av1_sw" | "av1_cpu" | "av1" => Self::LibSvtAv1,
            "aom" | "libaom" | "libaom-av1" | "aom-av1" => Self::LibAomAv1,
            "libx265" | "x265" | "hevc" | "h265" => Self::LibX265,
            "prores" | "prores_ks" | "prores4444" => Self::ProRes4444,
            _ => Self::LibX264,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RateControlMode {
    /// Constant Quality (NVENC `-cq` / CPU `-crf`)
    Quality,
    /// Target Bitrate (`-b:v <N>M`)
    Bitrate,
}

impl RateControlMode {
    pub fn from_cli(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "bitrate" | "cbr" | "vbr" | "bps" => Self::Bitrate,
            _ => Self::Quality,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioExportMode {
    /// Copy source audio stream bit-for-bit without re-encoding (`-c:a copy`)
    StreamCopy,
    /// Re-encode to AAC 320 kbps (maximum compatibility across browsers & platforms)
    Aac320k,
    /// Re-encode to lossless FLAC
    FlacLossless,
    /// Re-encode to Opus 256 kbps
    Opus256k,
}

impl AudioExportMode {
    pub const ALL: [AudioExportMode; 4] = [
        AudioExportMode::StreamCopy,
        AudioExportMode::Aac320k,
        AudioExportMode::FlacLossless,
        AudioExportMode::Opus256k,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::StreamCopy => "直接复制源音频流 (-c:a copy · 无损零重编)",
            Self::Aac320k => "AAC 320kbps（全平台最佳兼容）",
            Self::FlacLossless => "FLAC 无损重编码",
            Self::Opus256k => "Opus 256kbps",
        }
    }

    pub fn from_cli(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "aac" | "aac320" | "aac320k" => Self::Aac320k,
            "flac" | "lossless" => Self::FlacLossless,
            "opus" | "opus256" => Self::Opus256k,
            _ => Self::StreamCopy,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExportSettings {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub codec: VideoCodec,
    pub rate_control: RateControlMode,
    /// Constant Quality value (CQ for NVENC, CRF for x264/x265/SVT-AV1/libaom). Lower = higher quality.
    pub quality: u32,
    /// Target video bitrate in Mbps when `rate_control == RateControlMode::Bitrate`.
    pub bitrate_mbps: u32,
    /// Speed preset for SVT-AV1 (0=slowest/best .. 13=fastest, default 6) or libaom cpu-used (0..8).
    pub av1_speed_preset: u32,
    pub audio_mode: AudioExportMode,
    pub start_sec: f32,
    pub duration_sec: Option<f32>,
    pub output_path: PathBuf,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            width: 1920,
            height: 1080,
            fps: 60,
            codec: VideoCodec::H264Nvenc,
            rate_control: RateControlMode::Quality,
            quality: VideoCodec::H264Nvenc.default_quality(),
            bitrate_mbps: 18,
            av1_speed_preset: 6,
            audio_mode: AudioExportMode::StreamCopy,
            start_sec: 0.0,
            duration_sec: None,
            output_path: PathBuf::from("prismviz_output.mp4"),
        }
    }
}

pub fn dsp_config_from_scene(scene: &SceneConfig) -> DspConfig {
    DspConfig {
        fft_size: scene.dsp.fft_size,
        bar_count: scene.spectrum.bar_count,
        min_hz: scene.dsp.min_hz,
        max_hz: scene.dsp.max_hz,
        hz_linear_factor: scene.dsp.hz_linear_factor,
        a_weight: scene.dsp.a_weight,
        gain: scene.dsp.gain,
        smooth: scene.dsp.smooth,
        mirror: scene.dsp.mirror,
        beat_mode: match scene.dsp.beat_mode {
            SceneBeatMode::KickTransient => BeatMode::KickTransient,
            SceneBeatMode::LowFreqEnvelope => BeatMode::LowFreqEnvelope,
            SceneBeatMode::SpectrumRange => BeatMode::SpectrumRange,
        },
        kick_sensitivity: scene.dsp.kick_sensitivity,
        beat_range_first: scene.dsp.beat_range_first,
        beat_range_last: scene.dsp.beat_range_last,
        beat_smooth: scene.dsp.beat_smooth,
        auto_level: scene.dsp.auto_level,
        transient_beat: scene.dsp.transient_beat,
        eq_low: scene.dsp.eq_low,
        eq_mid: scene.dsp.eq_mid,
        eq_high: scene.dsp.eq_high,
    }
}

/// Render a deterministic high-resolution PNG snapshot at `time_sec` (pre-warmed for natural motion/smoothing).
pub fn render_snapshot_png(
    scene: &SceneConfig,
    track: &AudioTrack,
    custom_bg: Option<&RgbaImage>,
    time_sec: f32,
    width: u32,
    height: u32,
    output_path: &Path,
) -> Result<()> {
    let mut renderer = PrismRenderer::new_headless(width, height)?;
    renderer.set_cover_image(&track.cover_art);
    if let Some(bg) = custom_bg {
        renderer.set_background_image(bg);
    }

    let dsp_cfg = dsp_config_from_scene(scene);
    let mut analyzer = AudioAnalyzer::new(dsp_cfg.fft_size);
    let dt = 1.0 / 60.0;

    let warmup = 18;
    for step in (0..=warmup).rev() {
        let t = (time_sec - step as f32 * dt).max(0.0);
        let frame_data = analyzer.analyze(track, t, dt, &dsp_cfg);
        renderer.render_frame(scene, track, &frame_data, dt);
    }

    let rgba = renderer.readback_rgba()?;
    let img: ImageBuffer<Rgba<u8>, Vec<u8>> = ImageBuffer::from_raw(width, height, rgba)
        .ok_or_else(|| anyhow!("Failed to construct image buffer from GPU pixels"))?;
    if let Some(parent) = output_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    img.save(output_path)
        .with_context(|| format!("Failed to save snapshot to {}", output_path.display()))?;
    Ok(())
}

/// Deterministically render every frame on GPU and pipe directly to FFmpeg with synchronized audio.
pub fn export_video<F>(
    scene: &SceneConfig,
    track: &AudioTrack,
    custom_bg: Option<&RgbaImage>,
    settings: &ExportSettings,
    on_progress: F,
) -> Result<()>
where
    F: FnMut(u32, u32),
{
    let never_cancel = AtomicBool::new(false);
    let _ = export_video_cancellable(scene, track, custom_bg, settings, &never_cancel, on_progress)?;
    Ok(())
}

/// Cancellable GPU video export:
/// - If `cancel` becomes true during export and output is `.mkv`, closes FFmpeg stdin gracefully
///   so FFmpeg finalizes and preserves the already-exported playable portion (with matching audio).
/// - If `cancel` becomes true for `.mp4` (or other non-MKV containers), terminates FFmpeg
///   immediately and removes the incomplete output file.
pub fn export_video_cancellable<F>(
    scene: &SceneConfig,
    track: &AudioTrack,
    custom_bg: Option<&RgbaImage>,
    settings: &ExportSettings,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<ExportOutcome>
where
    F: FnMut(u32, u32),
{
    let width = settings.width.max(128) & !1;
    let height = settings.height.max(128) & !1;
    let fps = settings.fps.clamp(15, 120);
    let start_sec = settings.start_sec.clamp(0.0, (track.duration_sec - 0.1).max(0.0));
    let avail = (track.duration_sec - start_sec).max(0.2);
    let dur_sec = settings
        .duration_sec
        .map(|d| d.clamp(0.2, avail))
        .unwrap_or(avail);
    let total_frames = ((dur_sec * fps as f32).ceil() as u32).max(1);

    let mut renderer = PrismRenderer::new_headless(width, height)?;
    renderer.set_cover_image(&track.cover_art);
    if let Some(bg) = custom_bg {
        renderer.set_background_image(bg);
    }

    // Prepare audio input for FFmpeg (use original file or write temporary WAV for demo track)
    let mut temp_wav: Option<PathBuf> = None;
    let audio_input = if let Some(ref p) = track.source_path {
        p.clone()
    } else {
        let tmp = std::env::temp_dir().join(format!("prismviz_audio_{}.wav", std::process::id()));
        write_stereo_wav(&tmp, &track.samples, track.sample_rate)?;
        temp_wav = Some(tmp.clone());
        tmp
    };

    if let Some(parent) = settings.output_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    let out_ext = settings
        .output_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("mp4")
        .to_ascii_lowercase();
    let in_ext = audio_input
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-y",
        "-v",
        "warning",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgba",
        "-s",
        &format!("{width}x{height}"),
        "-r",
        &fps.to_string(),
        "-i",
        "pipe:0",
    ]);

    // Audio input trimming
    if start_sec > 0.001 {
        cmd.args(["-ss", &format!("{start_sec:.3}")]);
    }
    if settings.duration_sec.is_some() {
        cmd.args(["-t", &format!("{dur_sec:.3}")]);
    }
    cmd.args([
        "-i",
        audio_input
            .to_str()
            .ok_or_else(|| anyhow!("Non-UTF8 audio path"))?,
        "-map",
        "0:v:0",
        "-map",
        "1:a:0",
    ]);

    // --- Video Encoder & Rate Control (CQ / CRF vs Bitrate) ---
    let (q_min, q_max) = settings.codec.quality_range();
    let q_val = settings.quality.clamp(q_min, q_max).to_string();
    let br_m = settings.bitrate_mbps.clamp(1, 200);
    let br = format!("{br_m}M");
    let max_br = format!("{}M", (br_m * 3 / 2).max(br_m + 1));
    let buf_br = format!("{}M", br_m * 2);

    match settings.codec {
        VideoCodec::H264Nvenc => {
            cmd.args(["-c:v", "h264_nvenc", "-preset", "p5", "-rc", "vbr"]);
            match settings.rate_control {
                RateControlMode::Quality => {
                    cmd.args(["-cq", &q_val, "-b:v", "0"]);
                }
                RateControlMode::Bitrate => {
                    cmd.args(["-b:v", &br, "-maxrate", &max_br, "-bufsize", &buf_br]);
                }
            }
            cmd.args(["-pix_fmt", "yuv420p"]);
        }
        VideoCodec::HevcNvenc => {
            cmd.args(["-c:v", "hevc_nvenc", "-preset", "p5", "-rc", "vbr"]);
            match settings.rate_control {
                RateControlMode::Quality => {
                    cmd.args(["-cq", &q_val, "-b:v", "0"]);
                }
                RateControlMode::Bitrate => {
                    cmd.args(["-b:v", &br, "-maxrate", &max_br, "-bufsize", &buf_br]);
                }
            }
            cmd.args(["-pix_fmt", "yuv420p"]);
        }
        VideoCodec::Av1Nvenc => {
            cmd.args(["-c:v", "av1_nvenc", "-preset", "p5", "-rc", "vbr"]);
            match settings.rate_control {
                RateControlMode::Quality => {
                    cmd.args(["-cq", &q_val, "-b:v", "0"]);
                }
                RateControlMode::Bitrate => {
                    cmd.args(["-b:v", &br, "-maxrate", &max_br, "-bufsize", &buf_br]);
                }
            }
            cmd.args(["-pix_fmt", "yuv420p"]);
        }
        VideoCodec::LibSvtAv1 => {
            let preset_s = settings.av1_speed_preset.clamp(0, 13).to_string();
            cmd.args(["-c:v", "libsvtav1", "-preset", &preset_s]);
            match settings.rate_control {
                RateControlMode::Quality => {
                    cmd.args(["-crf", &q_val]);
                }
                RateControlMode::Bitrate => {
                    cmd.args(["-b:v", &br, "-svtav1-params", "rc=1"]);
                }
            }
            // 10-bit 4:2:0 AV1 dramatically reduces dark-gradient banding with zero extra size overhead
            cmd.args(["-pix_fmt", "yuv420p10le"]);
        }
        VideoCodec::LibAomAv1 => {
            let cpu_used = settings.av1_speed_preset.clamp(0, 8).to_string();
            cmd.args(["-c:v", "libaom-av1", "-cpu-used", &cpu_used, "-row-mt", "1"]);
            match settings.rate_control {
                RateControlMode::Quality => {
                    cmd.args(["-crf", &q_val, "-b:v", "0"]);
                }
                RateControlMode::Bitrate => {
                    cmd.args(["-b:v", &br]);
                }
            }
            cmd.args(["-pix_fmt", "yuv420p10le"]);
        }
        VideoCodec::LibX264 => {
            cmd.args(["-c:v", "libx264", "-preset", "medium"]);
            match settings.rate_control {
                RateControlMode::Quality => {
                    cmd.args(["-crf", &q_val]);
                }
                RateControlMode::Bitrate => {
                    cmd.args(["-b:v", &br, "-maxrate", &max_br, "-bufsize", &buf_br]);
                }
            }
            cmd.args(["-pix_fmt", "yuv420p"]);
        }
        VideoCodec::LibX265 => {
            cmd.args(["-c:v", "libx265", "-preset", "medium"]);
            match settings.rate_control {
                RateControlMode::Quality => {
                    cmd.args(["-crf", &q_val]);
                }
                RateControlMode::Bitrate => {
                    cmd.args(["-b:v", &br, "-maxrate", &max_br, "-bufsize", &buf_br]);
                }
            }
            cmd.args(["-pix_fmt", "yuv420p"]);
        }
        VideoCodec::ProRes4444 => {
            cmd.args([
                "-c:v",
                "prores_ks",
                "-profile:v",
                "4",
                "-pix_fmt",
                "yuva444p10le",
            ]);
        }
    }

    // --- Audio Stream Mode (Direct Stream Copy vs Re-encode) ---
    match settings.audio_mode {
        AudioExportMode::StreamCopy => {
            // Raw PCM WAV cannot be muxed directly into an MP4 container; upgrade transparently to lossless FLAC for MP4.
            if out_ext == "mp4" && matches!(in_ext.as_str(), "wav" | "aiff" | "aif" | "pcm") {
                tracing::info!(
                    "Source audio is uncompressed WAV/PCM targeting .mp4; using lossless FLAC instead of raw PCM copy"
                );
                cmd.args(["-c:a", "flac"]);
            } else {
                cmd.args(["-c:a", "copy"]);
            }
        }
        AudioExportMode::Aac320k => {
            cmd.args(["-c:a", "aac", "-b:a", "320k"]);
        }
        AudioExportMode::FlacLossless => {
            cmd.args(["-c:a", "flac"]);
        }
        AudioExportMode::Opus256k => {
            cmd.args(["-c:a", "libopus", "-b:a", "256k"]);
        }
    }

    cmd.args(["-shortest"]);
    if matches!(out_ext.as_str(), "mp4" | "m4v" | "mov") {
        cmd.args(["-movflags", "+faststart"]);
    }
    cmd.arg(
        settings
            .output_path
            .to_str()
            .ok_or_else(|| anyhow!("Non-UTF8 output path"))?,
    );

    let mut child = cmd
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("Failed to launch ffmpeg")?;

    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| anyhow!("Failed to open ffmpeg stdin pipe"))?;

    let dsp_cfg = dsp_config_from_scene(scene);
    let mut analyzer = AudioAnalyzer::new(dsp_cfg.fft_size);
    let dt = 1.0 / fps as f32;

    let mut write_err: Option<anyhow::Error> = None;
    let mut rendered_frames: u32 = 0;
    let mut was_cancelled = false;

    for f in 0..total_frames {
        if cancel.load(Ordering::Acquire) {
            was_cancelled = true;
            break;
        }
        let t = start_sec + f as f32 * dt;
        let audio = analyzer.analyze(track, t, dt, &dsp_cfg);
        renderer.render_frame(scene, track, &audio, dt);
        let rgba = renderer.readback_rgba()?;
        if cancel.load(Ordering::Acquire) {
            was_cancelled = true;
            break;
        }
        if let Err(e) = stdin.write_all(&rgba) {
            if cancel.load(Ordering::Acquire) {
                was_cancelled = true;
            } else {
                write_err = Some(anyhow!("Failed piping frame {f} to ffmpeg: {e}"));
            }
            break;
        }
        rendered_frames = f + 1;
        on_progress(rendered_frames, total_frames);
    }
    drop(stdin);

    if was_cancelled {
        let keep_partial_mkv = out_ext == "mkv" && rendered_frames > 0;
        if keep_partial_mkv {
            // Let FFmpeg flush buffered frames and write valid Matroska Cues/SeekHead (-shortest cuts audio cleanly)
            let deadline = Instant::now() + Duration::from_secs(6);
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) => {
                        if Instant::now() >= deadline {
                            let _ = child.kill();
                            let _ = child.wait();
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(35));
                    }
                    Err(_) => {
                        let _ = child.kill();
                        let _ = child.wait();
                        break;
                    }
                }
            }
            if let Some(tmp) = temp_wav {
                let _ = std::fs::remove_file(tmp);
            }
            let valid_file = std::fs::metadata(&settings.output_path)
                .map(|m| m.len() > 0)
                .unwrap_or(false);
            if valid_file {
                return Ok(ExportOutcome::CancelledKept {
                    frames: rendered_frames,
                    duration_sec: rendered_frames as f32 / fps as f32,
                });
            }
            let _ = std::fs::remove_file(&settings.output_path);
            return Ok(ExportOutcome::CancelledDeleted {
                frames: rendered_frames,
            });
        } else {
            // Force-kill immediately and delete incomplete MP4 / non-MKV / 0-frame output
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(&settings.output_path);
            if let Some(tmp) = temp_wav {
                let _ = std::fs::remove_file(tmp);
            }
            return Ok(ExportOutcome::CancelledDeleted {
                frames: rendered_frames,
            });
        }
    }

    let output = child.wait_with_output()?;
    if let Some(tmp) = temp_wav {
        let _ = std::fs::remove_file(tmp);
    }

    if !output.status.success() {
        let err_msg = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!(
            "FFmpeg exited with {}: {}",
            output.status,
            err_msg.trim()
        ));
    }
    if let Some(e) = write_err {
        return Err(e);
    }
    Ok(ExportOutcome::Completed {
        frames: rendered_frames,
    })
}

fn write_stereo_wav(path: &Path, samples: &[f32], sample_rate: u32) -> Result<()> {
    let mut file = std::fs::File::create(path)?;
    let num_samples = samples.len() as u32;
    let data_bytes = num_samples * 2;
    let byte_rate = sample_rate * 2 * 2;
    let riff_size = 36 + data_bytes;

    file.write_all(b"RIFF")?;
    file.write_all(&riff_size.to_le_bytes())?;
    file.write_all(b"WAVE")?;
    file.write_all(b"fmt ")?;
    file.write_all(&16u32.to_le_bytes())?;
    file.write_all(&1u16.to_le_bytes())?;
    file.write_all(&2u16.to_le_bytes())?;
    file.write_all(&sample_rate.to_le_bytes())?;
    file.write_all(&byte_rate.to_le_bytes())?;
    file.write_all(&4u16.to_le_bytes())?;
    file.write_all(&16u16.to_le_bytes())?;
    file.write_all(b"data")?;
    file.write_all(&data_bytes.to_le_bytes())?;

    let mut pcm = Vec::with_capacity(data_bytes as usize);
    for &s in samples {
        let q = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        pcm.extend_from_slice(&q.to_le_bytes());
    }
    file.write_all(&pcm)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_audio::generate_demo_track;
    use prism_scene::{PresetId, preset_scene};

    #[test]
    fn cancel_mp4_deletes_incomplete_file_and_cancel_mkv_preserves_partial_video() {
        let track = generate_demo_track(5.0);
        let scene = preset_scene(PresetId::MinorityShowcase);

        // 1) Force-stop MP4 after 15 frames -> file MUST be deleted
        let mp4_path = std::env::temp_dir().join(format!(
            "prismviz_test_cancel_{}.mp4",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&mp4_path);
        let cancel_mp4 = AtomicBool::new(false);
        let mp4_settings = ExportSettings {
            width: 320,
            height: 180,
            fps: 30,
            codec: VideoCodec::LibX264,
            rate_control: RateControlMode::Quality,
            quality: 28,
            audio_mode: AudioExportMode::Aac320k,
            start_sec: 0.0,
            duration_sec: Some(4.0),
            output_path: mp4_path.clone(),
            ..ExportSettings::default()
        };
        let out_mp4 = export_video_cancellable(
            &scene,
            &track,
            None,
            &mp4_settings,
            &cancel_mp4,
            |cur, _tot| {
                if cur >= 15 {
                    cancel_mp4.store(true, Ordering::Release);
                }
            },
        )
        .expect("MP4 cancellation should return Ok(CancelledDeleted)");
        assert!(
            matches!(out_mp4, ExportOutcome::CancelledDeleted { frames } if frames >= 15),
            "expected CancelledDeleted, got {out_mp4:?}"
        );
        assert!(
            !mp4_path.exists(),
            "incomplete MP4 file must be deleted after force-stop"
        );

        // 2) Force-stop MKV after 24 frames (0.8s @ 30fps) -> partial playable MKV MUST be kept
        let mkv_path = std::env::temp_dir().join(format!(
            "prismviz_test_cancel_{}.mkv",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&mkv_path);
        let cancel_mkv = AtomicBool::new(false);
        let mkv_settings = ExportSettings {
            width: 320,
            height: 180,
            fps: 30,
            codec: VideoCodec::LibX264,
            rate_control: RateControlMode::Quality,
            quality: 28,
            audio_mode: AudioExportMode::Aac320k,
            start_sec: 0.0,
            duration_sec: Some(4.0),
            output_path: mkv_path.clone(),
            ..ExportSettings::default()
        };
        let out_mkv = export_video_cancellable(
            &scene,
            &track,
            None,
            &mkv_settings,
            &cancel_mkv,
            |cur, _tot| {
                if cur >= 24 {
                    cancel_mkv.store(true, Ordering::Release);
                }
            },
        )
        .expect("MKV cancellation should return Ok(CancelledKept)");
        assert!(
            matches!(out_mkv, ExportOutcome::CancelledKept { frames, .. } if frames >= 24),
            "expected CancelledKept, got {out_mkv:?}"
        );
        assert!(
            mkv_path.exists(),
            "partial MKV file must be preserved after force-stop"
        );
        let meta = std::fs::metadata(&mkv_path).expect("stat partial MKV");
        assert!(meta.len() > 2048, "partial MKV should have valid media bytes");

        // Verify ffprobe can cleanly parse the preserved partial MKV container & duration (~0.8s, not 4.0s)
        let probe = Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-show_entries",
                "format=duration",
                "-of",
                "default=nw=1:nk=1",
            ])
            .arg(&mkv_path)
            .output()
            .expect("run ffprobe on preserved MKV");
        assert!(
            probe.status.success(),
            "ffprobe failed on preserved partial MKV: {}",
            String::from_utf8_lossy(&probe.stderr)
        );
        let probed_dur: f32 = String::from_utf8_lossy(&probe.stdout)
            .trim()
            .parse()
            .expect("parse probed MKV duration");
        assert!(
            probed_dur >= 0.5 && probed_dur <= 1.5,
            "expected preserved MKV duration near 0.8s, got {probed_dur}s"
        );

        let _ = std::fs::remove_file(&mkv_path);
    }
}
