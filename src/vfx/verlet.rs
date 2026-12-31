use macroquad::prelude::*;

pub const CAPE_NODES: usize = 9;
pub const TAIL_NODES: usize = 6;
pub const THREAD_NODES: usize = 6;

#[derive(Debug, Clone, Copy, Default)]
pub struct VerletNode {
    pub pos: Vec2,
    pub prev: Vec2,
}

#[derive(Debug, Clone)]
pub struct VerletCape {
    pub nodes: [VerletNode; CAPE_NODES],
    pub tail: [VerletNode; TAIL_NODES],
    pub needle_thread: [VerletNode; THREAD_NODES],
    pub seg_len: f32,
    pub tail_seg_len: f32,
    pub thread_seg_len: f32,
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
        let thread_seg_len = 5.4;
        let mut needle_thread = [VerletNode::default(); THREAD_NODES];
        for (i, n) in needle_thread.iter_mut().enumerate() {
            let p = anchor + vec2(-(i as f32) * thread_seg_len * 0.8, i as f32 * thread_seg_len * 0.35);
            *n = VerletNode { pos: p, prev: p };
        }
        Self {
            nodes,
            tail,
            needle_thread,
            seg_len,
            tail_seg_len,
            thread_seg_len,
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
        for (i, n) in self.needle_thread.iter_mut().enumerate() {
            let p = anchor + vec2(back * i as f32 * self.thread_seg_len * 0.78, i as f32 * self.thread_seg_len * 0.38);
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

    /// Fixed-timestep 120Hz Verlet silk thread hanging from the Needle's ring pommel.
    pub fn step_needle_thread(&mut self, dt: f32, pommel_pos: Vec2, player_vel: Vec2, facing: i8) {
        if !dt.is_finite() || dt <= 0.0 || !pommel_pos.is_finite() || !player_vel.is_finite() {
            return;
        }
        let h = dt.clamp(0.0, 0.012);
        let dt_sq = h * h;
        let back_dir = -(facing as f32);

        for n in &mut self.needle_thread {
            if !n.pos.is_finite() || !n.prev.is_finite() {
                n.pos = pommel_pos;
                n.prev = pommel_pos;
            }
        }
        self.needle_thread[0].pos = pommel_pos;
        self.needle_thread[0].prev = pommel_pos;

        for (i, node) in self.needle_thread.iter_mut().enumerate().skip(1) {
            let vel = (node.pos - node.prev) * 0.90;
            node.prev = node.pos;
            let flutter = (self.time * 5.8 + i as f32 * 1.15).sin() * 140.0
                + (self.time * 9.3 + i as f32 * 0.7).cos() * 65.0;
            let accel = vec2(
                back_dir * 220.0 - player_vel.x * 2.1 + flutter,
                260.0 - player_vel.y * 0.65,
            );
            node.pos += vel + accel * dt_sq;
        }

        for _ in 0..3 {
            self.needle_thread[0].pos = pommel_pos;
            for i in 0..THREAD_NODES - 1 {
                let a = self.needle_thread[i].pos;
                let b = self.needle_thread[i + 1].pos;
                let delta = b - a;
                let dist = delta.length().max(0.0001);
                let diff = (dist - self.thread_seg_len) / dist;
                if i == 0 {
                    self.needle_thread[i + 1].pos -= delta * diff;
                } else {
                    self.needle_thread[i].pos += delta * (diff * 0.40);
                    self.needle_thread[i + 1].pos -= delta * (diff * 0.60);
                }
            }
        }
    }

    pub fn billow(&self) -> f32 {
        self.billow_t
    }

    /// Renders optional Verlet skeleton debug lines (`F1 -> [ON] Verlet`).
    pub fn draw_debug(&self) {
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
        for i in 0..THREAD_NODES - 1 {
            draw_line(
                self.needle_thread[i].pos.x,
                self.needle_thread[i].pos.y,
                self.needle_thread[i + 1].pos.x,
                self.needle_thread[i + 1].pos.y,
                1.0,
                WHITE,
            );
        }
        draw_circle(self.nodes[CAPE_NODES - 1].pos.x, self.nodes[CAPE_NODES - 1].pos.y, 2.4, ORANGE);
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
