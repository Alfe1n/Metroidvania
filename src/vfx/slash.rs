use std::f32::consts::PI;

use macroquad::prelude::*;

use crate::physics::aabb::Aabb;
use crate::player::fsm::SlashDir;
use crate::render::textures::GameTextures;

/// Deterministic torn silk opacity along the crescent arc `[0.0, 1.0]`.
/// Creates clean shredded gaps between snapping silk strands as `progress` advances.
pub fn slash_strand_gap(t: f32, strand_idx: usize, progress: f32) -> f32 {
    let phase = strand_idx as f32 * 2.17 + progress * 7.4;
    let w1 = (t * (13.0 + strand_idx as f32 * 4.5) + phase).sin();
    let w2 = (t * 27.0 - phase * 1.35 + strand_idx as f32 * 1.1).cos();
    let tear_bias = 0.08 + progress * 0.42 + strand_idx as f32 * 0.07;
    let raw = (w1 * 0.62 + w2 * 0.38 + 0.55) - tear_bias;
    (raw * 1.45).clamp(0.0, 1.0)
}

/// Dynamic world-space combat flash light feeding PBR lighting, Volumetric god-rays, and Emissive Bloom.
#[derive(Debug, Clone, Default)]
pub struct CombatLight {
    x: f32,
    y: f32,
    color: [f32; 3],
    intensity: f32,
    radius: f32,
    timer: f32,
    max_timer: f32,
}

impl CombatLight {
    pub fn trigger(
        &mut self,
        x: f32,
        y: f32,
        color: [f32; 3],
        intensity: f32,
        radius: f32,
        duration: f32,
    ) {
        let cur_strength = if self.max_timer > 0.0 {
            self.intensity * (self.timer / self.max_timer).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if self.timer <= 0.0 || intensity >= cur_strength * 0.85 {
            self.x = x;
            self.y = y;
            self.color = color;
            self.intensity = intensity;
            self.radius = radius;
            self.timer = duration;
            self.max_timer = duration.max(0.001);
        }
    }

    pub fn update(&mut self, dt: f32, in_hitstop: bool) {
        if self.timer > 0.0 {
            let rate = if in_hitstop { 0.28 } else { 1.0 };
            self.timer = (self.timer - dt * rate).max(0.0);
        }
    }

    pub fn active_light(&self) -> Option<([f32; 4], [f32; 4])> {
        if self.timer <= 0.001 || self.max_timer <= 0.001 {
            return None;
        }
        let norm = (self.timer / self.max_timer).clamp(0.0, 1.0);
        let falloff = norm * norm;
        Some((
            [self.x, self.y, 76.0, self.radius],
            [self.color[0], self.color[1], self.color[2], self.intensity * falloff],
        ))
    }

    pub fn draw_world_flare(&self, tex: &GameTextures) {
        if self.timer <= 0.001 || self.max_timer <= 0.001 {
            return;
        }
        let norm = (self.timer / self.max_timer).clamp(0.0, 1.0);
        let alpha = (norm * norm * 0.78).clamp(0.0, 0.85);
        let sz = self.radius * (0.48 + (1.0 - norm) * 0.22);
        draw_texture_ex(
            &tex.radial_glow,
            self.x - sz * 0.5,
            self.y - sz * 0.5,
            Color::new(self.color[0], self.color[1], self.color[2], alpha),
            DrawTextureParams {
                dest_size: Some(vec2(sz, sz)),
                ..Default::default()
            },
        );
    }
}

/// Draws a Silksong-style crescent slash smear with shredded torn silk strands and whipping filaments.
pub fn draw_slash_arc(player_aabb: &Aabb, dir: SlashDir, progress: f32, tex: &GameTextures) {
    let p = progress.clamp(0.0, 1.0);
    let fade = (1.0 - p).powf(0.82);
    if fade <= 0.01 {
        return;
    }

    let center = vec2(player_aabb.center_x(), player_aabb.center_y());
    let (base_angle, offset, sweep) = match dir {
        SlashDir::Right => (0.0, vec2(12.0, 0.0), 1.25 * PI * 0.64),
        SlashDir::Left => (PI, vec2(-12.0, 0.0), -1.25 * PI * 0.64),
        SlashDir::Up => (-PI * 0.5, vec2(0.0, -14.0), 1.25 * PI * 0.64),
        SlashDir::Down => (PI * 0.5, vec2(0.0, 16.0), 1.25 * PI * 0.64),
    };

    let origin = center + offset;
    let segments = 22;
    let start_ang = base_angle - sweep * 0.54 + p * sweep * 0.26;
    let arc_span = sweep * (1.0 - p * 0.30);
    let outer_r = 68.0 + p * 10.0;
    let max_thick = 29.0 * (1.0 - p * 0.64);

    // Localized world glow feeding Emissive Bloom
    let mid_ang = start_ang + arc_span * 0.5;
    let mid_pt = origin + vec2(mid_ang.cos(), mid_ang.sin()) * (outer_r * 0.78);
    let glow_sz = 136.0 * (0.85 + p * 0.25);
    draw_texture_ex(
        &tex.radial_glow,
        mid_pt.x - glow_sz * 0.5,
        mid_pt.y - glow_sz * 0.5,
        Color::new(1.0, 0.96, 0.94, fade * 0.42),
        DrawTextureParams {
            dest_size: Some(vec2(glow_sz, glow_sz)),
            ..Default::default()
        },
    );

    let glow_col = Color::new(1.0, 0.28, 0.42, fade * 0.44);
    let core_col = Color::new(1.0, 0.99, 0.98, fade * 0.96);
    let edge_col = Color::new(1.0, 1.0, 1.0, fade);

    for i in 0..segments {
        let t0 = i as f32 / segments as f32;
        let t1 = (i + 1) as f32 / segments as f32;

        let a0 = start_ang + arc_span * t0;
        let a1 = start_ang + arc_span * t1;

        let jag0 = (t0 * 21.0 + p * 8.0).sin() * 3.5;
        let jag1 = (t1 * 21.0 + p * 8.0).sin() * 3.5;

        let w0 = (t0 * PI).sin().powf(0.72) * max_thick;
        let w1 = (t1 * PI).sin().powf(0.72) * max_thick;

        let dir0 = vec2(a0.cos(), a0.sin());
        let dir1 = vec2(a1.cos(), a1.sin());

        // Crimson-silk outer smear with jagged frayed perimeter
        let go0 = origin + dir0 * (outer_r + 5.5 + jag0);
        let gi0 = origin + dir0 * (outer_r - w0 * 1.40);
        let go1 = origin + dir1 * (outer_r + 5.5 + jag1);
        let gi1 = origin + dir1 * (outer_r - w1 * 1.40);
        draw_triangle(go0, gi0, go1, glow_col);
        draw_triangle(gi0, gi1, go1, glow_col);

        // Razor-sharp incandescent ivory-white primary blade core
        let co0 = origin + dir0 * (outer_r + jag0 * 0.25);
        let ci0 = origin + dir0 * (outer_r - w0);
        let co1 = origin + dir1 * (outer_r + jag1 * 0.25);
        let ci1 = origin + dir1 * (outer_r - w1);
        draw_triangle(co0, ci0, co1, core_col);
        draw_triangle(ci0, ci1, co1, core_col);

        // Ultra-bright pure-white leading blade edge
        draw_line(co0.x, co0.y, co1.x, co1.y, 2.4 * fade + 0.6, edge_col);
    }

    // 3 concentric shredded/torn inner silk strand ribbons with real gaps
    let strand_offsets = [12.0f32, 22.0, 32.0];
    for (s_idx, &r_off) in strand_offsets.iter().enumerate() {
        let base_r = outer_r - r_off - p * (3.0 + s_idx as f32 * 2.5);
        let thick = (4.2 - s_idx as f32 * 0.8) * fade + 0.6;
        for i in 0..segments {
            let t0 = i as f32 / segments as f32;
            let t1 = (i + 1) as f32 / segments as f32;
            let t_mid = (t0 + t1) * 0.5;
            let gap = slash_strand_gap(t_mid, s_idx, p);
            if gap < 0.14 {
                continue;
            }
            let env = (t_mid * PI).sin().powf(0.55);
            let a0 = start_ang + arc_span * t0;
            let a1 = start_ang + arc_span * t1;
            let wave0 = (t0 * 17.0 + s_idx as f32 * 1.9 + p * 6.0).sin() * 2.8;
            let wave1 = (t1 * 17.0 + s_idx as f32 * 1.9 + p * 6.0).sin() * 2.8;
            let p0 = origin + vec2(a0.cos(), a0.sin()) * (base_r + wave0);
            let p1 = origin + vec2(a1.cos(), a1.sin()) * (base_r + wave1);
            let col = if s_idx % 2 == 0 {
                Color::new(1.0, 0.98, 0.96, fade * gap * env * 0.95)
            } else {
                Color::new(1.0, 0.64, 0.72, fade * gap * env * 0.82)
            };
            draw_line(p0.x, p0.y, p1.x, p1.y, thick * gap * (0.45 + 0.55 * env), col);
        }
    }

    // 4 whipping tangent silk filaments streaming off the leading tip and trailing tail
    let sign = if sweep >= 0.0 { 1.0f32 } else { -1.0f32 };
    let whip_specs: [(f32, f32, f32, bool); 4] = [
        (0.96, 18.0 + p * 28.0, 4.0, true),
        (0.84, 14.0 + p * 24.0, -9.0, false),
        (0.14, -(16.0 + p * 32.0), -6.0, true),
        (0.05, -(20.0 + p * 26.0), -18.0, false),
    ];
    for (t_pos, len, r_delta, ivory) in whip_specs {
        let ang = start_ang + arc_span * t_pos;
        let rad = outer_r + r_delta;
        let radial = vec2(ang.cos(), ang.sin());
        let tangent = vec2(-radial.y * sign, radial.x * sign);
        let p0 = origin + radial * rad;
        let p1 = p0 + tangent * (len * 0.55) + radial * (3.5 * (t_pos * 12.0 + p * 10.0).sin());
        let p2 = p0 + tangent * len + radial * (6.5 * (t_pos * 12.0 + p * 10.0 + 1.2).cos());
        let col = if ivory {
            Color::new(1.0, 0.99, 0.96, fade * 0.92)
        } else {
            Color::new(1.0, 0.58, 0.68, fade * 0.78)
        };
        draw_line(p0.x, p0.y, p1.x, p1.y, 2.2 * fade + 0.4, col);
        draw_line(p1.x, p1.y, p2.x, p2.y, 1.1 * fade + 0.3, Color::new(col.r, col.g, col.b, col.a * 0.6));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slash_tear_profile_creates_shredded_gaps_along_arc() {
        let mut saw_gap = false;
        let mut saw_bright = false;
        for s in 0..3 {
            for i in 0..24 {
                let t = i as f32 / 23.0;
                let v = slash_strand_gap(t, s, 0.45);
                assert!((0.0..=1.0).contains(&v), "out of bounds: {v}");
                if v < 0.15 {
                    saw_gap = true;
                }
                if v > 0.70 {
                    saw_bright = true;
                }
            }
        }
        assert!(saw_gap, "expected shredded gaps (< 0.15) along torn silk strands");
        assert!(saw_bright, "expected bright ribbon segments (> 0.70)");
    }
}
