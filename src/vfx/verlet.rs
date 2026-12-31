use macroquad::prelude::*;

#[derive(Debug, Clone)]
pub struct VerletNode {
    pub pos: Vec2,
    pub prev: Vec2,
}

#[derive(Debug, Clone)]
pub struct VerletCape {
    pub nodes: Vec<VerletNode>,
    pub seg_len: f32,
    time: f32,
}

impl VerletCape {
    pub fn new(anchor: Vec2, count: usize, seg_len: f32) -> Self {
        let mut nodes = Vec::with_capacity(count);
        for i in 0..count {
            let p = anchor + vec2(-(i as f32) * seg_len * 0.45, i as f32 * seg_len * 0.85);
            nodes.push(VerletNode { pos: p, prev: p });
        }
        Self {
            nodes,
            seg_len,
            time: 0.0,
        }
    }

    pub fn reset(&mut self, anchor: Vec2, facing: i8) {
        let back = -(facing as f32);
        for (i, n) in self.nodes.iter_mut().enumerate() {
            let p = anchor + vec2(back * i as f32 * self.seg_len * 0.5, i as f32 * self.seg_len * 0.7);
            n.pos = p;
            n.prev = p;
        }
    }

    pub fn impulse(&mut self, delta_v: Vec2) {
        let denom = (self.nodes.len() - 1).max(1) as f32;
        for (i, n) in self.nodes.iter_mut().enumerate().skip(1) {
            let weight = i as f32 / denom;
            n.prev -= delta_v * 0.012 * weight;
        }
    }

    pub fn update(&mut self, dt: f32, anchor: Vec2, player_vel: Vec2, facing: i8) {
        if self.nodes.is_empty() {
            return;
        }
        self.time += dt;
        let clamped_dt = dt.clamp(0.0, 0.025);
        let dt_sq = clamped_dt * clamped_dt;

        let back_dir = -(facing as f32);
        // Pin root node to player's neck/shoulder
        self.nodes[0].pos = anchor;
        self.nodes[0].prev = anchor;

        for (i, node) in self.nodes.iter_mut().enumerate().skip(1) {
            let vel = (node.pos - node.prev) * 0.88;
            node.prev = node.pos;

            let wind_wave = (self.time * 9.5 + i as f32 * 0.9).sin() * 240.0;
            let accel = vec2(
                back_dir * 420.0 - player_vel.x * 2.1 + wind_wave,
                920.0 - player_vel.y * 0.65,
            );
            node.pos += vel + accel * dt_sq;
        }

        // Distance constraint relaxation (4 iterations)
        for _ in 0..4 {
            self.nodes[0].pos = anchor;
            for i in 0..self.nodes.len() - 1 {
                let a = self.nodes[i].pos;
                let b = self.nodes[i + 1].pos;
                let delta = b - a;
                let dist = delta.length().max(0.0001);
                let diff = (dist - self.seg_len) / dist;

                if i == 0 {
                    self.nodes[i + 1].pos -= delta * diff;
                } else {
                    self.nodes[i].pos += delta * (diff * 0.4);
                    self.nodes[i + 1].pos -= delta * (diff * 0.6);
                }
            }
        }
    }

    pub fn draw(&self, show_debug: bool) {
        if self.nodes.len() < 2 {
            return;
        }

        let count = self.nodes.len();
        let mut left_pts = Vec::with_capacity(count);
        let mut right_pts = Vec::with_capacity(count);

        for i in 0..count {
            let tangent = if i == 0 {
                (self.nodes[1].pos - self.nodes[0].pos).normalize_or_zero()
            } else if i == count - 1 {
                (self.nodes[i].pos - self.nodes[i - 1].pos).normalize_or_zero()
            } else {
                (self.nodes[i + 1].pos - self.nodes[i - 1].pos).normalize_or_zero()
            };
            let normal = vec2(-tangent.y, tangent.x);
            let t = i as f32 / (count - 1) as f32;
            let half_w = 6.5 * (1.0 - t * 0.72) + 1.1;
            left_pts.push(self.nodes[i].pos + normal * half_w);
            right_pts.push(self.nodes[i].pos - normal * half_w);
        }

        // Smooth tapered silk ribbon
        for i in 0..count - 1 {
            let t = i as f32 / (count - 1) as f32;
            let col = Color::new(
                0.86 - t * 0.24,
                0.15 + t * 0.05,
                0.28 + t * 0.06,
                0.96 - t * 0.12,
            );
            draw_triangle(left_pts[i], right_pts[i], left_pts[i + 1], col);
            draw_triangle(right_pts[i], right_pts[i + 1], left_pts[i + 1], col);
            // Bright edge highlight for crisp read against dark stone
            draw_line(
                left_pts[i].x,
                left_pts[i].y,
                left_pts[i + 1].x,
                left_pts[i + 1].y,
                1.4,
                Color::new(1.0, 0.45, 0.56, 0.75 * (1.0 - t * 0.5)),
            );
        }

        if show_debug {
            for i in 0..count - 1 {
                draw_line(
                    self.nodes[i].pos.x,
                    self.nodes[i].pos.y,
                    self.nodes[i + 1].pos.x,
                    self.nodes[i + 1].pos.y,
                    1.2,
                    YELLOW,
                );
                draw_circle(self.nodes[i].pos.x, self.nodes[i].pos.y, 2.5, ORANGE);
            }
            if let Some(last) = self.nodes.last() {
                draw_circle(last.pos.x, last.pos.y, 2.5, ORANGE);
            }
        }
    }
}
