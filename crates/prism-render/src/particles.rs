use crate::primitives::PrimitiveInstance;
use prism_audio::AudioFrame;
use prism_scene::ParticlesConfig;

#[derive(Clone, Copy)]
struct Particle {
    x: f32,
    y: f32,
    z: f32,
    vx: f32,
    vy: f32,
    vz: f32,
    age: f32,
    life: f32,
    size_mul: f32,
    color_t: f32,
}

/// Deterministic 2D/3D particle system with Vortex force field & beat speed boost.
pub struct ParticleSystem {
    particles: Vec<Particle>,
    rng: u64,
}

impl ParticleSystem {
    pub fn new() -> Self {
        Self {
            particles: Vec::new(),
            rng: 0x9e37_79b9_7f4a_7c15,
        }
    }

    pub fn reset(&mut self) {
        self.particles.clear();
        self.rng = 0x9e37_79b9_7f4a_7c15;
    }

    fn next_f32(&mut self) -> f32 {
        // xorshift64*
        self.rng ^= self.rng >> 12;
        self.rng ^= self.rng << 25;
        self.rng ^= self.rng >> 27;
        let v = self.rng.wrapping_mul(0x2545_f491_4f6c_dd1d);
        ((v >> 40) as f32) / ((1u32 << 24) as f32)
    }

    fn spawn(&mut self, cfg: &ParticlesConfig, prewarm: bool) -> Particle {
        let is_3d = cfg.depth_3d > 0.05;
        let depth = cfg.depth_3d.max(1.0);
        let x = (self.next_f32() * 2.0 - 1.0) * 1.45;
        let y = (self.next_f32() * 2.0 - 1.0) * 1.05;
        let z = if is_3d {
            if prewarm {
                0.25 + self.next_f32() * depth
            } else {
                depth * (0.75 + 0.25 * self.next_f32())
            }
        } else {
            1.0
        };

        let ang = self.next_f32() * std::f32::consts::TAU;
        let drift = 0.04 + 0.14 * self.next_f32();
        let vx = ang.cos() * drift;
        let vy = ang.sin() * drift - 0.04;
        let vz = if is_3d { -(0.22 + 0.38 * self.next_f32()) } else { 0.0 };

        let life = 3.5 + self.next_f32() * 5.5;
        let age = if prewarm { self.next_f32() * life } else { 0.0 };
        Particle {
            x,
            y,
            z,
            vx,
            vy,
            vz,
            age,
            life,
            size_mul: 0.45 + 1.15 * self.next_f32(),
            color_t: self.next_f32(),
        }
    }

    pub fn update_and_emit(
        &mut self,
        cfg: &ParticlesConfig,
        audio: &AudioFrame,
        dt: f32,
        width: f32,
        height: f32,
        out: &mut Vec<PrimitiveInstance>,
    ) {
        if !cfg.enabled || cfg.count == 0 {
            return;
        }
        let target = cfg.count.clamp(1, 600);
        if self.particles.len() < target {
            let prewarm = self.particles.is_empty();
            while self.particles.len() < target {
                let p = self.spawn(cfg, prewarm);
                self.particles.push(p);
            }
        } else if self.particles.len() > target {
            self.particles.truncate(target);
        }

        let dt = dt.clamp(0.001, 0.05);
        let speed_mul = cfg.speed * (1.0 + audio.beat * cfg.beat_boost * 2.2);
        let is_3d = cfg.depth_3d > 0.05;
        let aspect = width / height.max(1.0);
        let base_px = height * 0.0068 * cfg.size;

        for i in 0..self.particles.len() {
            let mut p = self.particles[i];
            p.age += dt;

            // Optional rotational vortex force field around screen center
            if cfg.vortex.abs() > 0.001 {
                let r2 = p.x * p.x + p.y * p.y + 0.08;
                let tx = -p.y / r2.sqrt();
                let ty = p.x / r2.sqrt();
                p.vx += tx * cfg.vortex * dt * 0.45;
                p.vy += ty * cfg.vortex * dt * 0.45;
                p.vx *= 0.992;
                p.vy *= 0.992;
            }

            let prev_x = p.x;
            let prev_y = p.y;
            let prev_z = p.z;

            p.x += p.vx * speed_mul * dt;
            p.y += p.vy * speed_mul * dt;
            if is_3d {
                p.z += p.vz * speed_mul * dt;
            }

            let out_of_bounds = p.age >= p.life
                || p.z <= 0.16
                || p.x.abs() > 2.2
                || p.y.abs() > 1.8;
            if out_of_bounds {
                p = self.spawn(cfg, false);
                self.particles[i] = p;
                continue;
            }
            self.particles[i] = p;

            // Project 3D/2D coordinates to pixels
            let inv_z = if is_3d { 1.35 / p.z.max(0.18) } else { 1.0 };
            let sx = (p.x * inv_z / aspect * 0.5 + 0.5) * width;
            let sy = (0.5 - p.y * inv_z * 0.5) * height;
            if sx < -40.0 || sx > width + 40.0 || sy < -40.0 || sy > height + 40.0 {
                continue;
            }

            // Fade in & fade out over lifetime
            let life_t = (p.age / p.life).clamp(0.0, 1.0);
            let fade = (life_t / 0.18).min(1.0) * ((1.0 - life_t) / 0.28).min(1.0);
            let depth_fade = if is_3d {
                (1.0 - (p.z / (cfg.depth_3d + 0.4)).clamp(0.0, 1.0)).powf(0.6)
            } else {
                1.0
            };
            let alpha = (fade * depth_fade * cfg.opacity).clamp(0.0, 1.0);
            if alpha < 0.01 {
                continue;
            }

            let radius = (base_px * p.size_mul * inv_z.clamp(0.35, 2.8)).clamp(1.2, 26.0);
            let col = lerp_rgb(cfg.color_from, cfg.color_to, p.color_t);
            let col4 = [col[0], col[1], col[2], alpha];
            let col_outer = [col[0] * 0.7, col[1] * 0.85, col[2] * 1.1, alpha * 0.7];

            // Optional velocity trail stretch
            if cfg.trail > 0.04 {
                let prev_inv_z = if is_3d { 1.35 / prev_z.max(0.18) } else { 1.0 };
                let px = (prev_x * prev_inv_z / aspect * 0.5 + 0.5) * width;
                let py = (0.5 - prev_y * prev_inv_z * 0.5) * height;
                let dx = sx - px;
                let dy = sy - py;
                let vel_len = (dx * dx + dy * dy).sqrt();
                if vel_len > 0.6 {
                    let stretch = (vel_len * (1.8 + cfg.trail * 5.5)).min(radius * 7.0);
                    let ang = dy.atan2(dx);
                    out.push(PrimitiveInstance {
                        p0: [sx, sy],
                        p1: [radius + stretch * 0.5, radius * 0.82],
                        params: [2.0, ang, 0.0, 0.75],
                        color_a: col4,
                        color_b: col_outer,
                    });
                    continue;
                }
            }

            out.push(PrimitiveInstance {
                p0: [sx, sy],
                p1: [radius, radius],
                params: [2.0, 0.0, 0.0, 0.85],
                color_a: col4,
                color_b: col_outer,
            });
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
