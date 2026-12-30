use crate::AudioTrack;
use rustfft::{Fft, FftPlanner, num_complex::Complex};
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;
use std::sync::Arc;

/// How background zoom, 3D cover bounce, and beat-reactive effects are triggered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BeatMode {
    /// Dedicated 4th-order time-domain Kick band (42..120 Hz) transient onset detector (Recommended).
    KickTransient,
    /// Dedicated 2nd-order Low-Frequency (< 140 Hz) AGC-normalized energy envelope.
    LowFreqEnvelope,
    /// Custom frequency-range beat detector (`beat_range_first..beat_range_last`).
    SpectrumRange,
}

impl Default for BeatMode {
    fn default() -> Self {
        Self::KickTransient
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DspConfig {
    pub fft_size: usize,
    pub bar_count: usize,
    pub min_hz: f32,
    pub max_hz: f32,
    /// 0.0 = pure logarithmic (bass-rich), 1.0 = pure linear frequency spacing.
    pub hz_linear_factor: f32,
    /// Perceptual A-weighting blend factor (0.0..1.0).
    pub a_weight: f32,
    pub gain: f32,
    pub smooth: f32,
    pub mirror: bool,
    /// Trigger source for background zoom & 3D beat bounce.
    pub beat_mode: BeatMode,
    /// Sensitivity multiplier for Kick / LowFreq trigger (0.3..2.5).
    pub kick_sensitivity: f32,
    /// Custom spectrum-range beat detection first bar (0.0..1.0 normalized).
    pub beat_range_first: f32,
    /// Custom spectrum-range beat detection last bar (0.0..1.0 normalized).
    pub beat_range_last: f32,
    /// Decay/damping smoothness for beat & background pulse (0.0..0.96).
    pub beat_smooth: f32,
    /// Adaptive loudness AGC strength (0.0 = off, 1.0 = full track + local auto-leveling).
    /// Prevents -5 LUFS high-energy tracks from saturating and lifts quiet tracks cleanly.
    pub auto_level: f32,
    /// Transient onset beat extraction (0.0 = raw bass level, 1.0 = punchy kick/onset flux above wall-of-sound).
    pub transient_beat: f32,
    /// 3-band visual EQ multipliers (Low / Mid / High).
    pub eq_low: f32,
    pub eq_mid: f32,
    pub eq_high: f32,
}

impl Default for DspConfig {
    fn default() -> Self {
        Self {
            fft_size: 2048,
            bar_count: 64,
            min_hz: 24.0,
            max_hz: 16500.0,
            hz_linear_factor: 0.14,
            a_weight: 0.22,
            gain: 1.45,
            smooth: 0.74,
            mirror: false,
            beat_mode: BeatMode::KickTransient,
            kick_sensitivity: 1.15,
            beat_range_first: 0.0,
            beat_range_last: 0.16,
            beat_smooth: 0.78,
            auto_level: 0.75,
            transient_beat: 0.78,
            eq_low: 1.0,
            eq_mid: 1.0,
            eq_high: 1.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct AudioFrame {
    pub time_sec: f32,
    pub duration_sec: f32,
    pub progress: f32,
    pub spectrum: Vec<f32>,
    pub waveform: Vec<f32>,
    pub stereo_xy: Vec<[f32; 2]>,
    pub beat: f32,
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub vu_left: f32,
    pub vu_right: f32,
    pub beat_accum: f32,
    /// Current effective AGC gain multiplier (for UI telemetry/debugging).
    pub agc_gain: f32,
}

impl Default for AudioFrame {
    fn default() -> Self {
        Self {
            time_sec: 0.0,
            duration_sec: 1.0,
            progress: 0.0,
            spectrum: vec![0.0; 64],
            waveform: vec![0.0; 256],
            stereo_xy: vec![[0.0, 0.0]; 256],
            beat: 0.0,
            bass: 0.0,
            mid: 0.0,
            treble: 0.0,
            vu_left: 0.0,
            vu_right: 0.0,
            beat_accum: 0.0,
            agc_gain: 1.0,
        }
    }
}

/// Deterministic audio spectrum / waveform / beat / VU analyzer with
/// Track+Local Adaptive Loudness AGC, Spectral Contrast Relief, 3-Band Visual EQ,
/// and Onset-Flux Transient Beat Damping (prevents high-energy tracks from jittering).
pub struct AudioAnalyzer {
    fft_size: usize,
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    scratch: Vec<Complex<f32>>,
    prev_spectrum: Vec<f32>,
    prev_beat: f32,
    beat_vel: f32,
    bass_baseline: f32,
    prev_bass_energy: f32,
    prev_bass: f32,
    prev_mid: f32,
    prev_treble: f32,
    prev_vu_l: f32,
    prev_vu_r: f32,
    beat_accum: f32,
    last_time: f32,
}

impl AudioAnalyzer {
    pub fn new(fft_size: usize) -> Self {
        let fft_size = fft_size.next_power_of_two().clamp(512, 8192);
        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(fft_size);
        let window = (0..fft_size)
            .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / (fft_size - 1) as f32).cos()))
            .collect();
        Self {
            fft_size,
            fft,
            window,
            scratch: vec![Complex::new(0.0, 0.0); fft_size],
            prev_spectrum: Vec::new(),
            prev_beat: 0.0,
            beat_vel: 0.0,
            bass_baseline: 0.18,
            prev_bass_energy: 0.0,
            prev_bass: 0.0,
            prev_mid: 0.0,
            prev_treble: 0.0,
            prev_vu_l: 0.0,
            prev_vu_r: 0.0,
            beat_accum: 0.0,
            last_time: -1.0,
        }
    }

    pub fn reset(&mut self) {
        self.prev_spectrum.clear();
        self.prev_beat = 0.0;
        self.beat_vel = 0.0;
        self.bass_baseline = 0.18;
        self.prev_bass_energy = 0.0;
        self.prev_bass = 0.0;
        self.prev_mid = 0.0;
        self.prev_treble = 0.0;
        self.prev_vu_l = 0.0;
        self.prev_vu_r = 0.0;
        self.beat_accum = 0.0;
        self.last_time = -1.0;
    }

    /// Analyze exact audio state at `time_sec` with step `dt`.
    pub fn analyze(
        &mut self,
        track: &AudioTrack,
        time_sec: f32,
        dt: f32,
        cfg: &DspConfig,
    ) -> AudioFrame {
        let desired_fft = cfg.fft_size.next_power_of_two().clamp(512, 8192);
        if desired_fft != self.fft_size {
            *self = Self::new(desired_fft);
        }
        // Reset temporal filters cleanly on backwards seek or large jump.
        if self.last_time >= 0.0
            && (time_sec < self.last_time - 0.1 || (time_sec - self.last_time).abs() > 1.0)
        {
            self.prev_spectrum.clear();
            self.prev_beat = 0.0;
            self.beat_vel = 0.0;
            self.bass_baseline = 0.22;
            self.prev_bass_energy = 0.0;
        }
        self.last_time = time_sec;

        let sr = track.sample_rate.max(1) as f32;
        let center_frame = (time_sec.max(0.0) * sr) as isize;
        let half = (self.fft_size / 2) as isize;
        let total_frames = track.frame_count() as isize;

        // --- 1. Deterministic Adaptive Loudness AGC (Track ReplayGain + Local 1.4s RMS) ---
        // Target reference RMS (~ -14.5 LUFS equivalent) so -5 LUFS loud tracks are tamed
        // and -20 LUFS soft tracks are gently boosted without blowing out quiet intros.
        let target_rms = 0.185f32;
        let track_ref = track.reference_rms.clamp(0.04, 0.90);
        let local_rms = compute_local_rms(track, center_frame, (sr * 1.4) as isize);
        // Blend 65% whole-track reference + 35% local window so quiet intros stay calmer than drops,
        // while ultra-loud drops (-3 LUFS walls) never pin the spectrum to the ceiling.
        let effective_rms = (track_ref * 0.65 + local_rms.max(track_ref * 0.35) * 0.35).max(0.045);
        let raw_agc = (target_rms / effective_rms).clamp(0.32, 2.60);
        let auto_lvl = cfg.auto_level.clamp(0.0, 1.0);
        let agc_gain = 1.0 * (1.0 - auto_lvl) + raw_agc * auto_lvl;

        let mut rms_l_sum = 0.0f32;
        let mut rms_r_sum = 0.0f32;
        let rms_window = 1024usize.min(self.fft_size);

        for i in 0..self.fft_size {
            let idx = center_frame - half + i as isize;
            let (l, r) = if idx >= 0 && idx < total_frames {
                track.sample_at(idx as usize)
            } else {
                (0.0, 0.0)
            };
            let mono = 0.5 * (l + r);
            self.scratch[i] = Complex::new(mono * self.window[i], 0.0);
            if i >= self.fft_size - rms_window {
                rms_l_sum += l * l;
                rms_r_sum += r * r;
            }
        }

        // Waveform & stereo Lissajous traces (256 points centered around current time)
        let trace_len = 256usize;
        let mut waveform = Vec::with_capacity(trace_len);
        let mut stereo_xy = Vec::with_capacity(trace_len);
        let stride = 3isize;
        let wf_scale = (0.65 + 0.35 * agc_gain).clamp(0.45, 1.6);
        for i in 0..trace_len {
            let idx = center_frame - (trace_len as isize * stride) / 2 + i as isize * stride;
            let (l, r) = if idx >= 0 && idx < total_frames {
                track.sample_at(idx as usize)
            } else {
                (0.0, 0.0)
            };
            waveform.push((0.5 * (l + r) * wf_scale).tanh());
            stereo_xy.push([(l * wf_scale).tanh(), (r * wf_scale).tanh()]);
        }

        // --- 2. FFT + Perceptual Tilt + 3-Band Visual EQ + Soft-Knee Compression ---
        self.fft.process(&mut self.scratch);
        let half_bins = self.fft_size / 2;
        let norm = 2.0 / self.fft_size as f32;

        let bar_count = cfg.bar_count.clamp(8, 256);
        let unique_bars = if cfg.mirror {
            (bar_count + 1) / 2
        } else {
            bar_count
        };
        let mut raw_bars = vec![0.0f32; unique_bars];

        let min_hz = cfg.min_hz.clamp(16.0, sr * 0.45);
        let max_hz = cfg.max_hz.clamp(min_hz + 100.0, sr * 0.48);
        let lin_f = cfg.hz_linear_factor.clamp(0.0, 1.0);

        let freq_for = |t: f32| -> f32 {
            let log_hz = min_hz * (max_hz / min_hz).powf(t);
            let lin_hz = min_hz + (max_hz - min_hz) * t;
            log_hz * (1.0 - lin_f) + lin_hz * lin_f
        };

        for b in 0..unique_bars {
            let t0 = b as f32 / unique_bars as f32;
            let t1 = (b + 1) as f32 / unique_bars as f32;
            let f0 = freq_for(t0);
            let f1 = freq_for(t1);
            let bin0 = ((f0 / sr) * self.fft_size as f32).floor() as usize;
            let bin1 = (((f1 / sr) * self.fft_size as f32).ceil() as usize)
                .max(bin0 + 1)
                .min(half_bins);

            let mut peak = 0.0f32;
            let mut sum = 0.0f32;
            let mut cnt = 0.0f32;
            for k in bin0.min(half_bins - 1)..bin1 {
                let mag = self.scratch[k].norm() * norm;
                peak = peak.max(mag);
                sum += mag;
                cnt += 1.0;
            }
            let avg = if cnt > 0.0 { sum / cnt } else { 0.0 };
            let mag = peak * 0.65 + avg * 0.35;

            let center_hz = 0.5 * (f0 + f1);
            let tilt = (center_hz / 280.0).powf(0.48).clamp(0.55, 3.8);
            let a_w = if cfg.a_weight > 0.001 {
                let low_atten = (center_hz / 220.0).clamp(0.28, 1.0);
                1.0 * (1.0 - cfg.a_weight) + low_atten * cfg.a_weight
            } else {
                1.0
            };

            // Smooth 3-band Visual EQ crossover (Low < 220Hz, Mid 220..2600Hz, High > 2600Hz)
            let eq = eval_three_band_eq(center_hz, cfg.eq_low, cfg.eq_mid, cfg.eq_high);

            // Log-compressed amplitude scaled by Adaptive AGC + Soft-Knee tanh limiter
            let lin_scaled = mag * 26.0 * tilt * a_w * eq * cfg.gain * agc_gain;
            let log_val = lin_scaled.ln_1p() / 2.20;
            // Soft-knee saturation prevents hot wall-of-sound tracks from flattening at the top
            let compressed = (log_val * 0.92).tanh() * 1.18;
            raw_bars[b] = compressed.clamp(0.0, 1.25);
        }

        // Spectral floor relief for dense brickwall-limited tracks (keeps melody peaks articulate!)
        if auto_lvl > 0.05 && unique_bars >= 8 {
            let mut sorted = raw_bars.clone();
            sorted.sort_by(|a, b| a.total_cmp(b));
            let floor_p25 = sorted[unique_bars / 4];
            // Only trim when a dense wall-of-sound floor rises above 0.16
            let excess_floor = (floor_p25 - 0.16).max(0.0) * 0.55 * auto_lvl;
            if excess_floor > 0.001 {
                for v in &mut raw_bars {
                    let lifted = (*v - excess_floor).max(0.0) / (1.0 - excess_floor * 0.72).max(0.35);
                    *v = lifted.clamp(0.0, 1.25);
                }
            }
        }

        // Apply optional mirror
        let mut spectrum = vec![0.0f32; bar_count];
        if cfg.mirror {
            let half_n = bar_count / 2;
            for i in 0..bar_count {
                let dist = if i < half_n {
                    half_n - 1 - i
                } else {
                    i - half_n
                };
                spectrum[i] = raw_bars[dist.min(unique_bars - 1)];
            }
        } else {
            spectrum.copy_from_slice(&raw_bars);
        }

        // Gentle 3-tap spatial smoothing
        let copy = spectrum.clone();
        for i in 0..bar_count {
            let l = copy[i.saturating_sub(1)];
            let c = copy[i];
            let r = copy[(i + 1).min(bar_count - 1)];
            spectrum[i] = l * 0.16 + c * 0.68 + r * 0.16;
        }

        // Frame-rate independent temporal smoothing (fast attack, smooth musical release)
        let dt_clamped = dt.clamp(0.001, 0.05);
        let dt_scale = (dt_clamped * 60.0).clamp(0.15, 4.0);
        let smooth = cfg.smooth.clamp(0.0, 0.96).powf(dt_scale);
        if self.prev_spectrum.len() != bar_count {
            self.prev_spectrum = spectrum.clone();
        } else {
            for i in 0..bar_count {
                let target = spectrum[i];
                let prev = self.prev_spectrum[i];
                let next = if target > prev {
                    prev * (smooth * 0.38) + target * (1.0 - smooth * 0.38)
                } else {
                    prev * smooth + target * (1.0 - smooth)
                };
                self.prev_spectrum[i] = next;
                spectrum[i] = next;
            }
        }

        // --- 3. Dedicated Kick (42..120 Hz) / Low-Frequency Beat Engine ---
        // Completely decoupled from mid/high vocals, A-weighting, and visual EQ!
        let sens = cfg.kick_sensitivity.clamp(0.25, 2.8);
        let beat_target = match cfg.beat_mode {
            BeatMode::KickTransient if !track.kick_env_100hz.is_empty() => {
                // O(1) deterministic lookup from 4th-order 42..120 Hz Kick bandpass envelope (10ms/bin)
                let cur_bin = ((time_sec.max(0.0) * 100.0).round() as usize)
                    .min(track.kick_env_100hz.len() - 1);
                // 20ms crisp impact energy (2 bins) vs 550ms local moving Kick baseline (55 bins)
                let fast_k = slice_rms(&track.kick_env_100hz, cur_bin.saturating_sub(1), cur_bin + 1);
                let prev_k = slice_rms(
                    &track.kick_env_100hz,
                    cur_bin.saturating_sub(4),
                    cur_bin.saturating_sub(1).max(1),
                );
                let slow_k = slice_rms(&track.kick_env_100hz, cur_bin.saturating_sub(55), cur_bin + 1);

                // Adaptive contrast over local low-end wall-of-sound + sharp rising edge punch
                let denom = (slow_k + 0.024).max(0.038);
                let ratio = (fast_k - slow_k * 0.90).max(0.0) / denom;
                let rise = (fast_k - prev_k).max(0.0) / denom;

                // Silence/vocal gate: keeps background calm during vocal verses / ambient breaks
                let gate = ((fast_k - 0.016) / 0.042).clamp(0.0, 1.0);
                let kick_tr = gate * (0.55 * ratio + 0.80 * rise);
                let kick_abs = gate * ((fast_k * agc_gain * 3.6 - 0.16).max(0.0)).tanh();

                let tr_mix = cfg.transient_beat.clamp(0.0, 1.0);
                let combined = kick_abs * (1.0 - tr_mix * 0.85) + kick_tr * (tr_mix * 0.98);
                ((combined - 0.10).max(0.0) * 1.15 * sens).tanh().clamp(0.0, 1.0)
            }
            BeatMode::LowFreqEnvelope if !track.low_env_100hz.is_empty() => {
                // Pure low-frequency (< 140 Hz) AGC-normalized energy + optional gentle transient blend
                let cur_bin = ((time_sec.max(0.0) * 100.0).round() as usize)
                    .min(track.low_env_100hz.len() - 1);
                let fast_l = slice_rms(&track.low_env_100hz, cur_bin.saturating_sub(2), cur_bin + 1);
                let slow_l = slice_rms(&track.low_env_100hz, cur_bin.saturating_sub(65), cur_bin + 1);
                let gate = ((fast_l - 0.015) / 0.045).clamp(0.0, 1.0);
                let abs_l = gate * ((fast_l * agc_gain * 3.0 - 0.12).max(0.0) * sens).tanh();
                let flux_l = gate
                    * ((fast_l - slow_l * 0.86).max(0.0) / (slow_l + 0.03).max(0.045) * 1.15 * sens)
                        .tanh();
                let tr_mix = cfg.transient_beat.clamp(0.0, 1.0) * 0.55;
                (abs_l * (1.0 - tr_mix) + flux_l * tr_mix).clamp(0.0, 1.0)
            }
            _ => {
                // Custom normalized spectrum-range energy detector
                let b_first =
                    ((cfg.beat_range_first.clamp(0.0, 0.95)) * unique_bars as f32) as usize;
                let b_last = ((cfg.beat_range_last.clamp(0.05, 1.0)) * unique_bars as f32).ceil()
                    as usize;
                let b_last = b_last.max(b_first + 1).min(unique_bars);
                let bass_now = raw_bars[b_first..b_last].iter().copied().sum::<f32>()
                    / (b_last - b_first) as f32;

                let base_alpha = (1.0 - (-dt_clamped / 0.75).exp()).clamp(0.005, 0.25);
                self.bass_baseline += (bass_now - self.bass_baseline) * base_alpha;

                let above_baseline = (bass_now - self.bass_baseline * 0.88).max(0.0);
                let frame_flux = (bass_now - self.prev_bass_energy).max(0.0);
                self.prev_bass_energy = bass_now;

                let transient_sig = ((above_baseline * 2.25 + frame_flux * 2.60) * sens).tanh();
                let absolute_sig = ((bass_now - 0.16).max(0.0) * 1.40 * sens).tanh();
                let tr_mix = cfg.transient_beat.clamp(0.0, 1.0);
                (absolute_sig * (1.0 - tr_mix * 0.82) + transient_sig * (tr_mix * 0.95))
                    .clamp(0.0, 1.0)
            }
        };

        // Smooth elastic envelope: punchy Kick attack (~20ms) + monotonic exponential release (zero jitter!)
        let release_tau = 0.055 + cfg.beat_smooth.clamp(0.15, 0.96).powi(2) * 0.28;
        let attack_alpha = (1.0 - (-dt_clamped / 0.022).exp()).clamp(0.25, 0.75);
        let release_mul = (-dt_clamped / release_tau).exp();
        let next_beat = if beat_target > self.prev_beat {
            self.prev_beat + (beat_target - self.prev_beat) * attack_alpha
        } else {
            (self.prev_beat * release_mul).max(beat_target)
        };
        self.beat_vel = (next_beat - self.prev_beat) / dt_clamped;
        self.prev_beat = next_beat.clamp(0.0, 1.0);
        let beat = self.prev_beat;

        // 3-band summaries
        let band_avg = |start_frac: f32, end_frac: f32| -> f32 {
            let i0 = (start_frac * unique_bars as f32) as usize;
            let i1 = ((end_frac * unique_bars as f32) as usize)
                .max(i0 + 1)
                .min(unique_bars);
            raw_bars[i0..i1].iter().copied().sum::<f32>() / (i1 - i0) as f32
        };
        let bass = self.prev_bass * 0.72 + band_avg(0.0, 0.18).clamp(0.0, 1.0) * 0.28;
        let mid = self.prev_mid * 0.74 + band_avg(0.18, 0.58).clamp(0.0, 1.0) * 0.26;
        let treble = self.prev_treble * 0.74 + band_avg(0.58, 1.0).clamp(0.0, 1.0) * 0.26;
        self.prev_bass = bass;
        self.prev_mid = mid;
        self.prev_treble = treble;

        // Ballistic VU meter (also gently loudness-compensated so hot -5 LUFS tracks don't pin red needle 100% of time)
        let vu_scale = 2.0 * (0.45 + 0.55 * agc_gain);
        let vu_l_raw = ((rms_l_sum / rms_window as f32).sqrt() * vu_scale).tanh();
        let vu_r_raw = ((rms_r_sum / rms_window as f32).sqrt() * vu_scale).tanh();
        let vu_decay = 0.84f32.powf(dt_scale);
        self.prev_vu_l = if vu_l_raw > self.prev_vu_l {
            self.prev_vu_l * 0.48 + vu_l_raw * 0.52
        } else {
            self.prev_vu_l * vu_decay + vu_l_raw * (1.0 - vu_decay)
        };
        self.prev_vu_r = if vu_r_raw > self.prev_vu_r {
            self.prev_vu_r * 0.48 + vu_r_raw * 0.52
        } else {
            self.prev_vu_r * vu_decay + vu_r_raw * (1.0 - vu_decay)
        };

        self.beat_accum += dt_clamped * (0.4 + beat * 2.4);

        let duration_sec = track.duration_sec.max(0.001);
        AudioFrame {
            time_sec,
            duration_sec,
            progress: (time_sec / duration_sec).clamp(0.0, 1.0),
            spectrum,
            waveform,
            stereo_xy,
            beat,
            bass,
            mid,
            treble,
            vu_left: self.prev_vu_l,
            vu_right: self.prev_vu_r,
            beat_accum: self.beat_accum,
            agc_gain,
        }
    }
}

fn slice_rms(env: &[f32], start: usize, end_excl: usize) -> f32 {
    if env.is_empty() {
        return 0.0;
    }
    let s = start.min(env.len() - 1);
    let e = end_excl.clamp(s + 1, env.len());
    let mut sum_sq = 0.0f32;
    for &v in &env[s..e] {
        sum_sq += v * v;
    }
    (sum_sq / (e - s) as f32).sqrt()
}

/// Deterministic sparse RMS over `[center_frame - window_frames, center_frame]` for local AGC.
fn compute_local_rms(track: &AudioTrack, center_frame: isize, window_frames: isize) -> f32 {
    let total = track.frame_count() as isize;
    if total == 0 || window_frames <= 0 {
        return 0.18;
    }
    let start = (center_frame - window_frames).max(0);
    let end = center_frame.clamp(start + 1, total);
    let step = ((end - start) / 256).max(1);
    let mut sum_sq = 0.0f32;
    let mut cnt = 0usize;
    let mut idx = start;
    while idx < end {
        let (l, r) = track.sample_at(idx as usize);
        let m = 0.5 * (l + r);
        sum_sq += m * m;
        cnt += 1;
        idx += step;
    }
    if cnt == 0 {
        0.18
    } else {
        (sum_sq / cnt as f32).sqrt()
    }
}

/// Smooth logarithmic 3-band visual EQ crossover (Low < 220Hz, Mid ~ 800Hz, High > 2800Hz).
fn eval_three_band_eq(hz: f32, eq_low: f32, eq_mid: f32, eq_high: f32) -> f32 {
    let log_f = hz.max(20.0).ln();
    let lo_c = 220.0f32.ln();
    let hi_c = 2600.0f32.ln();

    let w_low = smoothstep(lo_c + 0.65, lo_c - 0.65, log_f);
    let w_high = smoothstep(hi_c - 0.65, hi_c + 0.65, log_f);
    let w_mid = (1.0 - w_low - w_high).clamp(0.0, 1.0);
    (w_low * eq_low + w_mid * eq_mid + w_high * eq_high).clamp(0.15, 2.5)
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metadata::{ColorPalette, TrackMetadata, generate_demo_cover};
    use std::f32::consts::TAU;

    fn make_sine_track(amp: f32, freq: f32, sec: f32) -> AudioTrack {
        let sr = 48_000u32;
        let n = (sr as f32 * sec) as usize;
        let mut samples = Vec::with_capacity(n * 2);
        for i in 0..n {
            let s = (TAU * freq * (i as f32 / sr as f32)).sin() * amp;
            samples.push(s);
            samples.push(s);
        }
        let reference_rms = AudioTrack::compute_reference_rms(&samples, sr);
        let (kick_env_100hz, low_env_100hz) = AudioTrack::compute_low_band_envelopes(&samples, sr);
        AudioTrack {
            samples,
            sample_rate: sr,
            duration_sec: sec,
            reference_rms,
            kick_env_100hz,
            low_env_100hz,
            source_path: None,
            metadata: TrackMetadata::default(),
            lyrics: Default::default(),
            cover_art: generate_demo_cover(),
            palette: ColorPalette::default(),
        }
    }

    #[test]
    fn kick_detector_ignores_mid_high_vocals() {
        // Pure loud 1.2 kHz vocal/lead tone should NOT shake the background in KickTransient mode!
        let vocal = make_sine_track(0.85, 1200.0, 3.0);
        let cfg = DspConfig {
            beat_mode: BeatMode::KickTransient,
            ..Default::default()
        };
        let mut analyzer = AudioAnalyzer::new(2048);
        let mut peak_beat = 0.0f32;
        for step in 0..120 {
            let t = 0.5 + step as f32 / 60.0;
            peak_beat = peak_beat.max(analyzer.analyze(&vocal, t, 1.0 / 60.0, &cfg).beat);
        }
        assert!(
            peak_beat < 0.02,
            "1.2 kHz vocal/synth should not trigger Kick background bounce: {peak_beat:.4}"
        );
    }

    #[test]
    fn agc_balances_hot_and_quiet_tracks() {
        let hot = make_sine_track(0.95, 110.0, 3.0);
        let quiet = make_sine_track(0.12, 110.0, 3.0);
        let cfg = DspConfig {
            auto_level: 0.9,
            ..Default::default()
        };
        let mut a_hot = AudioAnalyzer::new(2048);
        let mut a_quiet = AudioAnalyzer::new(2048);

        let mut f_hot = AudioFrame::default();
        let mut f_quiet = AudioFrame::default();
        for step in 0..60 {
            let t = 1.0 + step as f32 / 60.0;
            f_hot = a_hot.analyze(&hot, t, 1.0 / 60.0, &cfg);
            f_quiet = a_quiet.analyze(&quiet, t, 1.0 / 60.0, &cfg);
        }
        let max_hot = f_hot.spectrum.iter().copied().fold(0.0f32, f32::max);
        let max_quiet = f_quiet.spectrum.iter().copied().fold(0.0f32, f32::max);
        assert!(f_hot.agc_gain < 0.65, "hot track should attenuate: {}", f_hot.agc_gain);
        assert!(f_quiet.agc_gain > 1.5, "quiet track should boost: {}", f_quiet.agc_gain);
        assert!(
            (max_hot - max_quiet).abs() < 0.35,
            "AGC should bring hot ({max_hot:.3}) and quiet ({max_quiet:.3}) peaks close"
        );
    }

    #[test]
    fn transient_beat_settles_on_steady_wall_of_sound() {
        let wall = make_sine_track(0.92, 65.0, 4.0);
        let cfg = DspConfig {
            auto_level: 0.8,
            transient_beat: 0.85,
            ..Default::default()
        };
        let mut analyzer = AudioAnalyzer::new(2048);
        let mut settled_beat = 0.0;
        for step in 0..180 {
            let t = 0.5 + step as f32 / 60.0;
            settled_beat = analyzer.analyze(&wall, t, 1.0 / 60.0, &cfg).beat;
        }
        assert!(
            settled_beat < 0.35,
            "Steady bass wall should settle smoothly instead of saturating beat: {settled_beat:.3}"
        );
    }
}
