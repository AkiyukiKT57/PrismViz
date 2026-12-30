use crate::lyrics::{find_and_load_sidecar_lyrics, parse_lyrics};
use crate::metadata::{
    extract_palette, generate_demo_cover, generate_demo_lyrics, read_metadata,
};
use crate::AudioTrack;
use anyhow::{Context, Result, anyhow};
use std::f32::consts::TAU;
use std::fs::File;
use std::path::Path;
use std::process::Command;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// Decode any audio file to interleaved stereo f32 PCM.
/// Tries pure-Rust `symphonia` first, then falls back to `ffmpeg` CLI if needed.
pub fn load_audio_file(path: &Path) -> Result<AudioTrack> {
    let (samples, sample_rate) = decode_with_symphonia(path)
        .or_else(|e| {
            tracing::warn!("Symphonia decode failed ({e:#}), falling back to ffmpeg");
            decode_with_ffmpeg(path)
        })
        .with_context(|| format!("Failed to decode audio file: {}", path.display()))?;

    let duration_sec = (samples.len() / 2) as f32 / sample_rate.max(1) as f32;
    let mut metadata = read_metadata(path);
    if metadata.title.is_empty() {
        metadata.title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Untitled Track")
            .to_string();
    }
    if metadata.format_badge.is_empty() {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("AUDIO")
            .to_uppercase();
        metadata.format_badge = format!("{ext} · {:.1}kHz", sample_rate as f32 / 1000.0);
    }

    // Load sidecar lyrics (.elrc/.lrc/.ttml/.yrc/.qrc/.srt/.ass) if present, otherwise embedded tags.
    let lyrics = find_and_load_sidecar_lyrics(path)
        .or_else(|| metadata.embedded_lyrics.as_deref().map(parse_lyrics))
        .unwrap_or_default();

    let cover_art = metadata
        .cover_art
        .take()
        .or_else(|| find_sidecar_cover(path))
        .unwrap_or_else(generate_demo_cover);
    let palette = extract_palette(&cover_art);

    let reference_rms = AudioTrack::compute_reference_rms(&samples, sample_rate);
    let (kick_env_100hz, low_env_100hz) = AudioTrack::compute_low_band_envelopes(&samples, sample_rate);
    Ok(AudioTrack {
        samples,
        sample_rate,
        duration_sec,
        reference_rms,
        kick_env_100hz,
        low_env_100hz,
        source_path: Some(path.to_path_buf()),
        metadata,
        lyrics,
        cover_art,
        palette,
    })
}

fn find_sidecar_cover(audio_path: &Path) -> Option<image::RgbaImage> {
    let dir = audio_path.parent()?;
    for name in [
        "cover.jpg",
        "cover.png",
        "Cover.jpg",
        "Cover.png",
        "Folder.jpg",
        "folder.jpg",
        "front.jpg",
        "front.png",
    ] {
        let candidate = dir.join(name);
        if candidate.exists() {
            if let Ok(img) = image::open(&candidate) {
                return Some(img.to_rgba8());
            }
        }
    }
    None
}

fn decode_with_symphonia(path: &Path) -> Result<(Vec<f32>, u32)> {
    let file = File::open(path)?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe().format(
        &hint,
        mss,
        &FormatOptions::default(),
        &MetadataOptions::default(),
    )?;
    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != symphonia::core::codecs::CODEC_TYPE_NULL)
        .ok_or_else(|| anyhow!("No supported audio tracks found"))?;
    let track_id = track.id;
    let sample_rate = track.codec_params.sample_rate.unwrap_or(44100);

    let mut decoder =
        symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default())?;
    let mut stereo_out: Vec<f32> = Vec::with_capacity(sample_rate as usize * 60 * 2);

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymphoniaError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                break;
            }
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(_) => break,
        };
        if packet.track_id() != track_id {
            continue;
        }

        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(_) => break,
        };

        let spec = *decoded.spec();
        let channels = spec.channels.count().max(1);
        let mut buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        buf.copy_interleaved_ref(decoded);
        let slice = buf.samples();

        if channels == 1 {
            for &s in slice {
                stereo_out.push(s);
                stereo_out.push(s);
            }
        } else {
            for frame in slice.chunks_exact(channels) {
                stereo_out.push(frame[0]);
                stereo_out.push(frame[1]);
            }
        }
    }

    if stereo_out.is_empty() {
        return Err(anyhow!("Decoded 0 audio frames"));
    }
    Ok((stereo_out, sample_rate))
}

fn decode_with_ffmpeg(path: &Path) -> Result<(Vec<f32>, u32)> {
    let target_sr = 48000u32;
    let output = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-i",
            path.to_str().ok_or_else(|| anyhow!("Non-UTF8 path"))?,
            "-f",
            "f32le",
            "-acodec",
            "pcm_f32le",
            "-ac",
            "2",
            "-ar",
            &target_sr.to_string(),
            "pipe:1",
        ])
        .output()
        .context("Failed to execute ffmpeg for fallback audio decoding")?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!("ffmpeg decode error: {err}"));
    }

    let bytes = output.stdout;
    let mut samples = Vec::with_capacity(bytes.len() / 4);
    for chunk in bytes.chunks_exact(4) {
        samples.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    if samples.is_empty() {
        return Err(anyhow!("ffmpeg decoded 0 audio samples"));
    }
    Ok((samples, target_sr))
}

/// Synthesize a rich stereo electronic demo track (122 BPM) so users can preview
/// every preset, beat pulse, VU meter, and Lissajous phase trace immediately.
pub fn generate_demo_track(duration_sec: f32) -> AudioTrack {
    let sample_rate = 48_000u32;
    let total_frames = (duration_sec * sample_rate as f32) as usize;
    let mut samples = Vec::with_capacity(total_frames * 2);

    let bpm = 122.0f32;
    let beat_dur = 60.0 / bpm;

    // Lush synthwave minor chord progression (Am - F - C - G)
    let chords: [[f32; 4]; 4] = [
        [220.00, 261.63, 329.63, 392.00], // Am7
        [174.61, 220.00, 261.63, 329.63], // Fmaj7
        [130.81, 196.00, 261.63, 329.63], // Cmaj7
        [196.00, 246.94, 293.66, 392.00], // G6
    ];
    let bass_roots = [55.00f32, 43.65, 65.41, 49.00];

    let mut rng_state: u32 = 0x1337_cafe;
    let mut next_noise = || -> f32 {
        rng_state = rng_state.wrapping_mul(1664525).wrapping_add(1013904223);
        ((rng_state >> 9) as f32 / (1u32 << 23) as f32) * 2.0 - 1.0
    };

    for i in 0..total_frames {
        let t = i as f32 / sample_rate as f32;
        let beat_pos = t / beat_dur;
        let beat_phase = beat_pos.fract();
        let bar_idx = ((beat_pos / 4.0) as usize) % chords.len();

        // 1. Punchy 4-on-the-floor kick drum
        let kick_env = (-beat_phase * 14.0).exp();
        let kick_freq = 44.0 + 135.0 * (-beat_phase * 38.0).exp();
        let kick = (TAU * kick_freq * beat_phase * beat_dur).sin() * kick_env * 0.62;

        // 2. Sidechained warm sub + saw bass
        let sidechain = 1.0 - 0.65 * (-beat_phase * 9.0).exp();
        let bass_f = bass_roots[bar_idx];
        let sub = (TAU * bass_f * t).sin() * 0.28;
        let saw_bass = ((bass_f * 2.0 * t).fract() * 2.0 - 1.0) * 0.12;
        let bass = (sub + saw_bass) * sidechain;

        // 3. Stereo detuned synth pad chords
        let chord = chords[bar_idx];
        let mut pad_l = 0.0f32;
        let mut pad_r = 0.0f32;
        for (ci, &freq) in chord.iter().enumerate() {
            let detune = 1.0 + (ci as f32 - 1.5) * 0.0035;
            let osc_l = (TAU * freq * detune * t).sin()
                + 0.35 * (TAU * freq * 2.0 * detune * t).sin();
            let osc_r = (TAU * freq / detune * t + 0.7).sin()
                + 0.35 * (TAU * freq * 2.0 / detune * t + 1.2).sin();
            pad_l += osc_l;
            pad_r += osc_r;
        }
        let pad_scale = 0.075 * sidechain;
        pad_l *= pad_scale;
        pad_r *= pad_scale;

        // 4. Shimmering stereo 16th-note arpeggio with rich harmonics across mids & highs
        let step16 = (beat_pos * 4.0) as usize;
        let step_phase = (beat_pos * 4.0).fract();
        let arp_freq = chord[step16 % 4] * if (step16 / 4) % 2 == 0 { 2.0 } else { 4.0 };
        let arp_env = (-step_phase * 7.0).exp();
        let arp_sig = ((TAU * arp_freq * t).sin()
            + 0.45 * (TAU * arp_freq * 2.0 * t).sin()
            + 0.25 * (TAU * arp_freq * 3.0 * t).sin()
            + 0.14 * (TAU * arp_freq * 5.0 * t).sin())
            * arp_env
            * 0.16;
        let pan = 0.5 + 0.42 * (t * 0.85).sin();
        let arp_l = arp_sig * (1.0 - pan).sqrt();
        let arp_r = arp_sig * pan.sqrt();

        // 5. Crisp 8th-note shimmer hi-hat for lively treble spectrum
        let hat_phase = (beat_pos * 2.0).fract();
        let hat_env = (-hat_phase * 28.0).exp();
        let hat = next_noise() * hat_env * 0.14;

        // Fade in / out smoothly
        let fade_in = (t / 0.6).min(1.0);
        let fade_out = ((duration_sec - t) / 1.0).clamp(0.0, 1.0);
        let master = fade_in * fade_out;

        let l = ((kick + bass + pad_l + arp_l + hat * 0.9) * master).tanh();
        let r = ((kick + bass + pad_r + arp_r + hat * 1.1) * master).tanh();
        samples.push(l);
        samples.push(r);
    }

    let cover_art = generate_demo_cover();
    let palette = extract_palette(&cover_art);
    let lyrics = generate_demo_lyrics();

    let reference_rms = AudioTrack::compute_reference_rms(&samples, sample_rate);
    let (kick_env_100hz, low_env_100hz) = AudioTrack::compute_low_band_envelopes(&samples, sample_rate);
    AudioTrack {
        samples,
        sample_rate,
        duration_sec,
        reference_rms,
        kick_env_100hz,
        low_env_100hz,
        source_path: None,
        metadata: crate::TrackMetadata {
            title: "霓虹棱镜 · Neon Prism".to_string(),
            artist: "PrismViz Studio".to_string(),
            album: "Midnight Acrylic Sessions".to_string(),
            format_badge: "FLAC · 24bit / 48.0kHz · Hi-Res".to_string(),
            cover_art: None,
            embedded_lyrics: None,
        },
        lyrics,
        cover_art,
        palette,
    }
}
