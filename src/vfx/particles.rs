use std::f32::consts::{PI, TAU};

use macroquad::prelude::*;

use crate::player::fsm::SlashDir;

#[derive(Debug, Clone)]
struct Particle {
    pos: Vec2,
    vel: Vec2,
    size: f32,
    life: f32,
    max_life: f32,
    color: Color,
    kind: ParticleKind,
}

#[derive(Debug, Clone, Copy)]
enum ParticleKind {
    Dust,
    Spark,
    Ring,
    SilkStrand {
        angle: f32,
        spin: f32,
        wave_phase: f32,
        curl: f32,
    },
    ImpactSlash {
        angle: f32,
        half_len: f32,
        thickness: f32,
    },
    WhiteFlash,
}

#[derive(Debug, Clone)]
struct DashGhost {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    life: f32,
    max_life: f32,
}

const RIBBON_LEN: usize = 14;

#[derive(Debug, Clone, Copy, Default)]
struct DashRibbon {
    pts: [Vec2; RIBBON_LEN],
    life: [f32; RIBBON_LEN],
    head: usize,
    count: usize,
}

impl DashRibbon {
    fn push(&mut self, pos: Vec2) {
        self.head = (self.head + 1) % RIBBON_LEN;
        self.pts[self.head] = pos;
        self.life[self.head] = 0.16;
        if self.count < RIBBON_LEN {
            self.count += 1;
        }
    }

    fn update(&mut self, dt: f32) {
        for l in &mut self.life {
            if *l > 0.0 {
                *l = (*l - dt).max(0.0);
            }
        }
        let mut alive = 0usize;
        for i in 0..self.count {
            let idx = (self.head + RIBBON_LEN - i) % RIBBON_LEN;
            if self.life[idx] > 0.0 {
                alive = i + 1;
            }
        }
        self.count = alive;
    }

    fn draw(&self) {
        if self.count < 2 {
            return;
        }
        for i in 0..self.count - 1 {
            let i0 = (self.head + RIBBON_LEN - i) % RIBBON_LEN;
            let i1 = (self.head + RIBBON_LEN - (i + 1)) % RIBBON_LEN;
            let a0 = (self.life[i0] / 0.16).clamp(0.0, 1.0);
            let a1 = (self.life[i1] / 0.16).clamp(0.0, 1.0);
            if a0 <= 0.01 || a1 <= 0.01 {
                continue;
            }
            let p0 = self.pts[i0];
            let p1 = self.pts[i1];
            let seg = p0 - p1;
            let len = seg.length();
            if len < 0.5 || len > 160.0 {
                continue;
            }
            let norm = vec2(-seg.y / len, seg.x / len);
            let w0 = 7.5 * a0;
            let w1 = 7.5 * a1;
            let col_outer = Color::new(0.98, 0.34, 0.48, a0 * 0.42);
            let col_core = Color::new(1.0, 0.96, 0.92, a0 * 0.78);
            draw_triangle(p0 + norm * w0, p0 - norm * w0, p1 + norm * w1, col_outer);
            draw_triangle(p0 - norm * w0, p1 - norm * w1, p1 + norm * w1, col_outer);
            draw_line(p0.x, p0.y, p1.x, p1.y, 2.2 * a0 + 0.5, col_core);
        }
    }
}

pub struct ParticleSystem {
    particles: Vec<Particle>,
    ghosts: Vec<DashGhost>,
    ribbon: DashRibbon,
    seed: u32,
}

impl ParticleSystem {
    pub fn new() -> Self {
        Self {
            particles: Vec::with_capacity(384),
            ghosts: Vec::with_capacity(24),
            ribbon: DashRibbon::default(),
            seed: 0xA3C5_9AC3,
        }
    }

    pub fn push_dash_ribbon(&mut self, x: f32, y: f32) {
        self.ribbon.push(vec2(x, y));
    }

    pub fn clear(&mut self) {
        self.particles.clear();
        self.ghosts.clear();
        self.ribbon = DashRibbon::default();
    }

    fn rand01(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }

    fn rand_range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + self.rand01() * (hi - lo)
    }

    pub fn spawn_dust(&mut self, x: f32, y: f32, count: usize, spread_vx: f32) {
        for _ in 0..count {
            let ox = self.rand_range(-8.0, 8.0);
            let vx = self.rand_range(-spread_vx, spread_vx);
            let vy = self.rand_range(-95.0, -20.0);
            let size = self.rand_range(3.5, 7.0);
            let life = self.rand_range(0.22, 0.42);
            self.particles.push(Particle {
                pos: vec2(x + ox, y),
                vel: vec2(vx, vy),
                size,
                life,
                max_life: life,
                color: Color::new(0.82, 0.80, 0.88, 0.55),
                kind: ParticleKind::Dust,
            });
        }
    }

    pub fn spawn_hit_sparks(&mut self, x: f32, y: f32, count: usize, tint: Color) {
        for _ in 0..count {
            let ang = self.rand_range(0.0, TAU);
            let spd = self.rand_range(160.0, 520.0);
            let size = self.rand_range(10.0, 22.0);
            let life = self.rand_range(0.14, 0.28);
            self.particles.push(Particle {
                pos: vec2(x, y),
                vel: vec2(ang.cos() * spd, ang.sin() * spd),
                size,
                life,
                max_life: life,
                color: tint,
                kind: ParticleKind::Spark,
            });
        }
    }

    pub fn spawn_ring(&mut self, x: f32, y: f32, size: f32, color: Color) {
        self.particles.push(Particle {
            pos: vec2(x, y),
            vel: Vec2::ZERO,
            size,
            life: 0.24,
            max_life: 0.24,
            color,
            kind: ParticleKind::Ring,
        });
    }

    pub fn spawn_chitin_burst(&mut self, x: f32, y: f32, is_spore: bool, heavy: bool) {
        let count = if heavy { 14 } else { 8 };
        for i in 0..count {
            let ang = self.rand_range(0.0, TAU);
            let spd = self.rand_range(90.0, if heavy { 340.0 } else { 250.0 });
            let size = self.rand_range(if heavy { 3.5 } else { 2.8 }, if heavy { 7.5 } else { 5.2 });
            let life = self.rand_range(0.24, if is_spore { 0.56 } else { 0.40 });
            let color = if is_spore {
                if i % 2 == 0 {
                    Color::new(0.66, 0.90, 0.42, 0.85)
                } else {
                    Color::new(0.88, 0.78, 0.36, 0.80)
                }
            } else if i % 3 == 0 {
                Color::new(0.32, 0.62, 0.36, 0.90)
            } else {
                Color::new(0.22, 0.26, 0.32, 0.95)
            };
            self.particles.push(Particle {
                pos: vec2(x, y),
                vel: vec2(ang.cos() * spd, ang.sin() * spd - (if is_spore { 40.0 } else { 95.0 })),
                size,
                life,
                max_life: life,
                color,
                kind: if is_spore {
                    ParticleKind::Dust
                } else {
                    ParticleKind::Spark
                },
            });
        }
    }

    pub fn spawn_bind_threads(&mut self, x: f32, y: f32) {
        for _ in 0..3 {
            let ang = self.rand_range(0.0, TAU);
            let dist = self.rand_range(28.0, 48.0);
            let spd = self.rand_range(65.0, 120.0);
            let size = self.rand_range(12.0, 22.0);
            let life = self.rand_range(0.18, 0.30);
            let spin = self.rand_range(-6.0, 6.0);
            let wave_phase = self.rand_range(0.0, TAU);
            let curl = self.rand_range(0.4, 0.9);
            self.particles.push(Particle {
                pos: vec2(x + ang.cos() * dist, y + ang.sin() * dist),
                vel: vec2(-ang.cos() * spd, -ang.sin() * spd),
                size,
                life,
                max_life: life,
                color: Color::new(1.0, 0.98, 0.92, 0.92),
                kind: ParticleKind::SilkStrand {
                    angle: ang + PI * 0.5,
                    spin,
                    wave_phase,
                    curl,
                },
            });
        }
    }

    pub fn spawn_bench_rest_glow(&mut self, x: f32, y: f32) {
        self.spawn_ring(x, y, 18.0, Color::new(1.0, 0.92, 0.68, 0.90));
        for i in 0..8 {
            let ang = self.rand_range(-PI * 0.9, -PI * 0.1);
            let spd = self.rand_range(40.0, 130.0);
            let size = self.rand_range(10.0, 18.0);
            let life = self.rand_range(0.32, 0.58);
            let spin = self.rand_range(-3.5, 3.5);
            let wave_phase = self.rand_range(0.0, TAU);
            let curl = self.rand_range(0.3, 0.7);
            self.particles.push(Particle {
                pos: vec2(x + (i as f32 - 3.5) * 6.0, y + 6.0),
                vel: vec2(ang.cos() * spd * 0.5, ang.sin() * spd),
                size,
                life,
                max_life: life,
                color: Color::new(1.0, 0.95, 0.78, 0.90),
                kind: ParticleKind::SilkStrand {
                    angle: ang,
                    spin,
                    wave_phase,
                    curl,
                },
            });
        }
    }

    pub fn spawn_death_shatter(&mut self, x: f32, y: f32) {
        self.spawn_ring(x, y, 22.0, Color::new(1.0, 0.98, 0.94, 0.95));
        self.particles.push(Particle {
            pos: vec2(x, y),
            vel: Vec2::ZERO,
            size: 28.0,
            life: 0.28,
            max_life: 0.28,
            color: WHITE,
            kind: ParticleKind::WhiteFlash,
        });
        for _ in 0..16 {
            let ang = self.rand_range(0.0, TAU);
            let spd = self.rand_range(120.0, 420.0);
            let size = self.rand_range(8.0, 22.0);
            let life = self.rand_range(0.32, 0.62);
            self.particles.push(Particle {
                pos: vec2(x, y),
                vel: vec2(ang.cos() * spd, ang.sin() * spd - 45.0),
                size,
                life,
                max_life: life,
                color: Color::new(0.98, 0.96, 0.92, 0.95),
                kind: ParticleKind::Spark,
            });
        }
        for _ in 0..12 {
            let ang = self.rand_range(0.0, TAU);
            let spd = self.rand_range(80.0, 280.0);
            let size = self.rand_range(14.0, 28.0);
            let life = self.rand_range(0.36, 0.68);
            let spin = self.rand_range(-5.5, 5.5);
            let wave_phase = self.rand_range(0.0, TAU);
            let curl = self.rand_range(0.45, 0.95);
            self.particles.push(Particle {
                pos: vec2(x, y),
                vel: vec2(ang.cos() * spd, ang.sin() * spd),
                size,
                life,
                max_life: life,
                color: Color::new(1.0, 0.98, 0.94, 0.92),
                kind: ParticleKind::SilkStrand {
                    angle: ang,
                    spin,
                    wave_phase,
                    curl,
                },
            });
        }
    }

    /// Spawns 6 fluttering torn silk strands ripping off along the slash arc tangent.
    pub fn spawn_slash_strands(&mut self, x: f32, y: f32, dir: SlashDir) {
        let base_ang = match dir {
            SlashDir::Right => 0.0,
            SlashDir::Left => PI,
            SlashDir::Up => -PI * 0.5,
            SlashDir::Down => PI * 0.5,
        };
        for i in 0..6 {
            let ang = base_ang + self.rand_range(-0.95, 0.95);
            let spd = self.rand_range(150.0, 320.0);
            let len = self.rand_range(18.0, 34.0);
            let life = self.rand_range(0.24, 0.44);
            let spin = self.rand_range(-4.8, 4.8);
            let wave_phase = self.rand_range(0.0, TAU);
            let curl = self.rand_range(4.0, 9.5);
            let color = if i % 2 == 0 {
                Color::new(1.0, 0.98, 0.95, 0.92)
            } else {
                Color::new(1.0, 0.56, 0.68, 0.85)
            };
            let ox = self.rand_range(-12.0, 12.0);
            let oy = self.rand_range(-12.0, 12.0);
            self.particles.push(Particle {
                pos: vec2(x + ox, y + oy),
                vel: vec2(ang.cos() * spd, ang.sin() * spd),
                size: len,
                life,
                max_life: life,
                color,
                kind: ParticleKind::SilkStrand {
                    angle: ang,
                    spin,
                    wave_phase,
                    curl,
                },
            });
        }
    }

    /// Blinding pure-white impact cross-slash, shockwave ring, directional sparks, and torn silk threads.
    pub fn spawn_white_hit_impact(&mut self, x: f32, y: f32, dir: SlashDir, killed: bool) {
        let base_ang = match dir {
            SlashDir::Right => 0.0,
            SlashDir::Left => PI,
            SlashDir::Up => -PI * 0.5,
            SlashDir::Down => PI * 0.5,
        };
        let tilt = self.rand_range(-0.18, 0.18);
        let main_len = if killed {
            self.rand_range(86.0, 115.0)
        } else {
            self.rand_range(54.0, 78.0)
        };
        let cross_len = self.rand_range(26.0, 42.0);

        // Primary pure-white razor diamond cut
        self.particles.push(Particle {
            pos: vec2(x, y),
            vel: Vec2::ZERO,
            size: main_len,
            life: if killed { 0.22 } else { 0.17 },
            max_life: if killed { 0.22 } else { 0.17 },
            color: WHITE,
            kind: ParticleKind::ImpactSlash {
                angle: base_ang + tilt,
                half_len: main_len,
                thickness: if killed { 15.0 } else { 11.5 },
            },
        });
        // Crisp perpendicular secondary glint
        self.particles.push(Particle {
            pos: vec2(x, y),
            vel: Vec2::ZERO,
            size: cross_len,
            life: 0.14,
            max_life: 0.14,
            color: Color::new(1.0, 0.98, 0.95, 0.95),
            kind: ParticleKind::ImpactSlash {
                angle: base_ang + tilt + PI * 0.5,
                half_len: cross_len,
                thickness: 7.5,
            },
        });
        // Blinding white core burst
        self.particles.push(Particle {
            pos: vec2(x, y),
            vel: Vec2::ZERO,
            size: if killed { 36.0 } else { 26.0 },
            life: 0.13,
            max_life: 0.13,
            color: WHITE,
            kind: ParticleKind::WhiteFlash,
        });
        // Pure-white shockwave ring(s)
        self.spawn_ring(x, y, if killed { 14.0 } else { 10.0 }, WHITE);
        if killed {
            self.spawn_ring(x, y, 26.0, Color::new(1.0, 0.78, 0.84, 0.92));
        }

        // Directional white-hot velocity sparks tearing through the enemy
        let spark_count = if killed { 18 } else { 10 };
        for _ in 0..spark_count {
            let ang = base_ang + self.rand_range(-0.85, 0.85);
            let spd = self.rand_range(260.0, if killed { 720.0 } else { 580.0 });
            let size = self.rand_range(12.0, 26.0);
            let life = self.rand_range(0.15, 0.30);
            let is_white = self.rand01() < 0.72;
            self.particles.push(Particle {
                pos: vec2(x, y),
                vel: vec2(ang.cos() * spd, ang.sin() * spd),
                size,
                life,
                max_life: life,
                color: if is_white {
                    WHITE
                } else {
                    Color::new(1.0, 0.84, 0.65, 1.0)
                },
                kind: ParticleKind::Spark,
            });
        }

        // Floating torn silk strands ripping away from impact
        let strand_count = if killed { 13 } else { 7 };
        for i in 0..strand_count {
            let ang = base_ang + self.rand_range(-1.4, 1.4);
            let spd = self.rand_range(180.0, if killed { 460.0 } else { 360.0 });
            let len = self.rand_range(20.0, 40.0);
            let life = self.rand_range(0.28, 0.56);
            let spin = self.rand_range(-5.5, 5.5);
            let wave_phase = self.rand_range(0.0, TAU);
            let curl = self.rand_range(5.0, 11.5);
            let color = if i % 3 == 0 {
                Color::new(1.0, 0.52, 0.66, 0.92)
            } else {
                Color::new(1.0, 0.99, 0.96, 0.96)
            };
            self.particles.push(Particle {
                pos: vec2(x, y),
                vel: vec2(ang.cos() * spd, ang.sin() * spd),
                size: len,
                life,
                max_life: life,
                color,
                kind: ParticleKind::SilkStrand {
                    angle: ang,
                    spin,
                    wave_phase,
                    curl,
                },
            });
        }
    }

    /// Crisp horizontal white impact cut + upward sparks + torn silk strands for pogos.
    pub fn spawn_pogo_white_hit(&mut self, x: f32, y: f32, is_spike: bool) {
        let tint = if is_spike {
            Color::new(0.95, 0.98, 1.0, 1.0)
        } else {
            Color::new(1.0, 0.86, 0.55, 1.0)
        };
        let horiz_len = self.rand_range(52.0, 72.0);
        let horiz_ang = self.rand_range(-0.12, 0.12);
        self.particles.push(Particle {
            pos: vec2(x, y),
            vel: Vec2::ZERO,
            size: horiz_len,
            life: 0.16,
            max_life: 0.16,
            color: WHITE,
            kind: ParticleKind::ImpactSlash {
                angle: horiz_ang,
                half_len: horiz_len,
                thickness: 10.5,
            },
        });
        self.particles.push(Particle {
            pos: vec2(x, y),
            vel: Vec2::ZERO,
            size: 24.0,
            life: 0.12,
            max_life: 0.12,
            color: WHITE,
            kind: ParticleKind::WhiteFlash,
        });
        self.spawn_ring(x, y, 10.0, tint);

        for _ in 0..10 {
            let ang = -PI * 0.5 + self.rand_range(-1.25, 1.25);
            let spd = self.rand_range(220.0, 520.0);
            let size = self.rand_range(11.0, 22.0);
            let life = self.rand_range(0.14, 0.28);
            self.particles.push(Particle {
                pos: vec2(x, y),
                vel: vec2(ang.cos() * spd, ang.sin() * spd),
                size,
                life,
                max_life: life,
                color: tint,
                kind: ParticleKind::Spark,
            });
        }
        for i in 0..5 {
            let ang = -PI * 0.5 + self.rand_range(-1.45, 1.45);
            let spd = self.rand_range(160.0, 310.0);
            let len = self.rand_range(18.0, 32.0);
            let life = self.rand_range(0.24, 0.48);
            let spin = self.rand_range(-5.0, 5.0);
            let wave_phase = self.rand_range(0.0, TAU);
            let curl = self.rand_range(4.5, 9.5);
            let color = if i % 2 == 0 { WHITE } else { tint };
            self.particles.push(Particle {
                pos: vec2(x, y),
                vel: vec2(ang.cos() * spd, ang.sin() * spd),
                size: len,
                life,
                max_life: life,
                color,
                kind: ParticleKind::SilkStrand {
                    angle: ang,
                    spin,
                    wave_phase,
                    curl,
                },
            });
        }
    }

    pub fn spawn_water_splash(&mut self, x: f32, y: f32, count: usize) {
        for _ in 0..count {
            let ox = self.rand_range(-10.0, 10.0);
            let vx = self.rand_range(-165.0, 165.0);
            let vy = self.rand_range(-270.0, -75.0);
            let size = self.rand_range(2.8, 5.8);
            let life = self.rand_range(0.26, 0.50);
            self.particles.push(Particle {
                pos: vec2(x + ox, y),
                vel: vec2(vx, vy),
                size,
                life,
                max_life: life,
                color: Color::new(0.68, 0.96, 0.94, 0.85),
                kind: ParticleKind::Dust,
            });
        }
        self.spawn_ring(x, y, 8.0, Color::new(0.76, 0.98, 0.96, 0.72));
    }

    pub fn spawn_dash_ghost(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.ghosts.push(DashGhost {
            x,
            y,
            w,
            h,
            life: 0.18,
            max_life: 0.18,
        });
    }

    pub fn update(&mut self, dt: f32) {
        for p in &mut self.particles {
            p.life -= dt;
            p.pos += p.vel * dt;
            match &mut p.kind {
                ParticleKind::Dust => {
                    p.vel *= (1.0 - 5.5 * dt).max(0.0);
                    p.size += dt * 7.0;
                }
                ParticleKind::Spark => {
                    p.vel *= (1.0 - 4.0 * dt).max(0.0);
                }
                ParticleKind::Ring => {
                    p.size += dt * 210.0;
                }
                ParticleKind::SilkStrand {
                    angle,
                    spin,
                    wave_phase,
                    ..
                } => {
                    p.vel *= (1.0 - 6.2 * dt).max(0.0);
                    p.vel.y += 28.0 * dt;
                    *angle += *spin * dt;
                    *wave_phase += dt * 14.0;
                }
                ParticleKind::ImpactSlash { .. } => {}
                ParticleKind::WhiteFlash => {}
            }
        }
        self.particles.retain(|p| p.life > 0.0);

        for g in &mut self.ghosts {
            g.life -= dt;
        }
        self.ghosts.retain(|g| g.life > 0.0);
        self.ribbon.update(dt);
    }

    pub fn draw_ghosts(&self) {
        self.ribbon.draw();
        for g in &self.ghosts {
            let a = (g.life / g.max_life).clamp(0.0, 1.0) * 0.38;
            let cx = g.x + g.w * 0.5;
            let top = vec2(cx, g.y + 4.0);
            let bl = vec2(g.x - 4.0, g.y + g.h - 4.0);
            let br = vec2(g.x + g.w + 4.0, g.y + g.h - 4.0);
            draw_triangle(top, bl, br, Color::new(0.92, 0.25, 0.38, a));
            draw_circle(cx, g.y + 8.0, 8.0, Color::new(0.98, 0.95, 0.92, a * 0.85));
        }
    }

    pub fn draw_particles(&self) {
        for p in &self.particles {
            let t = (p.life / p.max_life).clamp(0.0, 1.0);
            let mut col = p.color;
            col.a *= t;

            match p.kind {
                ParticleKind::Dust => {
                    draw_circle(p.pos.x, p.pos.y, p.size, col);
                }
                ParticleKind::Spark => {
                    let dir = p.vel.normalize_or_zero();
                    let tail = p.pos - dir * (p.size * t);
                    draw_line(tail.x, tail.y, p.pos.x, p.pos.y, 2.4 * t + 0.6, col);
                }
                ParticleKind::Ring => {
                    draw_circle_lines(p.pos.x, p.pos.y, p.size, 3.0 * t + 1.0, col);
                }
                ParticleKind::SilkStrand {
                    angle,
                    wave_phase,
                    curl,
                    ..
                } => {
                    let dir = vec2(angle.cos(), angle.sin());
                    let perp = vec2(-dir.y, dir.x);
                    let len = p.size * (0.55 + 0.45 * t);
                    let w1 = wave_phase.sin() * curl * (0.4 + 0.6 * (1.0 - t));
                    let w2 = (wave_phase + 1.6).cos() * curl * 1.15 * (0.4 + 0.6 * (1.0 - t));
                    let p0 = p.pos - dir * (len * 0.5);
                    let p1 = p.pos + perp * w1;
                    let p2 = p.pos + dir * (len * 0.5) + perp * w2;
                    let tail_col = Color::new(col.r, col.g, col.b, col.a * 0.55);
                    draw_line(p0.x, p0.y, p1.x, p1.y, 2.1 * t + 0.45, col);
                    draw_line(p1.x, p1.y, p2.x, p2.y, 1.3 * t + 0.3, tail_col);
                }
                ParticleKind::ImpactSlash {
                    angle,
                    half_len,
                    thickness,
                } => {
                    let expand = 1.0 + (1.0 - t) * 0.38;
                    let len = half_len * expand;
                    let thick = thickness * t * t;
                    let dir = vec2(angle.cos(), angle.sin());
                    let perp = vec2(-dir.y, dir.x);
                    let tip_a = p.pos + dir * len;
                    let tip_b = p.pos - dir * len;
                    let side_a = p.pos + perp * thick;
                    let side_b = p.pos - perp * thick;
                    let c = Color::new(p.color.r, p.color.g, p.color.b, (t * 1.25).clamp(0.0, 1.0));
                    draw_triangle(tip_a, side_a, side_b, c);
                    draw_triangle(tip_b, side_b, side_a, c);
                }
                ParticleKind::WhiteFlash => {
                    let r = p.size * (0.45 + 0.55 * t);
                    let c = Color::new(1.0, 1.0, 1.0, (t * t).clamp(0.0, 1.0));
                    draw_circle(p.pos.x, p.pos.y, r, c);
                    let ray = r * 2.1;
                    draw_line(p.pos.x - ray, p.pos.y, p.pos.x + ray, p.pos.y, 2.5 * t + 0.5, c);
                    draw_line(p.pos.x, p.pos.y - ray, p.pos.x, p.pos.y + ray, 2.5 * t + 0.5, c);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slash_strands_and_white_hit_spawn_and_decay_cleanly() {
        let mut ps = ParticleSystem::new();
        ps.spawn_slash_strands(100.0, 100.0, SlashDir::Right);
        assert_eq!(ps.particles.len(), 6);

        ps.spawn_white_hit_impact(120.0, 100.0, SlashDir::Right, true);
        assert!(ps.particles.len() > 35, "expected rich kill impact burst");

        ps.spawn_pogo_white_hit(120.0, 140.0, false);
        assert!(ps.particles.len() > 50);

        // Advance 1.0s at 60Hz -> every VFX particle must decay cleanly to 0
        for _ in 0..60 {
            ps.update(1.0 / 60.0);
        }
        assert_eq!(ps.particles.len(), 0, "expected all particles expired");
    }

    #[test]
    fn dash_ribbon_records_and_decays_without_heap_growth() {
        let mut ps = ParticleSystem::new();
        for i in 0..20 {
            ps.push_dash_ribbon(i as f32 * 8.0, 100.0);
        }
        assert_eq!(ps.ribbon.count, RIBBON_LEN);
        for _ in 0..20 {
            ps.update(1.0 / 60.0);
        }
        assert_eq!(ps.ribbon.count, 0, "expected dash ribbon to fade cleanly");
    }
}
