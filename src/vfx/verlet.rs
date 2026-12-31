use macroquad::prelude::*;

pub const CAPE_NODES: usize = 9;
pub const TAIL_NODES: usize = 6;

#[derive(Debug, Clone, Copy, Default)]
pub struct VerletNode {
    pub pos: Vec2,
    pub prev: Vec2,
}

#[derive(Debug, Clone)]
pub struct VerletCape {
    pub nodes: [VerletNode; CAPE_NODES],
    pub tail: [VerletNode; TAIL_NODES],
    pub seg_len: f32,
    pub tail_seg_len: f32,
    time: f32,
    prev_facing: i8,
    prev_vx: f32,
    billow_t: f32,
}

impl VerletCape {
    pub fn new(anchor: Vec2, _count: usize, seg_len: f32) -> Self {
        let mut nodes = [VerletNode::default(); CAPE_NODES];
        for (i, n) in nodes.iter_mut().enumerate() {
            let p = anchor + vec2(-(i as f32) * seg_len * 0.42, i as f32 * seg_len * 0.85);
            *n = VerletNode { pos: p, prev: p };
        }
        let tail_seg_len = seg_len * 0.92;
        let tail_anchor = nodes[1].pos;
        let mut tail = [VerletNode::default(); TAIL_NODES];
        for (i, n) in tail.iter_mut().enumerate() {
            let p = tail_anchor + vec2(-(i as f32) * tail_seg_len * 0.65, i as f32 * tail_seg_len * 0.55);
            *n = VerletNode { pos: p, prev: p };
        }
        Self {
            nodes,
            tail,
            seg_len,
            tail_seg_len,
            time: 0.0,
            prev_facing: 1,
            prev_vx: 0.0,
            billow_t: 0.0,
        }
    }

    pub fn reset(&mut self, anchor: Vec2, facing: i8) {
        let back = -(facing as f32);
        for (i, n) in self.nodes.iter_mut().enumerate() {
            let p = anchor + vec2(back * i as f32 * self.seg_len * 0.45, i as f32 * self.seg_len * 0.75);
            n.pos = p;
            n.prev = p;
        }
        let tail_anchor = self.nodes[1].pos;
        for (i, n) in self.tail.iter_mut().enumerate() {
            let p = tail_anchor + vec2(back * i as f32 * self.tail_seg_len * 0.68, i as f32 * self.tail_seg_len * 0.50);
            n.pos = p;
            n.prev = p;
        }
        self.prev_facing = facing;
        self.prev_vx = 0.0;
        self.billow_t = 0.0;
    }

    pub fn impulse(&mut self, delta_v: Vec2) {
        if !delta_v.is_finite() {
            return;
        }
        let denom = (CAPE_NODES - 1).max(1) as f32;
        for (i, n) in self.nodes.iter_mut().enumerate().skip(1) {
            let weight = i as f32 / denom;
            n.prev -= delta_v * 0.011 * weight;
        }
        let t_denom = (TAIL_NODES - 1).max(1) as f32;
        for (i, n) in self.tail.iter_mut().enumerate().skip(1) {
            let weight = i as f32 / t_denom;
            n.prev -= delta_v * 0.013 * weight;
        }
    }

    /// Fixed-timestep 120Hz Verlet cloth & secondary silk scarf tail simulation.
    /// Zero heap allocations; guarded against NaN and tab-idle dt spikes.
    pub fn step_fixed(
        &mut self,
        dt: f32,
        anchor: Vec2,
        player_vel: Vec2,
        facing: i8,
        feet_y: f32,
        grounded: bool,
    ) {
        if !dt.is_finite() || dt <= 0.0 || !anchor.is_finite() || !player_vel.is_finite() {
            return;
        }
        let clamped_dt = dt.clamp(0.0, 0.012);
        let dt_sq = clamped_dt * clamped_dt;
        self.time += clamped_dt;

        // Recover any corrupted node cleanly
        for n in &mut self.nodes {
            if !n.pos.is_finite() || !n.prev.is_finite() {
                n.pos = anchor;
                n.prev = anchor;
            }
        }
        for n in &mut self.tail {
            if !n.pos.is_finite() || !n.prev.is_finite() {
                n.pos = anchor;
                n.prev = anchor;
            }
        }

        // Inertial whip on sudden facing flip or sharp turnaround
        let dvx = player_vel.x - self.prev_vx;
        if facing != self.prev_facing || dvx.abs() > 180.0 {
            let whip_x = -dvx.clamp(-650.0, 650.0) * 0.85;
            self.impulse(vec2(whip_x, -28.0));
        }
        self.prev_facing = facing;
        self.prev_vx = player_vel.x;

        let back_dir = -(facing as f32);
        let speed = player_vel.length();
        let is_idle = speed < 40.0;
        let target_billow = if player_vel.y > 80.0 {
            ((player_vel.y - 80.0) / 480.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.billow_t += (target_billow - self.billow_t) * (clamped_dt * 10.0).clamp(0.0, 1.0);

        // Pin primary cloak root
        self.nodes[0].pos = anchor;
        self.nodes[0].prev = anchor;

        let floor_limit = feet_y + 1.5;
        for (i, node) in self.nodes.iter_mut().enumerate().skip(1) {
            let frac = i as f32 / (CAPE_NODES - 1) as f32;
            let damping = if is_idle { 0.84 } else { 0.89 };
            let vel = (node.pos - node.prev) * damping;
            node.prev = node.pos;

            let wind = if is_idle {
                (self.time * 2.4 + i as f32 * 0.55).sin() * 85.0
                    + (self.time * 5.1 + i as f32 * 0.90).cos() * 32.0
            } else {
                (self.time * 8.2 + i as f32 * 0.78).sin() * 190.0
                    + (self.time * 13.5 + i as f32 * 1.15).cos() * 68.0
            };

            // Falling parachute billow pushes the cloak upward and slightly outward
            let billow_lift = if player_vel.y > 80.0 {
                -player_vel.y * 1.45 * (0.45 + frac * 0.75)
            } else {
                -player_vel.y * 0.58
            };
            let billow_flare = self.billow_t * back_dir * 260.0 * frac;

            let accel = vec2(
                back_dir * (if is_idle { 165.0 } else { 420.0 })
                    - player_vel.x * 2.15
                    + wind
                    + billow_flare,
                940.0 + billow_lift,
            );
            node.pos += vel + accel * dt_sq;

            if grounded && node.pos.y > floor_limit {
                node.pos.y = floor_limit;
            }
        }

        // 4 distance-constraint relaxation passes for crisp silk length
        for _ in 0..4 {
            self.nodes[0].pos = anchor;
            for i in 0..CAPE_NODES - 1 {
                let a = self.nodes[i].pos;
                let b = self.nodes[i + 1].pos;
                let delta = b - a;
                let dist = delta.length().max(0.0001);
                let diff = (dist - self.seg_len) / dist;
                if i == 0 {
                    self.nodes[i + 1].pos -= delta * diff;
                } else {
                    self.nodes[i].pos += delta * (diff * 0.36);
                    self.nodes[i + 1].pos -= delta * (diff * 0.64);
                }
                if grounded && self.nodes[i + 1].pos.y > floor_limit {
                    self.nodes[i + 1].pos.y = floor_limit;
                }
            }
        }

        // Secondary 6-node lower silk scarf tail pinned to node 1
        let tail_anchor = self.nodes[1].pos + vec2(back_dir * 2.0, 1.5);
        self.tail[0].pos = tail_anchor;
        self.tail[0].prev = tail_anchor;

        for (i, node) in self.tail.iter_mut().enumerate().skip(1) {
            let frac = i as f32 / (TAIL_NODES - 1) as f32;
            let vel = (node.pos - node.prev) * 0.87;
            node.prev = node.pos;
            let flutter = (self.time * 6.8 + i as f32 * 0.95).sin()
                * (if is_idle { 95.0 } else { 220.0 });
            let lift = if player_vel.y > 80.0 {
                -player_vel.y * 1.65 * (0.4 + frac * 0.65)
            } else {
                -player_vel.y * 0.45
            };
            let accel = vec2(
                back_dir * (if is_idle { 190.0 } else { 490.0 }) - player_vel.x * 2.35 + flutter,
                620.0 + lift,
            );
            node.pos += vel + accel * dt_sq;
            if grounded && node.pos.y > floor_limit {
                node.pos.y = floor_limit;
            }
        }

        for _ in 0..4 {
            self.tail[0].pos = tail_anchor;
            for i in 0..TAIL_NODES - 1 {
                let a = self.tail[i].pos;
                let b = self.tail[i + 1].pos;
                let delta = b - a;
                let dist = delta.length().max(0.0001);
                let diff = (dist - self.tail_seg_len) / dist;
                if i == 0 {
                    self.tail[i + 1].pos -= delta * diff;
                } else {
                    self.tail[i].pos += delta * (diff * 0.35);
                    self.tail[i + 1].pos -= delta * (diff * 0.65);
                }
                if grounded && self.tail[i + 1].pos.y > floor_limit {
                    self.tail[i + 1].pos.y = floor_limit;
                }
            }
        }
    }

    /// Zero-allocation layered crimson silk cloak + secondary scarf ribbon draw.
    pub fn draw(&self, show_debug: bool) {
        let mut left_pts = [Vec2::ZERO; CAPE_NODES];
        let mut right_pts = [Vec2::ZERO; CAPE_NODES];
        let flare = 1.0 + self.billow_t * 0.32;

        for i in 0..CAPE_NODES {
            let tangent = if i == 0 {
                (self.nodes[1].pos - self.nodes[0].pos).normalize_or_zero()
            } else if i == CAPE_NODES - 1 {
                (self.nodes[CAPE_NODES - 1].pos - self.nodes[CAPE_NODES - 2].pos).normalize_or_zero()
            } else {
                (self.nodes[i + 1].pos - self.nodes[i - 1].pos).normalize_or_zero()
            };
            let normal = vec2(-tangent.y, tangent.x);
            let t = i as f32 / (CAPE_NODES - 1) as f32;
            let half_w = (7.2 * (1.0 - t * 0.68) + 1.2) * (1.0 + (flare - 1.0) * t);
            left_pts[i] = self.nodes[i].pos + normal * half_w;
            right_pts[i] = self.nodes[i].pos - normal * half_w;
        }

        // Secondary flowing silk tail ribbon (drawn behind primary cloak body)
        for i in 0..TAIL_NODES - 1 {
            let t = i as f32 / (TAIL_NODES - 1) as f32;
            let col = Color::new(0.70 - t * 0.18, 0.11, 0.22 + t * 0.04, 0.88 * (1.0 - t * 0.35));
            let thick = 4.6 * (1.0 - t * 0.72) + 0.9;
            draw_line(
                self.tail[i].pos.x,
                self.tail[i].pos.y,
                self.tail[i + 1].pos.x,
                self.tail[i + 1].pos.y,
                thick,
                col,
            );
            draw_line(
                self.tail[i].pos.x,
                self.tail[i].pos.y - thick * 0.28,
                self.tail[i + 1].pos.x,
                self.tail[i + 1].pos.y - thick * 0.28,
                1.0,
                Color::new(1.0, 0.44, 0.56, 0.58 * (1.0 - t * 0.55)),
            );
        }

        // Primary layered crimson cloak body with inner shadow & crisp rose rim highlight
        for i in 0..CAPE_NODES - 1 {
            let t = i as f32 / (CAPE_NODES - 1) as f32;
            let mid_a = (left_pts[i] + right_pts[i]) * 0.5;
            let mid_b = (left_pts[i + 1] + right_pts[i + 1]) * 0.5;
            let shadow_col = Color::new(0.56 - t * 0.18, 0.09, 0.18 + t * 0.04, 0.97 - t * 0.10);
            let bright_col = Color::new(0.88 - t * 0.20, 0.16 + t * 0.04, 0.29 + t * 0.05, 0.97 - t * 0.10);

            draw_triangle(left_pts[i], mid_a, left_pts[i + 1], bright_col);
            draw_triangle(mid_a, mid_b, left_pts[i + 1], bright_col);
            draw_triangle(mid_a, right_pts[i], mid_b, shadow_col);
            draw_triangle(right_pts[i], right_pts[i + 1], mid_b, shadow_col);

            draw_line(
                left_pts[i].x,
                left_pts[i].y,
                left_pts[i + 1].x,
                left_pts[i + 1].y,
                1.45,
                Color::new(1.0, 0.48, 0.58, 0.78 * (1.0 - t * 0.45)),
            );
        }

        if show_debug {
            for i in 0..CAPE_NODES - 1 {
                draw_line(
                    self.nodes[i].pos.x,
                    self.nodes[i].pos.y,
                    self.nodes[i + 1].pos.x,
                    self.nodes[i + 1].pos.y,
                    1.2,
                    YELLOW,
                );
                draw_circle(self.nodes[i].pos.x, self.nodes[i].pos.y, 2.4, ORANGE);
            }
            for i in 0..TAIL_NODES - 1 {
                draw_line(
                    self.tail[i].pos.x,
                    self.tail[i].pos.y,
                    self.tail[i + 1].pos.x,
                    self.tail[i + 1].pos.y,
                    1.0,
                    SKYBLUE,
                );
            }
            draw_circle(self.nodes[CAPE_NODES - 1].pos.x, self.nodes[CAPE_NODES - 1].pos.y, 2.4, ORANGE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verlet_cape_stays_finite_under_idle_spike_and_billows_on_fall() {
        let anchor = vec2(200.0, 200.0);
        let mut cape = VerletCape::new(anchor, CAPE_NODES, 5.6);

        // Guardrail 1: NaN & idle spike dt must never corrupt positions
        cape.step_fixed(f32::NAN, anchor, Vec2::ZERO, 1, 240.0, true);
        cape.step_fixed(5.0, anchor, Vec2::ZERO, 1, 240.0, true);
        for n in &cape.nodes {
            assert!(n.pos.is_finite());
        }

        // Falling fast causes cloak to billow higher than resting anchored drop
        let mut fall_cape = VerletCape::new(anchor, CAPE_NODES, 5.6);
        for _ in 0..48 {
            fall_cape.step_fixed(1.0 / 120.0, anchor, vec2(0.0, 620.0), 1, 900.0, false);
        }
        assert!(fall_cape.billow_t > 0.7, "expected billow > 0.7 on fast fall, got {}", fall_cape.billow_t);
        assert!(
            fall_cape.nodes[CAPE_NODES - 1].pos.y < anchor.y + 42.0,
            "expected falling cloak to flare upward, tip_y={}",
            fall_cape.nodes[CAPE_NODES - 1].pos.y
        );
    }
}
