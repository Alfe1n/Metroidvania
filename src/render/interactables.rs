use macroquad::prelude::*;

use crate::level::interactables::RoomInteractables;
use crate::level::world_graph::PropKind;

use super::player_pbr::{CharMeshBuilder, CharVertex};
use super::textures::GameTextures;

/// Appends realistic dark-fantasy PBR geometry for Gates, Levers, Breakable Cracked Walls,
/// Destructible Props, and Ancient Lore Tablets into the shared `enemy_pbr` mesh.
pub fn build_interactables_pbr_mesh(
    mesh: &mut CharMeshBuilder,
    ia: &RoomInteractables,
    time_sec: f32,
) {
    let iron_dark = [0.13, 0.15, 0.19, 1.0];
    let iron_mid = [0.26, 0.30, 0.35, 1.0];
    let steel = [0.76, 0.82, 0.88, 1.0];
    let stone_dark = [0.34, 0.35, 0.32, 1.0];
    let stone_mid = [0.50, 0.49, 0.44, 1.0];
    let moss = [0.22, 0.50, 0.28, 1.0];
    let clay = [0.56, 0.34, 0.24, 1.0];
    let bronze = [0.70, 0.56, 0.34, 1.0];
    let crystal_teal = [0.28, 0.80, 0.72, 1.0];
    let crystal_hi = [0.68, 0.98, 0.92, 1.0];
    let crimson = [0.88, 0.20, 0.30, 1.0];
    let void_crack = [0.03, 0.03, 0.04, 1.0];
    let rune_pulse = 0.72 + 0.28 * (time_sec * 2.2).sin();
    let rune_glow = [0.96 * rune_pulse, 0.88 * rune_pulse, 0.62 * rune_pulse, 1.0];

    // 1. Iron/Stone Shortcut Gates (slide smoothly upward when unlocked)
    for g in &ia.gates {
        let lift = g.open_progress * (g.aabb.h - 14.0);
        let top_y = g.aabb.y - lift;
        let bot_y = g.aabb.bottom() - lift;
        let x0 = g.aabb.x;
        let x1 = g.aabb.right();
        let vis_top = top_y.max(g.aabb.y - 2.0);
        if bot_y <= vis_top + 2.0 {
            continue;
        }
        // Dark wrought-iron frame & vertical spiked portcullis bars
        for i in 0..3 {
            let bx = x0 + 8.0 + i as f32 * 12.0;
            mesh.push_beveled_limb(vec2(bx, vis_top), vec2(bx, bot_y - 4.0), 3.0, 2.8, iron_dark, 0.0, 0.94, 0.0);
            mesh.push_beveled_blade(vec2(bx, bot_y - 5.0), vec2(bx, bot_y + 2.0), 3.0, 0.3, steel, 3.0, 1.0, 0.0);
        }
        // Horizontal stone/iron crossbeams
        let mut cy = bot_y - 16.0;
        while cy > vis_top + 6.0 {
            mesh.push_beveled_limb(vec2(x0 + 2.0, cy), vec2(x1 - 2.0, cy), 4.2, 4.2, iron_mid, 0.0, 1.0, 0.0);
            cy -= 38.0;
        }
    }

    // 2. Shortcut Levers (pivoting iron lever shaft)
    for l in &ia.levers {
        let bx = l.def.x;
        let fy = l.def.floor_y;
        let flash = if l.hit_flash > 0.0 { 1.0 } else { 0.0 };
        let ang = -0.58 + l.swing_anim * 1.16 - std::f32::consts::FRAC_PI_2;
        let tip = vec2(bx + ang.cos() * 32.0, fy - 8.0 + ang.sin() * 32.0);
        mesh.push_disc(vec2(bx, fy - 6.0), 12.0, 7.0, 6, iron_dark, 0.0, 0.95, flash);
        mesh.push_beveled_limb(vec2(bx, fy - 8.0), tip, 3.0, 2.4, steel, 3.0, 1.0, flash);
        let orb_col = if l.triggered {
            [0.52, 0.96, 0.68, 1.0]
        } else {
            [1.0, 0.80, 0.42, 1.0]
        };
        mesh.push_disc(tip, 5.2, 5.2, 7, orb_col, 4.0, 1.0, flash);
    }

    // 3. Breakable Cracked Stone Walls (progressive fissures on hit)
    for w in &ia.walls {
        if w.broken {
            continue;
        }
        let flash = if w.hit_flash > 0.0 { 1.0 } else { 0.0 };
        let jolt = if w.shake_timer > 0.0 {
            (w.shake_timer * 140.0).sin() * 3.0
        } else {
            0.0
        };
        let x0 = w.aabb.x + jolt;
        let x1 = w.aabb.right() + jolt;
        let y0 = w.aabb.y;
        let y1 = w.aabb.bottom();
        let cx = (x0 + x1) * 0.5;
        let cy = (y0 + y1) * 0.5;

        let mk = |p: Vec2, col: [f32; 4], mat: f32, ao: f32| CharVertex {
            pos: [p.x, p.y],
            normal: [0.0, 0.0, 1.0],
            uv: [(p.x - x0) / 40.0, (p.y - y0) / 120.0],
            color: col,
            mat_ao: [mat, ao, 0.0, flash],
        };
        // Weathered carved block courses
        let rows = (w.def.row_bottom - w.def.row_top + 1).max(1);
        let rh = (y1 - y0) / rows as f32;
        for r in 0..rows {
            let ry0 = y0 + r as f32 * rh;
            let ry1 = ry0 + rh - 2.0;
            let col = if r % 2 == 0 { stone_mid } else { stone_dark };
            mesh.push_quad(
                mk(vec2(x0 + 1.0, ry0 + 1.0), col, 1.0, 0.94),
                mk(vec2(x1 - 1.0, ry0 + 1.0), stone_dark, 1.0, 0.86),
                mk(vec2(x1 - 1.0, ry1), stone_dark, 1.0, 0.82),
                mk(vec2(x0 + 1.0, ry1), col, 1.0, 0.92),
            );
        }
        // Moss patches hinting it's distinct & breakable
        mesh.push_disc(vec2(x0 + 9.0, y0 + 18.0), 8.0, 4.5, 6, moss, 2.0, 0.96, flash);
        mesh.push_disc(vec2(x1 - 10.0, cy + 20.0), 7.5, 4.0, 6, moss, 2.0, 0.94, flash);

        // Progressive crack fissures (`hp == 3` subtle hairline, `2` deeper, `1` wide fractures)
        let dmg = (w.def.max_hp - w.hp).max(0);
        let crack_w = 1.6 + dmg as f32 * 1.4;
        mesh.push_beveled_limb(vec2(x0 + 4.0, cy - 28.0), vec2(cx + 2.0, cy - 4.0), crack_w, crack_w * 0.7, void_crack, 4.0, 0.25, flash);
        mesh.push_beveled_limb(vec2(cx + 2.0, cy - 4.0), vec2(x1 - 6.0, cy + 24.0), crack_w * 0.8, crack_w * 0.5, void_crack, 4.0, 0.25, flash);
        if dmg >= 1 {
            mesh.push_beveled_limb(vec2(cx, cy - 8.0), vec2(x0 + 6.0, cy + 32.0), crack_w * 0.9, crack_w * 0.4, void_crack, 4.0, 0.25, flash);
            mesh.push_beveled_limb(vec2(x1 - 4.0, y0 + 12.0), vec2(cx - 2.0, cy - 16.0), crack_w * 0.7, crack_w * 0.4, void_crack, 4.0, 0.25, flash);
        }
        if dmg >= 2 {
            mesh.push_beveled_limb(vec2(x0 + 3.0, y0 + 28.0), vec2(x1 - 5.0, y1 - 16.0), crack_w * 1.1, crack_w * 0.6, void_crack, 4.0, 0.25, flash);
        }
    }

    // 4. Destructible Props (CeramicUrn, MossCrystal, RosaryReliquary)
    for p in &ia.props {
        if p.broken {
            continue;
        }
        let cx = p.aabb.center_x();
        let fy = p.aabb.bottom();
        match p.def.kind {
            PropKind::CeramicUrn => {
                mesh.push_disc(vec2(cx, fy - 11.0), 11.0, 11.5, 8, clay, 1.0, 0.96, 0.0);
                mesh.push_beveled_limb(vec2(cx, fy - 20.0), vec2(cx, fy - 27.0), 5.8, 7.2, clay, 1.0, 1.0, 0.0);
                mesh.push_beveled_limb(vec2(cx - 8.0, fy - 27.0), vec2(cx + 8.0, fy - 27.0), 2.2, 2.2, bronze, 3.0, 1.0, 0.0);
            }
            PropKind::MossCrystal => {
                mesh.push_disc(vec2(cx, fy - 5.0), 12.0, 5.5, 6, stone_dark, 1.0, 0.90, 0.0);
                mesh.push_beveled_blade(vec2(cx - 3.0, fy - 6.0), vec2(cx - 10.0, fy - 28.0), 5.0, 0.6, crystal_teal, 3.0, 1.0, 0.0);
                mesh.push_beveled_blade(vec2(cx + 2.0, fy - 6.0), vec2(cx + 5.0, fy - 33.0), 5.6, 0.6, crystal_hi, 4.0, 1.0, 0.0);
                mesh.push_beveled_blade(vec2(cx + 7.0, fy - 5.0), vec2(cx + 13.0, fy - 20.0), 4.0, 0.5, crystal_teal, 3.0, 0.96, 0.0);
            }
            PropKind::RosaryReliquary => {
                mesh.push_beveled_limb(vec2(cx, fy), vec2(cx, fy - 38.0), 2.8, 1.8, iron_dark, 0.0, 0.94, 0.0);
                mesh.push_beveled_limb(vec2(cx - 10.0, fy - 30.0), vec2(cx + 10.0, fy - 30.0), 2.0, 2.0, bronze, 3.0, 1.0, 0.0);
                for i in -1i32..=1 {
                    let bx = cx + i as f32 * 6.5;
                    let by = fy - 22.0 + (i.abs() as f32) * 3.0;
                    mesh.push_disc(vec2(bx, by), 4.2, 4.2, 6, crimson, 4.0, 1.0, 0.0);
                }
            }
        }
    }

    // 5. Ancient Lore Tablets (carved stone stele with pulsing pale-gold runes)
    for t in &ia.tablets {
        let tx = t.x;
        let fy = t.floor_y;
        mesh.push_disc(vec2(tx, fy - 4.0), 20.0, 6.0, 6, stone_dark, 1.0, 0.90, 0.0);
        mesh.push_beveled_limb(vec2(tx, fy - 4.0), vec2(tx, fy - 44.0), 15.0, 12.0, stone_mid, 1.0, 0.98, 0.0);
        mesh.push_disc(vec2(tx, fy - 44.0), 12.0, 7.0, 7, stone_mid, 1.0, 1.0, 0.0);
        // Subtle glowing ancient runes
        for r in 0..3 {
            let ry = fy - 36.0 + r as f32 * 9.0;
            let hw = if r == 1 { 8.0 } else { 5.5 };
            mesh.push_beveled_limb(vec2(tx - hw, ry), vec2(tx + hw, ry), 1.3, 1.3, rune_glow, 4.0, 1.0, 0.0);
        }
    }
}

/// Renders contact shadows, glowing **CurrencyPickup** beads, lever/crystal/tablet ambient glows,
/// and the minimalist `INSPECT [W / Up]` prompt above nearby Lore Tablets.
pub fn draw_interactables_overlays(
    ia: &RoomInteractables,
    nearby_tablet_id: Option<&str>,
    prompt_alpha: f32,
    time_sec: f32,
    tex: &GameTextures,
) {
    // Contact shadows & crystal/tablet glows
    for p in &ia.props {
        if p.broken {
            continue;
        }
        draw_ellipse(p.aabb.center_x(), p.aabb.bottom() + 1.0, 14.0, 3.2, 0.0, Color::new(0.0, 0.0, 0.0, 0.45));
        if p.def.kind == PropKind::MossCrystal {
            draw_texture_ex(
                &tex.radial_glow,
                p.aabb.center_x() - 34.0,
                p.aabb.center_y() - 34.0,
                Color::new(0.32, 0.92, 0.80, 0.28 + 0.08 * (time_sec * 3.0).sin()),
                DrawTextureParams {
                    dest_size: Some(vec2(68.0, 68.0)),
                    ..Default::default()
                },
            );
        } else if p.def.kind == PropKind::RosaryReliquary {
            draw_texture_ex(
                &tex.radial_glow,
                p.aabb.center_x() - 32.0,
                p.aabb.center_y() - 32.0,
                Color::new(0.95, 0.28, 0.36, 0.30 + 0.08 * (time_sec * 3.4).sin()),
                DrawTextureParams {
                    dest_size: Some(vec2(64.0, 64.0)),
                    ..Default::default()
                },
            );
        }
    }

    for l in &ia.levers {
        if !l.triggered {
            let p = 0.22 + 0.12 * (time_sec * 4.0).sin();
            draw_texture_ex(
                &tex.radial_glow,
                l.aabb.center_x() - 28.0,
                l.aabb.top() - 24.0,
                Color::new(1.0, 0.84, 0.42, p),
                DrawTextureParams {
                    dest_size: Some(vec2(56.0, 56.0)),
                    ..Default::default()
                },
            );
        }
    }

    for t in &ia.tablets {
        let pulse = 0.24 + 0.10 * (time_sec * 2.2).sin();
        draw_texture_ex(
            &tex.radial_glow,
            t.x - 42.0,
            t.floor_y - 68.0,
            Color::new(0.96, 0.88, 0.60, pulse),
            DrawTextureParams {
                dest_size: Some(vec2(84.0, 84.0)),
                ..Default::default()
            },
        );
        if nearby_tablet_id == Some(t.id) && prompt_alpha > 0.02 {
            let bob = (time_sec * 3.4).sin() * 2.2;
            let py = t.floor_y - 66.0 + bob;
            let label = "INSPECT [W / Up]";
            let m = measure_text(label, None, 15, 1.0);
            let pill_w = m.width + 18.0;
            draw_rectangle(
                t.x - pill_w * 0.5,
                py - 15.0,
                pill_w,
                21.0,
                Color::new(0.02, 0.03, 0.04, 0.78 * prompt_alpha),
            );
            draw_rectangle_lines(
                t.x - pill_w * 0.5,
                py - 15.0,
                pill_w,
                21.0,
                1.2,
                Color::new(0.96, 0.88, 0.68, 0.72 * prompt_alpha),
            );
            draw_text(
                label,
                t.x - m.width * 0.5,
                py,
                15.0,
                Color::new(0.99, 0.96, 0.88, 0.96 * prompt_alpha),
            );
        }
    }

    // Gleaming physical Rosary / Currency beads
    for p in &ia.pickups {
        if !p.active {
            continue;
        }
        draw_texture_ex(
            &tex.radial_glow,
            p.x - 16.0,
            p.y - 16.0,
            Color::new(1.0, 0.30, 0.40, 0.48),
            DrawTextureParams {
                dest_size: Some(vec2(32.0, 32.0)),
                ..Default::default()
            },
        );
        draw_circle(p.x, p.y, 4.6, Color::new(0.88, 0.16, 0.26, 1.0));
        draw_circle(p.x - 1.4, p.y - 1.4, 1.6, Color::new(1.0, 0.74, 0.78, 0.95));
    }
}
