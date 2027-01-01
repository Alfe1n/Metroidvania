use macroquad::prelude::*;

use crate::level::world_graph::BenchDef;

use super::player_pbr::CharMeshBuilder;
use super::textures::GameTextures;

/// Appends ornate dark-fantasy wrought-iron & mossy stone **Bench / Silk Shrine** geometry
/// into the shared `enemy_pbr` mesh (zero extra draw calls, full Final PBR + dynamic lighting).
pub fn build_benches_pbr_mesh(
    mesh: &mut CharMeshBuilder,
    benches: &[BenchDef],
    active_bench_id: Option<&str>,
    time_sec: f32,
) {
    let iron_dark = [0.13, 0.15, 0.18, 1.0];
    let iron_mid = [0.24, 0.27, 0.31, 1.0];
    let stone = [0.56, 0.55, 0.50, 1.0];
    let moss = [0.22, 0.48, 0.28, 1.0];
    let bronze = [0.68, 0.54, 0.34, 1.0];

    for b in benches {
        let bx = b.x;
        let fy = b.floor_y;
        let f = b.seat_facing as f32;
        let is_active = active_bench_id == Some(b.id);
        let pulse = 0.90 + 0.10 * (time_sec * 2.4).sin();
        let glass_col = if is_active {
            [1.0, 0.94 * pulse, 0.68 * pulse, 1.0]
        } else {
            [0.98, 0.80 * pulse, 0.48 * pulse, 1.0]
        };

        // Ornate wrought-iron curved legs
        for &sx in &[-24.0f32, 24.0f32] {
            let lx = bx + sx;
            mesh.push_beveled_limb(vec2(lx, fy), vec2(lx - sx * 0.12, fy - 16.0), 3.0, 2.2, iron_dark, 0.0, 0.92, 0.0);
            mesh.push_disc(vec2(lx, fy - 2.0), 4.0, 2.2, 6, iron_mid, 0.0, 0.90, 0.0);
        }

        // Scrollwork wrought-iron backrest posts & top arch rail
        for &sx in &[-25.0f32, 0.0, 25.0f32] {
            mesh.push_beveled_limb(
                vec2(bx + sx, fy - 16.0),
                vec2(bx + sx, fy - 35.0),
                2.0,
                1.6,
                iron_mid,
                0.0,
                0.96,
                0.0,
            );
        }
        mesh.push_beveled_limb(
            vec2(bx - 28.0, fy - 34.0),
            vec2(bx + 28.0, fy - 34.0),
            2.4,
            2.4,
            iron_mid,
            0.0,
            1.0,
            0.0,
        );
        mesh.push_disc(vec2(bx, fy - 37.0), 4.2, 3.6, 6, bronze, 3.0, 1.0, 0.0);

        // Carved weathered stone bench seat slab + subtle moss edge drape
        mesh.push_beveled_limb(
            vec2(bx - 30.0, fy - 16.0),
            vec2(bx + 30.0, fy - 16.0),
            4.2,
            4.2,
            stone,
            1.0,
            1.0,
            0.0,
        );
        mesh.push_beveled_limb(
            vec2(bx - 30.0, fy - 12.5),
            vec2(bx - 8.0, fy - 12.5),
            2.2,
            1.4,
            moss,
            2.0,
            0.94,
            0.0,
        );
        mesh.push_beveled_limb(
            vec2(bx + 10.0, fy - 12.5),
            vec2(bx + 28.0, fy - 12.5),
            1.8,
            1.2,
            moss,
            2.0,
            0.94,
            0.0,
        );

        // Tall curved wrought-iron shrine lantern post rising behind seat
        let post_x = bx - f * 36.0;
        mesh.push_beveled_limb(vec2(post_x, fy), vec2(post_x, fy - 62.0), 3.4, 2.2, iron_dark, 0.0, 0.96, 0.0);
        mesh.push_beveled_limb(vec2(post_x, fy - 62.0), vec2(post_x + f * 12.0, fy - 76.0), 2.2, 1.8, iron_mid, 0.0, 1.0, 0.0);
        mesh.push_beveled_limb(vec2(post_x + f * 12.0, fy - 76.0), vec2(post_x + f * 20.0, fy - 71.0), 1.8, 1.4, bronze, 3.0, 1.0, 0.0);

        // Hanging warm sanctuary lantern
        let lx = post_x + f * 20.0;
        let ly = fy - 61.0;
        mesh.push_beveled_limb(vec2(lx, fy - 71.0), vec2(lx, ly - 5.5), 1.0, 1.0, bronze, 3.0, 1.0, 0.0);
        mesh.push_disc(vec2(lx, ly - 5.5), 6.5, 3.0, 6, bronze, 3.0, 1.0, 0.0);
        mesh.push_disc(vec2(lx, ly + 0.5), 4.6, 5.4, 6, glass_col, 4.0, 1.0, 0.0);
        mesh.push_disc(vec2(lx, ly + 6.0), 5.0, 2.2, 6, bronze, 3.0, 0.96, 0.0);
    }
}

/// Draws contact shadows, warm shrine lantern bloom, floating silk/spore motes,
/// and the minimalist Silksong `REST [W / Up]` interaction prompt.
pub fn draw_benches_overlays(
    benches: &[BenchDef],
    active_bench_id: Option<&str>,
    nearby_bench_id: Option<&str>,
    is_resting: bool,
    prompt_alpha: f32,
    time_sec: f32,
    tex: &GameTextures,
) {
    for b in benches {
        let bx = b.x;
        let fy = b.floor_y;
        let f = b.seat_facing as f32;
        let lx = bx - f * 16.0;
        let ly = fy - 61.0;
        let is_active = active_bench_id == Some(b.id);
        let pulse = 0.88 + 0.12 * (time_sec * 2.6).sin();

        // Ground contact shadow
        draw_ellipse(bx, fy + 1.0, 34.0, 4.5, 0.0, Color::new(0.0, 0.0, 0.0, 0.56));

        // Warm hanging lantern radial halo (softly picked up by Emissive Bloom)
        let halo_r = if is_active { 148.0 } else { 118.0 } * pulse;
        draw_texture_ex(
            &tex.radial_glow,
            lx - halo_r * 0.5,
            ly - halo_r * 0.5,
            Color::new(1.0, 0.80, 0.44, if is_active { 0.44 } else { 0.30 }),
            DrawTextureParams {
                dest_size: Some(vec2(halo_r, halo_r)),
                ..Default::default()
            },
        );

        // Gentle drifting silk/spore motes around sanctuary bench
        for i in 0..6 {
            let fi = i as f32;
            let phase = time_sec * (0.45 + fi * 0.09) + fi * 1.47;
            let mx = bx + (phase * 0.9).sin() * 28.0 + (fi - 2.5) * 6.0;
            let my = fy - 14.0 - (phase.fract()) * 68.0;
            let a = (1.0 - phase.fract()).powf(1.2) * (if is_active { 0.72 } else { 0.42 });
            draw_circle(mx, my, 1.5 + (i % 2) as f32 * 0.6, Color::new(1.0, 0.94, 0.74, a));
        }

        // Minimalist fade-in interaction prompt above bench
        if nearby_bench_id == Some(b.id) && !is_resting && prompt_alpha > 0.02 {
            let bob = (time_sec * 3.6).sin() * 2.5;
            let py = fy - 86.0 + bob;
            let label = "REST [W / Up]";
            let m = measure_text(label, None, 16, 1.0);
            let pill_w = m.width + 18.0;
            draw_rectangle(
                bx - pill_w * 0.5,
                py - 16.0,
                pill_w,
                22.0,
                Color::new(0.02, 0.03, 0.04, 0.78 * prompt_alpha),
            );
            draw_rectangle_lines(
                bx - pill_w * 0.5,
                py - 16.0,
                pill_w,
                22.0,
                1.2,
                Color::new(0.96, 0.88, 0.68, 0.72 * prompt_alpha),
            );
            draw_text(
                label,
                bx - m.width * 0.5,
                py,
                16.0,
                Color::new(0.99, 0.96, 0.88, 0.96 * prompt_alpha),
            );
        }
    }
}
