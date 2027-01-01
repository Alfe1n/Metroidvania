use macroquad::prelude::*;

use crate::level::world_graph::{GateEdge, TransitionGate};
use crate::physics::collision::{TileGrid, TileKind};

use super::camera::GameCamera;
use super::textures::GameTextures;

pub fn draw_parallax_backdrop(
    camera: &GameCamera,
    world_w: f32,
    world_h: f32,
    time_sec: f32,
    tex: &GameTextures,
) {
    // Deep mossy-emerald / twilight cathedral gradient
    let bands = 14;
    let bh = world_h / bands as f32 + 1.0;
    for i in 0..bands {
        let t = i as f32 / (bands - 1) as f32;
        let col = Color::new(
            0.035 + t * 0.045,
            0.072 + t * 0.078,
            0.078 + t * 0.068,
            1.0,
        );
        draw_rectangle(0.0, i as f32 * (world_h / bands as f32), world_w, bh, col);
    }

    // Far vaulted gothic cathedral arches spanning full 4480 cavern (0.16x parallax)
    let far_shift = camera.pos.x * 0.16;
    for i in -1i32..20 {
        let arch_x = i as f32 * 260.0 + far_shift - 180.0;
        let pillar_w = 54.0;
        draw_rectangle(
            arch_x,
            0.0,
            pillar_w,
            world_h,
            Color::new(0.032, 0.058, 0.066, 0.72),
        );
        // Distant hanging stalactite tooth silhouette between arches
        let stal_x = arch_x + pillar_w + 68.0 + ((i.abs() * 29) % 60) as f32;
        let stal_h = 95.0 + ((i.abs() * 53) % 130) as f32;
        draw_triangle(
            vec2(stal_x - 36.0, 0.0),
            vec2(stal_x + 36.0, 0.0),
            vec2(stal_x, stal_h),
            Color::new(0.028, 0.052, 0.058, 0.78),
        );
        // Soft distant underground waterfall mist streak on every 3rd cavern bay
        if i % 3 == 1 {
            let wf_x = arch_x + 150.0;
            let shimmer = 0.055 + 0.025 * (time_sec * 1.9 + i as f32).sin();
            draw_rectangle(wf_x, 0.0, 26.0, world_h, Color::new(0.42, 0.78, 0.80, shimmer));
            draw_line(
                wf_x + 13.0,
                0.0,
                wf_x + 13.0,
                world_h,
                2.5,
                Color::new(0.76, 0.94, 0.96, shimmer * 1.4),
            );
        }
        // Subtle sunlit vertical rib edge
        draw_line(
            arch_x + pillar_w,
            0.0,
            arch_x + pillar_w,
            world_h,
            2.0,
            Color::new(0.16, 0.27, 0.25, 0.28),
        );
        // Vaulted upper arch span connecting to next pillar
        let next_x = arch_x + 260.0;
        let mid_x = (arch_x + pillar_w + next_x) * 0.5;
        let arch_top = 86.0;
        let arch_base = 230.0;
        let segs = 10;
        for s in 0..segs {
            let t0 = s as f32 / segs as f32;
            let t1 = (s + 1) as f32 / segs as f32;
            let x0 = (arch_x + pillar_w) + (next_x - (arch_x + pillar_w)) * t0;
            let x1 = (arch_x + pillar_w) + (next_x - (arch_x + pillar_w)) * t1;
            let y0 = arch_base - ((t0 * std::f32::consts::PI).sin()) * (arch_base - arch_top);
            let y1 = arch_base - ((t1 * std::f32::consts::PI).sin()) * (arch_base - arch_top);
            draw_line(x0, y0, x1, y1, 6.0, Color::new(0.04, 0.075, 0.08, 0.65));
            draw_line(x0, y0 + 4.0, x1, y1 + 4.0, 1.5, Color::new(0.24, 0.38, 0.34, 0.24));
        }
        // Bioluminescent crystal cluster nestled in distant cavern bay
        if i % 2 == 0 {
            draw_texture_ex(
                &tex.radial_glow,
                mid_x - 130.0,
                145.0,
                Color::new(0.38, 0.78, 0.72, 0.14 + 0.03 * (time_sec * 0.6 + i as f32).sin()),
                DrawTextureParams {
                    dest_size: Some(vec2(260.0, 260.0)),
                    ..Default::default()
                },
            );
            // Grounded distant bioluminescent crystal cluster nestled at base of far cavern pillar
            let cx = arch_x + pillar_w * 0.5;
            let cy = 920.0;
            let cp = 0.7 + 0.3 * (time_sec * 1.4 + i as f32).sin();
            draw_triangle(
                vec2(cx - 10.0, cy),
                vec2(cx + 8.0, cy),
                vec2(cx - 4.0, cy - 42.0),
                Color::new(0.24, 0.78, 0.74, 0.30 * cp),
            );
            draw_triangle(
                vec2(cx + 2.0, cy),
                vec2(cx + 18.0, cy),
                vec2(cx + 14.0, cy - 28.0),
                Color::new(0.45, 0.94, 0.86, 0.25 * cp),
            );
        }
    }

    // Subtle far-cavern skylight rays behind distant gothic arches (foreground shafts are raymarched on GPU)
    let ray_positions = [340.0, 920.0, 1520.0, 2180.0, 2860.0, 3540.0, 4080.0];
    for (idx, &base_x) in ray_positions.iter().enumerate() {
        let rx = base_x + camera.pos.x * 0.05;
        let pulse = 0.026 + 0.012 * (time_sec * 0.75 + idx as f32 * 1.9).sin();
        let top_w = 95.0;
        let bot_w = 240.0;
        let skew = 190.0;

        let p1 = vec2(rx - top_w * 0.5, 40.0);
        let p2 = vec2(rx + top_w * 0.5, 40.0);
        let p3 = vec2(rx + skew + bot_w * 0.5, world_h - 60.0);
        let p4 = vec2(rx + skew - bot_w * 0.5, world_h - 60.0);
        let ray_col = Color::new(0.74, 0.92, 0.82, pulse);
        let ray_soft = Color::new(0.48, 0.78, 0.70, pulse * 0.45);
        draw_triangle(p1, p2, p3, ray_col);
        draw_triangle(p1, p3, p4, ray_soft);
    }

    // Mid parallax weathered mossy columns & hanging vines (0.42x parallax)
    let mid_shift = camera.pos.x * 0.42;
    for i in -1i32..24 {
        let x = i as f32 * 195.0 + mid_shift - 220.0;
        let col_w = 28.0 + ((i.abs() * 13) % 18) as f32;
        if i % 3 != 1 {
            draw_rectangle(x, 0.0, col_w, world_h, Color::new(0.048, 0.085, 0.084, 0.68));
            draw_line(
                x + 2.0,
                0.0,
                x + 2.0,
                world_h,
                2.0,
                Color::new(0.22, 0.36, 0.28, 0.22),
            );
        }

        // Hanging swaying vines
        let vine_len = 130.0 + ((i.abs() * 47) % 170) as f32;
        let vx0 = x + col_w * 0.5 + 48.0;
        let sway = (time_sec * 1.15 + i as f32 * 1.3).sin() * 12.0;
        let mid_v = vec2(vx0 + sway * 0.45, 70.0 + vine_len * 0.55);
        let end_v = vec2(vx0 + sway, 70.0 + vine_len);
        draw_line(vx0, 68.0, mid_v.x, mid_v.y, 2.2, Color::new(0.09, 0.22, 0.14, 0.62));
        draw_line(mid_v.x, mid_v.y, end_v.x, end_v.y, 1.4, Color::new(0.14, 0.34, 0.20, 0.55));
        draw_circle(end_v.x, end_v.y, 3.0, Color::new(0.32, 0.68, 0.44, 0.45));
    }

    // Distant warm glowing spore mist along arena floor line
    draw_rectangle(
        0.0,
        world_h - 210.0,
        world_w,
        210.0,
        Color::new(0.12, 0.24, 0.20, 0.18),
    );
}

pub fn draw_arena_overlays(
    grid: &TileGrid,
    time_sec: f32,
    tex: &GameTextures,
    show_intgrid: bool,
) {
    let ts = grid.tile_size;

    for r in 0..grid.rows {
        for c in 0..grid.cols {
            let kind = grid.tiles[r * grid.cols + c];
            if kind == TileKind::Empty {
                continue;
            }
            let x = c as f32 * ts;
            let y = r as f32 * ts;

            if kind == TileKind::Spike {
                // Subtle crimson ambient glow rising from thorn pit
                draw_texture_ex(
                    &tex.radial_glow,
                    x - 16.0,
                    y - 14.0,
                    Color::new(
                        0.92,
                        0.18,
                        0.30,
                        0.20 + 0.05 * (time_sec * 3.8 + c as f32).sin(),
                    ),
                    DrawTextureParams {
                        dest_size: Some(vec2(ts + 32.0, ts + 28.0)),
                        ..Default::default()
                    },
                );
            }

            if show_intgrid {
                let col = match kind {
                    TileKind::Solid => Color::new(0.3, 0.8, 1.0, 0.35),
                    TileKind::Spike => Color::new(1.0, 0.2, 0.3, 0.55),
                    TileKind::OneWay => Color::new(1.0, 0.9, 0.2, 0.55),
                    TileKind::Water => Color::new(0.2, 0.9, 0.9, 0.45),
                    TileKind::Empty => BLANK,
                };
                draw_rectangle_lines(x + 1.0, y + 1.0, ts - 2.0, ts - 2.0, 1.5, col);
            }
        }
    }
}

pub fn draw_transition_gates(gates: &[TransitionGate], time_sec: f32, tex: &GameTextures) {
    for gate in gates {
        let breath = 0.88 + 0.12 * (time_sec * 2.3).sin();
        let top_y = gate.trigger.y - 8.0;
        let h = gate.trigger.h + 16.0;
        let mid_y = gate.trigger.center_y();
        let depth = 132.0;

        let edge_x = match gate.edge {
            GateEdge::Left => gate.trigger.left(),
            GateEdge::Right => gate.trigger.right(),
        };
        let inward = match gate.edge {
            GateEdge::Left => 1.0f32,
            GateEdge::Right => -1.0f32,
        };

        // 8 layered golden-amber volumetric exit curtains fading inward along the corridor
        for s in 0..8 {
            let t0 = s as f32 / 8.0;
            let t1 = (s + 1) as f32 / 8.0;
            let x0 = edge_x + inward * (t0 * depth);
            let x1 = edge_x + inward * (t1 * depth);
            let rx = x0.min(x1);
            let rw = (x1 - x0).abs() + 0.5;
            let falloff = (1.0 - t0).powf(2.05);
            let col = Color::new(
                1.0,
                0.82 + (1.0 - t0) * 0.14,
                0.38 + (1.0 - t0) * 0.36,
                falloff * 0.34 * breath,
            );
            draw_rectangle(rx, top_y, rw, h, col);
        }

        // Bright doorway beam edge (triggers Emissive Bloom softly)
        draw_rectangle(
            if inward > 0.0 { edge_x } else { edge_x - 10.0 },
            top_y + 4.0,
            10.0,
            h - 8.0,
            Color::new(1.0, 0.96, 0.78, 0.72 * breath),
        );

        let glow_sz = 230.0 * breath;
        draw_texture_ex(
            &tex.radial_glow,
            edge_x - glow_sz * 0.5,
            mid_y - glow_sz * 0.5,
            Color::new(1.0, 0.84, 0.42, 0.52 * breath),
            DrawTextureParams {
                dest_size: Some(vec2(glow_sz, glow_sz)),
                ..Default::default()
            },
        );

        // 10 floating golden light motes drifting inward from the doorway
        for i in 0..10 {
            let seed = i as f32 * 1.73;
            let drift = ((time_sec * (0.28 + (i % 3) as f32 * 0.08) + seed).fract()) * depth;
            let mx = edge_x + inward * drift;
            let my = top_y + 18.0 + ((i as f32 * 37.0 + time_sec * 16.0).sin() * 0.5 + 0.5) * (h - 36.0);
            let a = (1.0 - drift / depth).powf(1.2) * (0.55 + 0.35 * (time_sec * 3.8 + seed).sin());
            let r = 1.6 + (i % 3) as f32 * 0.9;
            draw_circle(mx, my, r, Color::new(1.0, 0.94, 0.68, a));
        }
    }
}

pub fn draw_foreground_depth(camera: &GameCamera, world_w: f32, world_h: f32, time_sec: f32) {
    let fg_shift = -camera.pos.x * 0.16;
    let dark = Color::new(0.015, 0.028, 0.032, 0.88);
    // Out-of-focus foreground rock silhouettes along bottom edge for 2.5D depth
    for i in 0..14 {
        let bx = i as f32 * 410.0 + fg_shift;
        if bx < -200.0 || bx > world_w + 200.0 {
            continue;
        }
        draw_triangle(
            vec2(bx - 90.0, world_h + 20.0),
            vec2(bx + 90.0, world_h + 20.0),
            vec2(bx + 10.0, world_h - 68.0),
            dark,
        );
        // Foreground swaying dark moss vine at top
        let sway = (time_sec * 1.4 + i as f32).sin() * 14.0;
        draw_line(bx + 180.0, 0.0, bx + 180.0 + sway, 92.0, 4.0, dark);
    }
}
