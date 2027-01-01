use std::f32::consts::PI;

use macroquad::prelude::*;

use crate::enemy::{Enemy, EnemyKind, EnemyState};

use super::player::solve_two_bone_ik;
use super::player_pbr::{CharMeshBuilder, CharVertex};
use super::textures::GameTextures;

/// Builds realistic dark-fantasy multi-material PBR geometry for all active combat enemies
/// (Moss Stalker, Spore Wasp, Mossbound Husk) into a single reusable zero-allocation stream buffer.
pub fn build_enemies_pbr_mesh(mesh: &mut CharMeshBuilder, enemies: &[Enemy], time_sec: f32) {
    mesh.clear();

    for e in enemies {
        if !e.alive || matches!(e.state, EnemyState::Dead) || e.kind == EnemyKind::PogoOrb {
            continue;
        }
        let flash = if e.hit_flash_timer > 0.0 { 1.0 } else { 0.0 };
        let jolt = if flash > 0.5 {
            (e.hit_flash_timer * 180.0).sin() * 2.4
        } else {
            0.0
        };
        let cx = e.aabb.center_x() + jolt;
        let cy = e.aabb.center_y();
        let bottom = e.aabb.bottom();
        let f = if e.dir < 0 { -1.0f32 } else { 1.0f32 };
        let tele = e.telegraph_progress().unwrap_or(0.0);
        let atk = e.attack_progress().unwrap_or(0.0);

        match e.kind {
            EnemyKind::MossStalker => build_moss_stalker(mesh, e, cx, cy, bottom, f, tele, atk, flash),
            EnemyKind::SporeWasp => build_spore_wasp(mesh, e, cx, cy, f, time_sec, flash),
            EnemyKind::MossboundHusk => build_mossbound_husk(mesh, e, cx, bottom, f, tele, atk, flash),
            EnemyKind::PogoOrb => {}
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn build_moss_stalker(
    mesh: &mut CharMeshBuilder,
    e: &Enemy,
    cx: f32,
    cy: f32,
    bottom: f32,
    f: f32,
    tele: f32,
    atk: f32,
    flash: f32,
) {
    let chitin_dark = [0.14, 0.17, 0.20, 1.0];
    let chitin_mid = [0.23, 0.28, 0.32, 1.0];
    let moss_deep = [0.17, 0.38, 0.22, 1.0];
    let moss_hi = [0.28, 0.56, 0.30, 1.0];
    let bone = [0.82, 0.77, 0.67, 1.0];
    let eye_col = if tele > 0.01 || atk > 0.01 {
        [1.0, 0.38, 0.24, 1.0]
    } else {
        [0.98, 0.80, 0.36, 1.0]
    };

    let crouch = tele * 6.5 - atk * 2.0;
    let body_y = cy + 1.0 + crouch;
    let lunge_stretch = atk * 6.0;
    let stride = if matches!(e.state, EnemyState::Patrol) {
        (e.bob_phase * 4.5).sin() * 5.0
    } else if atk > 0.01 {
        6.0
    } else {
        0.0
    };

    // 6 articulated chitin legs (3 far, 3 near)
    for layer in 0i32..2 {
        let col = if layer == 0 { chitin_dark } else { chitin_mid };
        let ao = if layer == 0 { 0.70 } else { 0.96 };
        let y_off = if layer == 0 { -1.5 } else { 1.0 };
        for i in -1i32..=1 {
            let fi = i as f32;
            let hip = vec2(cx + fi * 9.5, body_y + 3.0 + y_off);
            let step_sgn = if (i + layer).rem_euclid(2) == 0 { 1.0 } else { -1.0 };
            let foot = vec2(cx + fi * 13.0 + stride * step_sgn - f * tele * 3.0, bottom);
            let knee = solve_two_bone_ik(hip, foot, 9.5, 9.5, fi.signum().max(0.4) * f);
            mesh.push_beveled_limb(hip, knee, 2.3, 1.6, col, 0.0, ao, flash);
            mesh.push_beveled_limb(knee, foot, 1.6, 1.0, col, 0.0, ao, flash);
        }
    }

    // Segmented obsidian carapace
    mesh.push_disc(vec2(cx - f * 4.0, body_y + 1.0), 16.5 + lunge_stretch * 0.4, 10.5 - crouch * 0.35, 8, chitin_dark, 0.0, 0.92, flash);
    mesh.push_disc(vec2(cx - f * 1.0, body_y - 1.5), 14.5 + lunge_stretch * 0.3, 8.8 - crouch * 0.25, 8, chitin_mid, 0.0, 1.0, flash);
    // Overlapping dorsal ridge plates
    for s in 0..3 {
        let tx = cx - f * (10.0 - s as f32 * 6.5);
        mesh.push_beveled_limb(
            vec2(tx, body_y - 8.5 + s as f32 * 0.8),
            vec2(tx + f * 3.0, body_y + 5.5),
            2.2,
            1.6,
            chitin_mid,
            0.0,
            0.94,
            flash,
        );
    }

    // Layered moss crest along spine
    let ml = [
        vec2(cx - f * 15.0, body_y - 6.0),
        vec2(cx - f * 6.0, body_y - 10.5),
        vec2(cx + f * 3.0, body_y - 9.0),
    ];
    let mr = [
        vec2(cx - f * 14.0, body_y - 1.5),
        vec2(cx - f * 5.0, body_y - 4.5),
        vec2(cx + f * 4.0, body_y - 3.5),
    ];
    mesh.push_cloth_strip(&ml, &mr, moss_deep, 0.95, flash, false);
    mesh.push_disc(vec2(cx - f * 7.0, body_y - 9.5), 5.0, 3.0, 6, moss_hi, 2.0, 0.98, flash);
    mesh.push_disc(vec2(cx + f * 1.0, body_y - 9.0), 4.0, 2.6, 6, moss_deep, 2.0, 0.95, flash);

    // Weathered bone brow horn & snapping mandibles
    let head = vec2(cx + f * (13.0 + lunge_stretch * 0.5), body_y + 1.5);
    let horn_pts = [
        head + vec2(-f * 3.0, -4.5),
        head + vec2(f * 3.0, -9.5),
        head + vec2(f * 8.5, -12.0),
    ];
    let horn_r = [3.0, 2.0, 0.5];
    mesh.push_tapered_horn(&horn_pts, &horn_r, bone, 1.0, 1.0, flash);
    mesh.push_beveled_blade(
        head + vec2(f * 1.0, 4.5),
        head + vec2(f * (11.5 + atk * 5.0), 1.5 - atk * 2.0),
        2.1,
        0.35,
        bone,
        1.0,
        0.96,
        flash,
    );

    // Glowing stalker eye (flares crimson-amber during telegraph/lunge)
    mesh.push_disc(head + vec2(f * 2.2, -1.0), 2.8 + tele * 0.9, 2.4 + tele * 0.6, 6, eye_col, 4.0, 1.0, flash);
}

fn build_spore_wasp(
    mesh: &mut CharMeshBuilder,
    e: &Enemy,
    cx: f32,
    cy: f32,
    f: f32,
    time_sec: f32,
    flash: f32,
) {
    let chitin_dark = [0.14, 0.17, 0.21, 1.0];
    let chitin_mid = [0.25, 0.30, 0.36, 1.0];
    let spore_gold = [0.82, 0.72, 0.32, 1.0];
    let moss = [0.28, 0.58, 0.34, 1.0];
    let bone = [0.86, 0.81, 0.72, 1.0];
    let steel = [0.78, 0.84, 0.88, 1.0];
    let wing_col = [0.82, 0.95, 0.88, 0.62];
    let eye_col = [0.95, 0.98, 0.56, 1.0];

    let flap = (time_sec * 44.0 + e.bob_phase).sin();

    // Translucent gossamer wings behind thorax
    let wing_root = vec2(cx - f * 2.0, cy - 5.0);
    let mk_w = |p: Vec2| CharVertex {
        pos: [p.x, p.y],
        normal: [0.0, 0.0, 1.0],
        uv: [0.5, 0.5],
        color: wing_col,
        mat_ao: [4.0, 1.0, 0.0, flash],
    };
    mesh.push_tri(
        mk_w(wing_root),
        mk_w(wing_root + vec2(-f * 15.0, -14.0 + flap * 9.0)),
        mk_w(wing_root + vec2(-f * 20.0, -3.0 + flap * 6.0)),
    );
    mesh.push_tri(
        mk_w(wing_root + vec2(-f * 2.0, 2.0)),
        mk_w(wing_root + vec2(-f * 12.0, -8.0 - flap * 7.0)),
        mk_w(wing_root + vec2(-f * 16.0, 2.0 - flap * 5.0)),
    );

    // Banded spore abdomen & steel stinger
    let abd = vec2(cx - f * 9.0, cy + 3.5);
    mesh.push_beveled_blade(
        abd + vec2(-f * 6.0, 1.0),
        abd + vec2(-f * 17.5, 6.5),
        2.5,
        0.2,
        steel,
        3.0,
        1.0,
        flash,
    );
    mesh.push_disc(abd, 10.5, 7.2, 8, chitin_dark, 0.0, 0.90, flash);
    mesh.push_beveled_limb(abd + vec2(-f * 2.0, -6.2), abd + vec2(-f * 1.5, 6.2), 2.1, 1.8, spore_gold, 2.0, 0.96, flash);
    mesh.push_beveled_limb(abd + vec2(f * 3.5, -5.8), abd + vec2(f * 3.5, 5.8), 1.8, 1.6, moss, 2.0, 0.96, flash);

    // Armored thorax + bone mask face
    let thorax = vec2(cx + f * 4.5, cy - 0.5);
    mesh.push_disc(thorax, 8.8, 8.0, 8, chitin_mid, 0.0, 1.0, flash);
    // Tiny tucked legs underneath
    for s in 0..2 {
        let lx = thorax.x - f * (2.0 + s as f32 * 4.5);
        mesh.push_beveled_limb(vec2(lx, cy + 5.5), vec2(lx - f * 2.5, cy + 12.5), 1.3, 0.8, chitin_dark, 0.0, 0.82, flash);
    }
    let head = vec2(cx + f * 12.0, cy - 2.0);
    mesh.push_disc(head, 5.8, 6.2, 7, bone, 1.0, 1.0, flash);
    mesh.push_disc(head + vec2(f * 2.5, 0.2), 2.4, 2.8, 6, eye_col, 4.0, 1.0, flash);
}

#[allow(clippy::too_many_arguments)]
fn build_mossbound_husk(
    mesh: &mut CharMeshBuilder,
    e: &Enemy,
    cx: f32,
    bottom: f32,
    f: f32,
    tele: f32,
    atk: f32,
    flash: f32,
) {
    let chitin_dark = [0.14, 0.17, 0.21, 1.0];
    let chitin_mid = [0.25, 0.30, 0.36, 1.0];
    let moss_drape = [0.20, 0.42, 0.25, 1.0];
    let bone = [0.84, 0.79, 0.69, 1.0];
    let bone_shade = [0.68, 0.63, 0.54, 1.0];
    let steel = [0.78, 0.83, 0.88, 1.0];
    let eye_void = [0.02, 0.02, 0.03, 1.0];
    let eye_glint = if tele > 0.01 || atk > 0.01 {
        [1.0, 0.46, 0.26, 1.0]
    } else {
        [0.98, 0.82, 0.44, 1.0]
    };

    let stride = if matches!(e.state, EnemyState::Patrol) {
        (e.bob_phase * 2.2).sin() * 5.0
    } else {
        0.0
    };
    let lean = -f * tele * 6.5 + f * atk * 11.0;

    let pelvis = vec2(cx + lean * 0.25, bottom - 23.0 + tele * 3.0);
    let chest = pelvis + vec2(lean * 0.55, -16.5);
    let head = chest + vec2(lean * 0.35 + f * 2.5, -13.0);

    // Heavy armored legs (2-bone IK)
    let foot_far = vec2(cx + f * 9.5 + stride, bottom);
    let foot_near = vec2(cx - f * 9.5 - stride, bottom);
    let knee_far = solve_two_bone_ik(pelvis + vec2(f * 5.0, 2.0), foot_far, 13.0, 13.0, f);
    let knee_near = solve_two_bone_ik(pelvis + vec2(-f * 5.0, 2.0), foot_near, 13.0, 13.0, f);

    mesh.push_beveled_limb(pelvis + vec2(f * 5.0, 2.0), knee_far, 5.2, 3.8, chitin_dark, 0.0, 0.72, flash);
    mesh.push_beveled_limb(knee_far, foot_far, 4.0, 2.6, chitin_dark, 0.0, 0.68, flash);
    mesh.push_beveled_limb(pelvis + vec2(-f * 5.0, 2.0), knee_near, 5.6, 4.0, chitin_mid, 0.0, 0.96, flash);
    mesh.push_beveled_limb(knee_near, foot_near, 4.3, 2.8, chitin_mid, 0.0, 0.94, flash);
    mesh.push_disc(knee_near, 3.8, 3.6, 6, bone_shade, 1.0, 0.96, flash);

    // Massive obsidian chest cuirass & shoulder pauldrons
    mesh.push_beveled_limb(pelvis, chest, 9.5, 13.5, chitin_dark, 0.0, 0.94, flash);
    mesh.push_beveled_limb(pelvis + vec2(0.0, -3.0), chest + vec2(0.0, -2.0), 7.5, 11.2, chitin_mid, 0.0, 1.0, flash);
    mesh.push_disc(chest + vec2(-f * 9.5, -2.5), 7.5, 6.2, 7, chitin_mid, 0.0, 1.0, flash);
    mesh.push_disc(chest + vec2(f * 8.5, -2.0), 6.2, 5.2, 7, chitin_dark, 0.0, 0.80, flash);

    // Tattered mossy mantle drape over back/shoulders
    let dl = [
        chest + vec2(-f * 13.0, -4.5),
        chest + vec2(-f * 16.5, 10.0),
        chest + vec2(-f * 14.0, 26.0),
    ];
    let dr = [
        chest + vec2(f * 5.0, -4.5),
        chest + vec2(f * 1.5, 9.5),
        chest + vec2(-f * 2.0, 24.0),
    ];
    mesh.push_cloth_strip(&dl, &dr, moss_drape, 0.94, flash, true);

    // Weathered horned bone skull-helm
    let h_far = [
        head + vec2(f * 5.0, -5.0),
        head + vec2(f * 9.0, -11.5),
        head + vec2(f * 7.0, -17.5),
    ];
    let h_near = [
        head + vec2(-f * 5.0, -5.0),
        head + vec2(-f * 9.5, -12.0),
        head + vec2(-f * 7.0, -18.5),
    ];
    mesh.push_tapered_horn(&h_far, &[3.8, 2.7, 0.6], bone_shade, 1.0, 0.88, flash);
    mesh.push_tapered_horn(&h_near, &[4.2, 3.0, 0.6], bone, 1.0, 1.0, flash);
    mesh.push_disc(head, 9.8, 8.8, 8, bone, 1.0, 1.0, flash);
    mesh.push_disc(head + vec2(f * 4.0, 1.0), 2.8, 3.4, 6, eye_void, 4.0, 0.25, flash);
    mesh.push_disc(head + vec2(f * 4.3, 1.0), 1.4, 1.6, 5, eye_glint, 4.0, 1.0, flash);

    // Articulated weapon arm wielding heavy forged bone-cleaver
    let shoulder = chest + vec2(-f * 7.5, -1.0);
    let weap_ang = if tele > 0.01 {
        // Raises high behind back during clear telegraph!
        if f > 0.0 {
            -PI * 0.72 - tele * 0.35
        } else {
            -PI * 0.28 + tele * 0.35
        }
    } else if atk > 0.01 {
        // Sweeps heavily forward across the player's height
        let sweep = -1.25 + atk * 1.95;
        if f > 0.0 { sweep } else { PI - sweep }
    } else {
        // Calm low sentinel carry
        if f > 0.0 { 0.72 } else { PI - 0.72 }
    };
    let wdir = vec2(weap_ang.cos(), weap_ang.sin());
    let hand = shoulder + wdir * 16.5;
    let elbow = solve_two_bone_ik(shoulder, hand, 12.0, 11.5, -f);
    mesh.push_beveled_limb(shoulder, elbow, 4.0, 3.0, chitin_mid, 0.0, 1.0, flash);
    mesh.push_beveled_limb(elbow, hand, 3.3, 2.5, chitin_mid, 0.0, 1.0, flash);

    let blade_tip = hand + wdir * 38.0;
    let hilt_end = hand - wdir * 8.0;
    mesh.push_beveled_limb(hilt_end, hand + wdir * 4.0, 2.2, 2.6, chitin_dark, 0.0, 0.90, flash);
    mesh.push_beveled_blade(hand + wdir * 4.0, blade_tip, 5.8, 1.0, steel, 3.0, 1.0, flash);
    mesh.push_disc(hand, 3.4, 3.2, 6, chitin_mid, 0.0, 1.0, flash);
}

/// Renders contact shadows, Bell-Lanterns (`PogoOrb`), telegraph warning glints, cleave arcs,
/// hit-flash radial glows, health pips, and optional debug hitboxes.
pub fn draw_enemies_overlays(
    enemies: &[Enemy],
    time_sec: f32,
    tex: &GameTextures,
    show_hitboxes: bool,
) {
    for e in enemies {
        if !e.alive || matches!(e.state, EnemyState::Dead) {
            continue;
        }
        let flash = e.hit_flash_timer > 0.0;
        let cx = e.aabb.center_x();
        let cy = e.aabb.center_y();
        let puff = if flash { 1.12 } else { 1.0 };

        if flash {
            let fa = (e.hit_flash_timer / 0.12).clamp(0.0, 1.0) * 0.72;
            draw_texture_ex(
                &tex.radial_glow,
                cx - 48.0,
                cy - 48.0,
                Color::new(1.0, 1.0, 1.0, fa),
                DrawTextureParams {
                    dest_size: Some(vec2(96.0, 96.0)),
                    ..Default::default()
                },
            );
        }

        match e.kind {
            EnemyKind::PogoOrb => {
                // Taut shimmering silk suspension tether up to ceiling arch
                draw_line(cx, 68.0, cx, cy - 17.0, 1.5, Color::new(0.92, 0.90, 0.84, 0.36));

                let pulse =
                    (1.0 + e.pulse_timer * 2.0 + (time_sec * 3.1 + e.bob_phase).sin() * 0.05) * puff;
                let bloom_sz = 128.0 * pulse;
                draw_texture_ex(
                    &tex.radial_glow,
                    cx - bloom_sz * 0.5,
                    cy - bloom_sz * 0.5,
                    if flash {
                        Color::new(1.0, 0.98, 0.94, 0.72)
                    } else {
                        Color::new(1.0, 0.68, 0.34, 0.44)
                    },
                    DrawTextureParams {
                        dest_size: Some(vec2(bloom_sz, bloom_sz)),
                        ..Default::default()
                    },
                );

                let bronze = if flash { WHITE } else { Color::new(0.24, 0.19, 0.14, 1.0) };
                let bronze_hi = if flash { WHITE } else { Color::new(0.62, 0.49, 0.32, 1.0) };
                draw_ellipse(cx, cy - 13.0, 13.0 * puff, 6.0 * puff, 0.0, bronze);
                draw_line(cx - 12.0 * puff, cy - 12.0, cx + 12.0 * puff, cy - 12.0, 2.0, bronze_hi);
                draw_circle(cx, cy - 19.0, 3.5 * puff, bronze_hi);

                let core_r = 13.0 * pulse;
                draw_circle(
                    cx,
                    cy,
                    core_r,
                    if flash { WHITE } else { Color::new(1.0, 0.72, 0.36, 0.98) },
                );
                draw_circle(
                    cx,
                    cy - 2.0,
                    core_r * 0.55,
                    if flash { WHITE } else { Color::new(1.0, 0.95, 0.78, 1.0) },
                );
                draw_circle_lines(cx, cy, core_r + 2.5, 1.8, bronze_hi);
                draw_triangle(
                    vec2(cx - 4.0 * puff, cy + core_r + 1.0),
                    vec2(cx + 4.0 * puff, cy + core_r + 1.0),
                    vec2(cx, cy + core_r + 8.0 * puff),
                    bronze_hi,
                );
            }
            EnemyKind::MossStalker | EnemyKind::MossboundHusk => {
                let sw = if e.kind == EnemyKind::MossboundHusk { 26.0 } else { 20.0 };
                draw_ellipse(
                    cx,
                    e.aabb.bottom() + 1.0,
                    sw,
                    4.2,
                    0.0,
                    Color::new(0.0, 0.0, 0.0, 0.52),
                );

                // Telegraph glinting warning star + pulse ring
                if let Some(tp) = e.telegraph_progress() {
                    let f = e.dir as f32;
                    let gx = cx + f * (if e.kind == EnemyKind::MossboundHusk { 8.0 } else { 14.0 });
                    let gy = e.aabb.top() - 8.0;
                    let r = 8.0 + (1.0 - tp) * 18.0;
                    draw_circle_lines(gx, gy, r, 1.8, Color::new(1.0, 0.52, 0.28, (1.0 - tp * 0.4).clamp(0.2, 0.95)));
                    draw_texture_ex(
                        &tex.radial_glow,
                        gx - 28.0,
                        gy - 28.0,
                        Color::new(1.0, 0.62, 0.30, 0.65 * tp),
                        DrawTextureParams {
                            dest_size: Some(vec2(56.0, 56.0)),
                            ..Default::default()
                        },
                    );
                    let ray = 10.0 + (tp * PI).sin() * 14.0;
                    let sc = Color::new(1.0, 0.96, 0.84, 0.95);
                    draw_line(gx - ray, gy, gx + ray, gy, 2.2, sc);
                    draw_line(gx, gy - ray, gx, gy + ray, 2.2, sc);
                }

                // Active Husk cleave smear arc
                if e.kind == EnemyKind::MossboundHusk {
                    if let Some(ap) = e.attack_progress() {
                        let f = e.dir as f32;
                        let a = (1.0 - ap).clamp(0.0, 1.0);
                        let arc_x = cx + f * 26.0;
                        let arc_y = cy + 2.0;
                        draw_triangle(
                            vec2(arc_x - f * 12.0, arc_y - 26.0),
                            vec2(arc_x + f * 28.0, arc_y + 4.0),
                            vec2(arc_x + f * 6.0, arc_y + 24.0),
                            Color::new(0.95, 0.88, 0.72, a * 0.46),
                        );
                    }
                }
            }
            EnemyKind::SporeWasp => {
                // Soft bioluminescent spore aura
                draw_texture_ex(
                    &tex.radial_glow,
                    cx - 32.0,
                    cy - 32.0,
                    Color::new(0.68, 0.94, 0.56, 0.24),
                    DrawTextureParams {
                        dest_size: Some(vec2(64.0, 64.0)),
                        ..Default::default()
                    },
                );
            }
        }

        // Subtle health pips above damaged combat enemies
        if e.is_combat_enemy() && e.hp < e.max_hp {
            let pip_gap = 8.5;
            let start_x = cx - ((e.max_hp - 1) as f32 * pip_gap) * 0.5;
            for i in 0..e.max_hp {
                let px = start_x + i as f32 * pip_gap;
                let col = if i < e.hp {
                    Color::new(0.96, 0.34, 0.44, 0.95)
                } else {
                    Color::new(0.16, 0.18, 0.24, 0.82)
                };
                draw_circle(px, e.aabb.top() - 9.0, 2.6, col);
            }
        }

        if show_hitboxes {
            draw_rectangle_lines(e.aabb.x, e.aabb.y, e.aabb.w, e.aabb.h, 1.5, LIME);
            if let Some(ab) = e.attack_hitbox() {
                draw_rectangle_lines(ab.x, ab.y, ab.w, ab.h, 2.0, ORANGE);
            }
        }
    }
}
