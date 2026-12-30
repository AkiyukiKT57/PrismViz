mod gui;

use anyhow::Result;
use clap::{Parser, Subcommand};
use image::RgbaImage;
use prism_audio::{AudioTrack, generate_demo_track, load_audio_file, load_lyrics_file};
use prism_export::{
    AudioExportMode, ExportSettings, RateControlMode, VideoCodec, export_video, render_snapshot_png,
};
use prism_scene::{BackgroundFit, PresetId, SceneConfig, ShowcaseStyle, preset_scene};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "prism-app",
    about = "PrismViz — PC 音频可视化与 3D 玻璃立体专辑渲染引擎"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// 启动交互式桌面编辑器 (egui + wgpu 实时预览)
    Gui {
        /// 预设风格: glass / cd / fluid / pulse / retro / minority / sky-halo / editorial
        #[arg(long, default_value = "glass")]
        preset: String,
        /// 启动时自动载入的音频文件
        #[arg(long)]
        audio: Option<PathBuf>,
    },
    /// 无头 GPU 渲染单帧 PNG 预览图
    Snapshot {
        #[arg(long, default_value = "glass")]
        preset: String,
        #[arg(long)]
        audio: Option<PathBuf>,
        #[arg(long)]
        bg: Option<PathBuf>,
        #[arg(long)]
        cover: Option<PathBuf>,
        #[arg(long)]
        lrc: Option<PathBuf>,
        #[arg(long)]
        style: Option<String>,
        /// 背景非匹配比例适配模式: fill (裁切铺满) | ambient (流光扩图) | mirror (柔焦扩图)
        #[arg(long)]
        bg_fit: Option<String>,
        #[arg(long)]
        yaw: Option<f32>,
        #[arg(long, default_value_t = 4.6)]
        time: f32,
        #[arg(long, default_value_t = 1920)]
        width: u32,
        #[arg(long, default_value_t = 1080)]
        height: u32,
        #[arg(short, long, default_value = "snapshot.png")]
        output: PathBuf,
    },
    /// 无头 GPU 确定性离线渲染视频 (支持 NVENC / SVT-AV1 / x264 / 音频流直拷)
    Render {
        #[arg(long, default_value = "glass")]
        preset: String,
        #[arg(long)]
        audio: Option<PathBuf>,
        #[arg(long)]
        bg: Option<PathBuf>,
        #[arg(long)]
        cover: Option<PathBuf>,
        #[arg(long)]
        lrc: Option<PathBuf>,
        #[arg(long)]
        style: Option<String>,
        /// 背景非匹配比例适配模式: fill (裁切铺满) | ambient (流光扩图) | mirror (柔焦扩图)
        #[arg(long)]
        bg_fit: Option<String>,
        #[arg(long, default_value_t = 1920)]
        width: u32,
        #[arg(long, default_value_t = 1080)]
        height: u32,
        #[arg(long, default_value_t = 60)]
        fps: u32,
        /// 视频编码器: h264_nvenc / hevc_nvenc / av1_nvenc / libsvtav1 / libaom-av1 / libx264 / libx265 / prores
        #[arg(long, default_value = "h264_nvenc")]
        codec: String,
        /// 码率控制模式: quality (CQ/CRF) | bitrate (目标码率 Mbps)
        #[arg(long, default_value = "quality")]
        rc: String,
        /// 恒定质量值 (NVENC CQ 或 CPU CRF，越小画质越高；省略则按编码器取推荐值)
        #[arg(long, alias = "crf", alias = "cq")]
        quality: Option<u32>,
        /// 目标视频码率 Mbps (当 --rc bitrate 时生效)
        #[arg(long, default_value_t = 18)]
        bitrate: u32,
        /// AV1 软编速度预设 (SVT-AV1: 0~13，默认 6；libaom: 0~8)
        #[arg(long, default_value_t = 6)]
        av1_preset: u32,
        /// 音频导出方式: copy (直接复制源音频流) | aac | flac | opus
        #[arg(long, default_value = "copy")]
        audio_mode: String,
        #[arg(long, default_value_t = 0.0)]
        start: f32,
        #[arg(long)]
        duration: Option<f32>,
        #[arg(short, long, default_value = "output.mp4")]
        output: PathBuf,
    },
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,wgpu=warn,naga=warn".into()),
        )
        .init();

    let cli = Cli::parse();
    match cli.command {
        None => gui::run_gui(PresetId::GlassShowcase, None),
        Some(Commands::Gui { preset, audio }) => {
            let pid = PresetId::from_slug(&preset).unwrap_or(PresetId::GlassShowcase);
            gui::run_gui(pid, audio)
        }
        Some(Commands::Snapshot {
            preset,
            audio,
            bg,
            cover,
            lrc,
            style,
            bg_fit,
            yaw,
            time,
            width,
            height,
            output,
        }) => {
            let (mut scene, track, custom_bg) =
                prepare_cli_inputs(&preset, audio, bg, cover, lrc, style)?;
            if let Some(fit) = bg_fit.as_deref() {
                scene.background.fit_mode = parse_bg_fit(fit);
            }
            if let Some(y) = yaw {
                scene.stage3d.yaw_deg = y;
            }
            println!(
                "Rendering snapshot {}x{} @ {:.2}s [{}] -> {}",
                width,
                height,
                time,
                scene.name,
                output.display()
            );
            render_snapshot_png(&scene, &track, custom_bg.as_ref(), time, width, height, &output)?;
            println!("Saved: {}", output.display());
            Ok(())
        }
        Some(Commands::Render {
            preset,
            audio,
            bg,
            cover,
            lrc,
            style,
            bg_fit,
            width,
            height,
            fps,
            codec,
            rc,
            quality,
            bitrate,
            av1_preset,
            audio_mode,
            start,
            duration,
            output,
        }) => {
            let (mut scene, track, custom_bg) =
                prepare_cli_inputs(&preset, audio, bg, cover, lrc, style)?;
            if let Some(fit) = bg_fit.as_deref() {
                scene.background.fit_mode = parse_bg_fit(fit);
            }
            let parsed_codec = VideoCodec::from_cli(&codec);
            let parsed_rc = RateControlMode::from_cli(&rc);
            let parsed_audio = AudioExportMode::from_cli(&audio_mode);
            let q_val = quality.unwrap_or_else(|| parsed_codec.default_quality());
            let settings = ExportSettings {
                width,
                height,
                fps,
                codec: parsed_codec,
                rate_control: parsed_rc,
                quality: q_val,
                bitrate_mbps: bitrate,
                av1_speed_preset: av1_preset,
                audio_mode: parsed_audio,
                start_sec: start,
                duration_sec: duration,
                output_path: output.clone(),
            };
            let rc_desc = match settings.rate_control {
                RateControlMode::Quality => {
                    format!("{}={}", settings.codec.quality_param_name(), settings.quality)
                }
                RateControlMode::Bitrate => format!("{}Mbps", settings.bitrate_mbps),
            };
            println!(
                "Exporting video {}x{} @ {}fps ({}, {}, audio: {}) [{}] -> {}",
                width,
                height,
                fps,
                settings.codec.label(),
                rc_desc,
                settings.audio_mode.label(),
                scene.name,
                output.display()
            );
            let mut last_pct = 0u32;
            export_video(&scene, &track, custom_bg.as_ref(), &settings, |cur, tot| {
                let pct = (cur * 100) / tot.max(1);
                if pct >= last_pct + 10 || cur == tot {
                    last_pct = pct;
                    println!("  progress: {cur}/{tot} ({pct}%)");
                }
            })?;
            println!("Export complete: {}", output.display());
            Ok(())
        }
    }
}

fn prepare_cli_inputs(
    preset_slug: &str,
    audio: Option<PathBuf>,
    bg: Option<PathBuf>,
    cover: Option<PathBuf>,
    lrc: Option<PathBuf>,
    style_override: Option<String>,
) -> Result<(SceneConfig, AudioTrack, Option<RgbaImage>)> {
    let mut track = if let Some(ref p) = audio {
        load_audio_file(p)?
    } else {
        generate_demo_track(24.0)
    };
    if let Some(ref cp) = cover {
        let img = image::open(cp)?.to_rgba8();
        track.palette = prism_audio::extract_palette(&img);
        track.cover_art = img;
    }
    if let Some(ref lp) = lrc {
        track.lyrics = load_lyrics_file(lp)?;
    }

    let pid = PresetId::from_slug(preset_slug).unwrap_or(PresetId::GlassShowcase);
    let mut scene = preset_scene(pid);

    if let Some(ref st) = style_override {
        scene.stage3d.style = match st.to_lowercase().as_str() {
            "cd" | "jewel" | "cdjewel" => {
                scene.stage3d.disc_extrude = scene.stage3d.disc_extrude.max(0.62);
                ShowcaseStyle::CdJewel
            }
            "vinyl" => {
                scene.stage3d.disc_extrude = scene.stage3d.disc_extrude.max(0.68);
                ShowcaseStyle::VinylSleeve
            }
            "cassette" | "tape" => ShowcaseStyle::RetroCassette,
            _ => ShowcaseStyle::GlassSlab,
        };
    }

    let custom_bg = if let Some(ref bp) = bg {
        scene.background.mode = prism_scene::BackgroundMode::CustomImage;
        Some(image::open(bp)?.to_rgba8())
    } else {
        None
    };

    Ok((scene, track, custom_bg))
}

fn parse_bg_fit(s: &str) -> BackgroundFit {
    match s.to_lowercase().as_str() {
        "ambient" | "glow" | "ambientglow" | "outpaint" => BackgroundFit::AmbientGlow,
        "mirror" | "soft" | "softmirror" => BackgroundFit::SoftMirror,
        _ => BackgroundFit::FillCrop,
    }
}
