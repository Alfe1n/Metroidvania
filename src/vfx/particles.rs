use macroquad::prelude::*;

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

pub struct ParticleSystem {
    particles: Vec<Particle>,
    ghosts: Vec<DashGhost>,
    seed: u32,
}

impl ParticleSystem {
    pub fn new() -> Self {
        Self {
            particles: Vec::with_capacity(256),
            ghosts: Vec::with_capacity(24),
            seed: 0xA3C5_9AC3,
        }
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
            let ang = self.rand_range(0.0, std::f32::consts::TAU);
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
            match p.kind {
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
            }
        }
        self.particles.retain(|p| p.life > 0.0);

        for g in &mut self.ghosts {
            g.life -= dt;
        }
        self.ghosts.retain(|g| g.life > 0.0);
    }

    pub fn draw_ghosts(&self) {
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
            }
        }
    }
}
