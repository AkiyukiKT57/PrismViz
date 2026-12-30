use crate::AudioTrack;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Lock-free real-time stereo audio player backed by `cpal`.
pub struct AudioPlayer {
    _stream: Option<cpal::Stream>,
    playing: Arc<AtomicBool>,
    frame_pos: Arc<AtomicU64>,
    volume_bits: Arc<AtomicU64>,
    sample_rate: u32,
    total_frames: usize,
}

impl AudioPlayer {
    pub fn new(track: Arc<AudioTrack>) -> Self {
        let playing = Arc::new(AtomicBool::new(false));
        let frame_pos = Arc::new(AtomicU64::new(0));
        let volume_bits = Arc::new(AtomicU64::new(0.85f32.to_bits() as u64));
        let sample_rate = track.sample_rate.max(1);
        let total_frames = track.frame_count();

        let stream = Self::build_stream(
            Arc::clone(&track),
            Arc::clone(&playing),
            Arc::clone(&frame_pos),
            Arc::clone(&volume_bits),
        );

        Self {
            _stream: stream,
            playing,
            frame_pos,
            volume_bits,
            sample_rate,
            total_frames,
        }
    }

    fn build_stream(
        track: Arc<AudioTrack>,
        playing: Arc<AtomicBool>,
        frame_pos: Arc<AtomicU64>,
        volume_bits: Arc<AtomicU64>,
    ) -> Option<cpal::Stream> {
        let host = cpal::default_host();
        let device = host.default_output_device()?;
        let supported = device.default_output_config().ok()?;
        let out_sr = supported.sample_rate().0 as f64;
        let out_ch = supported.channels() as usize;
        let in_sr = track.sample_rate.max(1) as f64;
        let ratio = in_sr / out_sr;
        let total = track.frame_count();

        let mut frac_pos = 0.0f64;
        let mut last_atomic = 0u64;

        let stream = device
            .build_output_stream(
                &supported.into(),
                move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    if !playing.load(Ordering::Relaxed) || total == 0 {
                        data.fill(0.0);
                        return;
                    }
                    let cur_atomic = frame_pos.load(Ordering::Relaxed);
                    if cur_atomic != last_atomic {
                        frac_pos = cur_atomic as f64;
                    }
                    let vol = f32::from_bits(volume_bits.load(Ordering::Relaxed) as u32);
                    for frame in data.chunks_mut(out_ch.max(1)) {
                        let idx = frac_pos as usize;
                        if idx >= total {
                            frac_pos = 0.0;
                        }
                        let i0 = (frac_pos as usize).min(total - 1);
                        let i1 = (i0 + 1).min(total - 1);
                        let frac = (frac_pos - i0 as f64) as f32;
                        let (l0, r0) = track.sample_at(i0);
                        let (l1, r1) = track.sample_at(i1);
                        let l = (l0 + (l1 - l0) * frac) * vol;
                        let r = (r0 + (r1 - r0) * frac) * vol;
                        if frame.len() >= 2 {
                            frame[0] = l;
                            frame[1] = r;
                            for extra in &mut frame[2..] {
                                *extra = 0.0;
                            }
                        } else if !frame.is_empty() {
                            frame[0] = 0.5 * (l + r);
                        }
                        frac_pos += ratio;
                    }
                    last_atomic = frac_pos as u64;
                    frame_pos.store(last_atomic, Ordering::Relaxed);
                },
                |err| tracing::warn!("Audio playback error: {err}"),
                None,
            )
            .ok()?;

        let _ = stream.play();
        Some(stream)
    }

    pub fn is_playing(&self) -> bool {
        self.playing.load(Ordering::Relaxed)
    }

    pub fn set_playing(&self, play: bool) {
        self.playing.store(play, Ordering::Relaxed);
    }

    pub fn toggle(&self) {
        let cur = self.is_playing();
        self.set_playing(!cur);
    }

    pub fn position_sec(&self) -> f32 {
        self.frame_pos.load(Ordering::Relaxed) as f32 / self.sample_rate as f32
    }

    pub fn seek_sec(&self, sec: f32) {
        let target = ((sec.max(0.0) * self.sample_rate as f32) as usize).min(self.total_frames);
        self.frame_pos.store(target as u64, Ordering::Relaxed);
    }

    pub fn set_volume(&self, vol: f32) {
        self.volume_bits
            .store(vol.clamp(0.0, 1.5).to_bits() as u64, Ordering::Relaxed);
    }
}
