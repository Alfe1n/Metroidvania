use std::f32::consts::PI;

use macroquad::prelude::*;

use crate::physics::aabb::Aabb;
use crate::player::fsm::SlashDir;

/// Draws a tapered crescent smear arc sweeping through ~135 degrees in `dir`.
pub fn draw_slash_arc(player_aabb: &Aabb, dir: SlashDir, progress: f32) {
    let p = progress.clamp(0.0, 1.0);
    let fade = (1.0 - p).powf(0.85);
    if fade <= 0.01 {
        return;
    }

    let center = vec2(player_aabb.center_x(), player_aabb.center_y());
    let (base_angle, offset, sweep) = match dir {
        SlashDir::Right => (0.0, vec2(12.0, 0.0), 1.25 * PI * 0.62),
        SlashDir::Left => (PI, vec2(-12.0, 0.0), -1.25 * PI * 0.62),
        SlashDir::Up => (-PI * 0.5, vec2(0.0, -14.0), 1.25 * PI * 0.62),
        SlashDir::Down => (PI * 0.5, vec2(0.0, 16.0), 1.25 * PI * 0.62),
    };

    let origin = center + offset;
    let segments = 18;
    let start_ang = base_angle - sweep * 0.52 + p * sweep * 0.25;
    let arc_span = sweep * (1.0 - p * 0.35);
    let outer_r = 66.0 + p * 8.0;
    let max_thick = 28.0 * (1.0 - p * 0.68);

    // Outer crimson-silk glow ribbon
    let glow_col = Color::new(1.0, 0.32, 0.45, fade * 0.42);
    // Crisp ivory-white core smear
    let core_col = Color::new(0.98, 0.96, 0.95, fade * 0.95);

    for i in 0..segments {
        let t0 = i as f32 / segments as f32;
        let t1 = (i + 1) as f32 / segments as f32;

        let a0 = start_ang + arc_span * t0;
        let a1 = start_ang + arc_span * t1;

        let w0 = (t0 * PI).sin().powf(0.75) * max_thick;
        let w1 = (t1 * PI).sin().powf(0.75) * max_thick;

        let dir0 = vec2(a0.cos(), a0.sin());
        let dir1 = vec2(a1.cos(), a1.sin());

        // Outer glow
        let go0 = origin + dir0 * (outer_r + 5.0);
        let gi0 = origin + dir0 * (outer_r - w0 * 1.35);
        let go1 = origin + dir1 * (outer_r + 5.0);
        let gi1 = origin + dir1 * (outer_r - w1 * 1.35);
        draw_triangle(go0, gi0, go1, glow_col);
        draw_triangle(gi0, gi1, go1, glow_col);

        // Ivory core
        let co0 = origin + dir0 * outer_r;
        let ci0 = origin + dir0 * (outer_r - w0);
        let co1 = origin + dir1 * outer_r;
        let ci1 = origin + dir1 * (outer_r - w1);
        draw_triangle(co0, ci0, co1, core_col);
        draw_triangle(ci0, ci1, co1, core_col);
    }
}
