use macroquad::prelude::*;

use crate::level::world_graph::{GateEdge, TransitionGate};
use crate::physics::collision::{TileGrid, TileKind};

use super::textures::GameTextures;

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
