pub mod decode;
pub mod dsp;
pub mod lyrics;
pub mod metadata;
pub mod playback;

pub use decode::{generate_demo_track, load_audio_file};
pub use dsp::{AudioAnalyzer, AudioFrame, BeatMode, DspConfig};
pub use lyrics::{
    LyricLine, LyricPlaybackState, LyricWord, Lyrics, find_and_load_sidecar_lyrics,
    load_lyrics_file, parse_lyrics,
};
pub use metadata::{
    ColorPalette, TrackMetadata, extract_palette, generate_demo_cover, generate_demo_lyrics,
    read_metadata,
};
pub use playback::AudioPlayer;

use image::RgbaImage;
use std::path::PathBuf;

/// Decoded stereo audio track stored in memory for both low-latency playback
/// and 100% deterministic offline frame-accurate visualization rendering.
#[derive(Clone)]
pub struct AudioTrack {
    /// Interleaved stereo PCM samples (`[L0, R0, L1, R1, ...]`), normalized to `[-1.0, 1.0]`.
    pub samples: Vec<f32>,
    pub sample_rate: u32,
    pub duration_sec: f32,
    /// Precomputed gated P85 active RMS loudness of the whole track (for deterministic AGC).
    pub reference_rms: f32,
    /// Precomputed 100 Hz (10ms/bin) RMS envelope of 4th-order Kick bandpass (~42..120 Hz).
    pub kick_env_100hz: Vec<f32>,
    /// Precomputed 100 Hz (10ms/bin) RMS envelope of 2nd-order Low-Frequency lowpass (< 140 Hz).
    pub low_env_100hz: Vec<f32>,
    pub source_path: Option<PathBuf>,
    pub metadata: TrackMetadata,
    pub lyrics: Lyrics,
    pub cover_art: RgbaImage,
    pub palette: ColorPalette,
}

impl AudioTrack {
    pub fn frame_count(&self) -> usize {
        self.samples.len() / 2
    }

    pub fn sample_at(&self, frame_idx: usize) -> (f32, f32) {
        let base = frame_idx * 2;
        if base + 1 < self.samples.len() {
            (self.samples[base], self.samples[base + 1])
        } else {
            (0.0, 0.0)
        }
    }

    /// Precompute both 100 Hz envelopes (Kick 42..120Hz 4th-order BP + LowFreq <140Hz 2nd-order LP)
    /// once on track load (~6ms for a 5-min track) for O(1) deterministic beat detection.
    pub fn compute_low_band_envelopes(samples: &[f32], sample_rate: u32) -> (Vec<f32>, Vec<f32>) {
        let total_frames = samples.len() / 2;
        let sr = sample_rate.max(8000) as f32;
        if total_frames == 0 {
            return (Vec::new(), Vec::new());
        }

        // 4th-order cascaded RBJ Band-Pass centered at 72 Hz (Q = 0.85 -> crisp 42..120 Hz Kick isolation)
        let mut bp1 = Biquad::bandpass(sr, 72.0, 0.85);
        let mut bp2 = Biquad::bandpass(sr, 72.0, 0.85);
        // 2nd-order RBJ Low-Pass at 135 Hz (Q = 0.707 Butterworth -> clean low-frequency energy)
        let mut lp = Biquad::lowpass(sr, 135.0, 0.707);

        let hop = ((sr / 100.0).round() as usize).max(1); // 10ms per envelope bin
        let bins = total_frames.div_ceil(hop);
        let mut kick_env = Vec::with_capacity(bins);
        let mut low_env = Vec::with_capacity(bins);

        let mut acc_k = 0.0f32;
        let mut acc_l = 0.0f32;
        let mut cnt = 0usize;

        for i in 0..total_frames {
            let base = i * 2;
            let mono = 0.5 * (samples[base] + samples[base + 1]);
            let k = bp2.process(bp1.process(mono));
            let l = lp.process(mono);
            acc_k += k * k;
            acc_l += l * l;
            cnt += 1;

            if cnt >= hop || i + 1 == total_frames {
                kick_env.push((acc_k / cnt as f32).sqrt());
                low_env.push((acc_l / cnt as f32).sqrt());
                acc_k = 0.0;
                acc_l = 0.0;
                cnt = 0;
            }
        }
        (kick_env, low_env)
    }

    /// Compute gated active P85 RMS across the track (~ReplayGain-style loudness reference).
    pub fn compute_reference_rms(samples: &[f32], sample_rate: u32) -> f32 {
        let total_frames = samples.len() / 2;
        if total_frames == 0 {
            return 0.18;
        }
        let win_frames = ((sample_rate as usize) / 5).max(512); // 200ms blocks
        let stride = 8usize;
        let mut block_rms = Vec::with_capacity(total_frames / win_frames + 1);

        let mut i = 0usize;
        while i < total_frames {
            let end = (i + win_frames).min(total_frames);
            let mut sum_sq = 0.0f32;
            let mut cnt = 0usize;
            let mut k = i;
            while k < end {
                let base = k * 2;
                let m = 0.5 * (samples[base] + samples[base + 1]);
                sum_sq += m * m;
                cnt += 1;
                k += stride;
            }
            if cnt > 0 {
                let rms = (sum_sq / cnt as f32).sqrt();
                // Gate out near-silence blocks (< -40 dBFS)
                if rms > 0.01 {
                    block_rms.push(rms);
                }
            }
            i += win_frames;
        }

        if block_rms.is_empty() {
            return 0.18;
        }
        block_rms.sort_by(|a, b| a.total_cmp(b));
        let p85_idx = ((block_rms.len() as f32 * 0.85) as usize).min(block_rms.len() - 1);
        block_rms[p85_idx].clamp(0.03, 0.95)
    }
}

struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Biquad {
    fn bandpass(sr: f32, f0: f32, q: f32) -> Self {
        let w0 = std::f32::consts::TAU * (f0 / sr).clamp(0.0005, 0.45);
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        Self {
            b0: alpha / a0,
            b1: 0.0,
            b2: -alpha / a0,
            a1: (-2.0 * w0.cos()) / a0,
            a2: (1.0 - alpha) / a0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    fn lowpass(sr: f32, f0: f32, q: f32) -> Self {
        let w0 = std::f32::consts::TAU * (f0 / sr).clamp(0.0005, 0.45);
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 - cos_w0) * 0.5) / a0,
            b1: (1.0 - cos_w0) / a0,
            b2: ((1.0 - cos_w0) * 0.5) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}
