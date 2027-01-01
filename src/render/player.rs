use std::f32::consts::{FRAC_PI_2, PI};

use macroquad::prelude::*;

use crate::player::fsm::{ActionState, LocomotionState, SlashDir};
use crate::player::Player;
use crate::vfx::verlet::{VerletCape, CAPE_NODES, TAIL_NODES, THREAD_NODES};

use super::player_pbr::{CharMeshBuilder, CharVertex};
use super::textures::GameTextures;

/// Decoupled snapshot boundary connecting 120Hz physics/FSM to the realistic PBR Silk Knight renderer.
#[derive(Debug, Clone)]
pub struct PlayerVisualSnapshot {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub facing: i8,
    pub scale_x: f32,
    pub scale_y: f32,
    pub lean_angle: f32,
    pub run_cycle: f32,
    pub locomotion: LocomotionState,
    #[allow(dead_code)]
    pub action: ActionState,
    pub flash_white: bool,
    pub invuln_blink: bool,
    pub slash_dir: SlashDir,
    pub slash_progress: Option<f32>,
    pub air_dash_ready: bool,
    pub bind_flash: f32,
    pub run_blend: f32,
    pub air_blend: f32,
    pub wall_blend: f32,
    pub dash_blend: f32,
    pub mantle_blend: f32,
    pub mantle_progress: f32,
    pub bind_blend: f32,
    pub bind_progress: f32,
    pub rest_blend: f32,
    pub death_progress: f32,
    pub skid_blend: f32,
    pub breath_phase: f32,
    pub slash_anticipation: f32,
}

impl PlayerVisualSnapshot {
    pub fn from_player(p: &Player) -> Self {
        let blink = p.invuln_timer > 0.0 && ((p.invuln_timer * 24.0) as i32 % 2 == 0);
        Self {
            x: p.aabb.x,
            y: p.aabb.y,
            w: p.aabb.w,
            h: p.aabb.h,
            facing: p.facing,
            scale_x: p.scale_x,
            scale_y: p.scale_y,
            lean_angle: p.lean_angle,
            run_cycle: p.run_cycle,
            locomotion: p.locomotion,
            action: p.action.clone(),
            flash_white: p.hit_flash_timer > 0.0,
            invuln_blink: blink,
            slash_dir: p.last_slash_dir,
            slash_progress: p.slash_arc_progress(),
            air_dash_ready: p.air_dash_available,
            bind_flash: p.bind_flash_timer,
            run_blend: p.run_blend,
            air_blend: p.air_blend,
            wall_blend: p.wall_blend,
            dash_blend: p.dash_blend,
            mantle_blend: p.mantle_blend,
            mantle_progress: p.mantle_progress,
            bind_blend: p.bind_blend,
            bind_progress: p.bind_progress,
            rest_blend: p.rest_blend,
            death_progress: p.death_progress,
            skid_blend: (p.skid_timer / 0.14).clamp(0.0, 1.0),
            breath_phase: p.breath_time,
            slash_anticipation: p.slash_anticipation,
        }
    }
}

/// Analytic law-of-cosines 2-bone IK solver (zero allocations, NaN-safe).
pub fn solve_two_bone_ik(root: Vec2, target: Vec2, l1: f32, l2: f32, bend_sign: f32) -> Vec2 {
    let delta = target - root;
    let raw_d = delta.length();
    if raw_d < 0.0001 || !raw_d.is_finite() {
        return root + vec2(0.0, l1);
    }
    let min_d = (l1 - l2).abs() + 0.05;
    let max_d = (l1 + l2) - 0.05;
    let d = raw_d.clamp(min_d, max_d);
    let dir = delta / raw_d;
    let perp = vec2(-dir.y, dir.x) * bend_sign.signum();

    let cos_a = ((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d)).clamp(-1.0, 1.0);
    let sin_a = (1.0 - cos_a * cos_a).max(0.0).sqrt();
    root + dir * (l1 * cos_a) + perp * (l1 * sin_a)
}

struct RigAnchors {
    base_x: f32,
    feet_y: f32,
    f: f32,
    sy: f32,
    pelvis: Vec2,
    waist: Vec2,
    chest: Vec2,
    neck: Vec2,
    head_c: Vec2,
    shoulder_near: Vec2,
    shoulder_far: Vec2,
    weapon_hand: Vec2,
    needle_angle: f32,
    needle_pommel: Vec2,
}

fn compute_rig(snap: &PlayerVisualSnapshot) -> RigAnchors {
    let base_x = snap.x + snap.w * 0.5;
    let feet_y = snap.y + snap.h;
    let f = snap.facing as f32;
    let sx = snap.scale_x;
    let sy = snap.scale_y;

    let idle_w = (1.0 - snap.run_blend) * (1.0 - snap.air_blend) * (1.0 - snap.dash_blend);
    let breath_bob = snap.breath_phase.sin() * 1.15 * idle_w;
    let run_bob = snap.run_cycle.sin().abs() * -3.2 * snap.run_blend;
    let bob = run_bob + breath_bob;
    let lean = snap.lean_angle * 18.0;

    let (antic_x, antic_y) = if snap.slash_anticipation > 0.01 {
        let pull = snap.slash_anticipation * 7.5;
        match snap.slash_dir {
            SlashDir::Right => (-pull, 1.6 * snap.slash_anticipation),
            SlashDir::Left => (pull, 1.6 * snap.slash_anticipation),
            SlashDir::Up => (0.0, pull * 0.85),
            SlashDir::Down => (0.0, -pull * 0.6),
        }
    } else {
        (0.0, 0.0)
    };

    let mantle_w = snap.mantle_blend.clamp(0.0, 1.0);
    let mantle_p = snap.mantle_progress.clamp(0.0, 1.0);
    let mantle_crouch = (1.0 - (mantle_p - 0.5).abs() * 2.0).max(0.0) * mantle_w;
    let mantle_lean = f * 4.5 * mantle_w;

    let rest_w = snap.rest_blend.clamp(0.0, 1.0);
    let pelvis = vec2(
        base_x + lean * 0.22 + antic_x * 0.15,
        feet_y - 23.0 * sy + bob + mantle_crouch * 2.5 + rest_w * 7.5,
    );
    let waist = pelvis + vec2(lean * 0.18 + mantle_lean * 0.35 + f * 1.2 * rest_w, -6.0 * sy + mantle_crouch * 1.2);
    let chest = waist + vec2(lean * 0.30 + antic_x * 0.35 + mantle_lean * 0.65 + f * 1.6 * rest_w, -9.0 * sy + antic_y * 0.35);
    let neck = chest + vec2(lean * 0.14 + antic_x * 0.20 + mantle_lean * 0.3 + f * 0.8 * rest_w, -4.8 * sy);
    let head_c = neck + vec2(lean * 0.18 + antic_x * 0.25 + f * (1.2 + rest_w * 1.4) + mantle_lean * 0.35, -5.8 * sy + antic_y * 0.25 + rest_w * 1.8);

    let shoulder_near = chest + vec2(-f * 3.8 * sx, 1.2);
    let shoulder_far = chest + vec2(f * 5.2 * sx, 1.6);

    // Weapon hand & Needle angle (idle heroic low-ready -> micro-anticipation coil -> slash lunge)
    let (weapon_hand, needle_angle) = if let Some(p) = snap.slash_progress {
        let p = p.clamp(0.0, 1.0);
        let swing = (0.5 - p) * 0.65;
        let ang = match snap.slash_dir {
            SlashDir::Right => swing,
            SlashDir::Left => PI - swing,
            SlashDir::Up => -FRAC_PI_2 + swing * f,
            SlashDir::Down => FRAC_PI_2 - swing * f,
        };
        let d = vec2(ang.cos(), ang.sin());
        let reach = 14.5 * (1.0 - p * 0.22);
        (shoulder_near + d * reach, ang)
    } else if snap.slash_anticipation > 0.01 {
        let back_ang = match snap.slash_dir {
            SlashDir::Right => PI - 0.55,
            SlashDir::Left => 0.55,
            SlashDir::Up => FRAC_PI_2 + f * 0.4,
            SlashDir::Down => -FRAC_PI_2 - f * 0.4,
        };
        let hand = shoulder_near + vec2(antic_x * 1.15 - f * 5.0, 4.0 + antic_y * 0.8);
        (hand, back_ang)
    } else {
        // Athletic poised low-guard angle inspired by Silk Knight concept art
        let idle_ang = if f > 0.0 { 0.42 } else { PI - 0.42 };
        let run_tilt = snap.run_blend * (-0.30 * f);
        let ang = idle_ang + run_tilt;
        let hand = shoulder_near
            + vec2(-f * (5.5 + snap.run_blend * 2.5), 7.8 - snap.air_blend * 2.5 + breath_bob * 0.4);
        (hand, ang)
    };

    let n_dir = vec2(needle_angle.cos(), needle_angle.sin());
    let needle_pommel = weapon_hand - n_dir * 8.5;

    RigAnchors {
        base_x,
        feet_y,
        f,
        sy,
        pelvis,
        waist,
        chest,
        neck,
        head_c,
        shoulder_near,
        shoulder_far,
        weapon_hand,
        needle_angle,
        needle_pommel,
    }
}

/// Computes the exact world position of the Needle's ring pommel for the 120Hz Verlet silk thread.
pub fn compute_needle_pommel(snap: &PlayerVisualSnapshot) -> Vec2 {
    compute_rig(snap).needle_pommel
}

/// Subtle warm hero backlight aura, contact shadow, and expanding Silk Bind ring (drawn before PBR mesh).
pub fn draw_player_aura(snap: &PlayerVisualSnapshot, tex: &GameTextures) {
    if snap.death_progress > 0.15 {
        return;
    }
    let base_x = snap.x + snap.w * 0.5;
    let feet_y = snap.y + snap.h;
    let f = snap.facing as f32;

    if snap.rest_blend > 0.15 {
        let rw = snap.rest_blend.clamp(0.0, 1.0);
        draw_texture_ex(
            &tex.radial_glow,
            base_x - 62.0,
            feet_y - 72.0,
            Color::new(1.0, 0.90, 0.64, 0.24 * rw),
            DrawTextureParams {
                dest_size: Some(vec2(124.0, 124.0)),
                ..Default::default()
            },
        );
    }

    draw_texture_ex(
        &tex.radial_glow,
        base_x - 46.0,
        feet_y - 74.0,
        Color::new(0.76, 0.90, 0.84, 0.12),
        DrawTextureParams {
            dest_size: Some(vec2(92.0, 92.0)),
            ..Default::default()
        },
    );

    if snap.bind_blend > 0.01 {
        let bp = snap.bind_progress.clamp(0.0, 1.0);
        let bw = snap.bind_blend.clamp(0.0, 1.0);
        let cy = feet_y - 26.0;
        let glow_r = 46.0 + bp * 38.0;
        draw_texture_ex(
            &tex.radial_glow,
            base_x - glow_r,
            cy - glow_r,
            Color::new(1.0, 0.98, 0.92, (0.28 + bp * 0.36) * bw),
            DrawTextureParams {
                dest_size: Some(vec2(glow_r * 2.0, glow_r * 2.0)),
                ..Default::default()
            },
        );
        // Tightening Silksong silk-cocoon arcs revolving around the Silk Knight
        let outer = 38.0 - bp * 10.0;
        let segs = 14;
        for strand in 0..2 {
            let phase = bp * std::f32::consts::TAU * 2.2 + strand as f32 * PI;
            for i in 0..segs {
                let t0 = i as f32 / segs as f32;
                let t1 = (i + 1) as f32 / segs as f32;
                let a0 = phase + t0 * PI * 1.25;
                let a1 = phase + t1 * PI * 1.25;
                let p0 = vec2(base_x + a0.cos() * outer, cy + a0.sin() * (outer * 1.15));
                let p1 = vec2(base_x + a1.cos() * outer, cy + a1.sin() * (outer * 1.15));
                draw_line(p0.x, p0.y, p1.x, p1.y, 2.2 * t1 + 0.5, Color::new(1.0, 0.97, 0.90, bw * t1 * 0.92));
            }
        }
    }

    if snap.bind_flash > 0.0 {
        let t = (snap.bind_flash / 0.45).clamp(0.0, 1.0);
        let r = 72.0 + (1.0 - t) * 58.0;
        draw_texture_ex(
            &tex.radial_glow,
            base_x - r,
            feet_y - 28.0 - r,
            Color::new(1.0, 0.98, 0.92, t * 0.55),
            DrawTextureParams {
                dest_size: Some(vec2(r * 2.0, r * 2.0)),
                ..Default::default()
            },
        );
        draw_circle_lines(
            base_x,
            feet_y - 26.0,
            26.0 + (1.0 - t) * 34.0,
            2.5 * t + 0.8,
            Color::new(1.0, 0.98, 0.94, t * 0.9),
        );
    }

    if snap.locomotion == LocomotionState::Grounded {
        draw_ellipse(
            base_x,
            feet_y + 1.0,
            16.5 * snap.scale_x,
            3.8,
            0.0,
            Color::new(0.0, 0.0, 0.0, 0.58),
        );
    }

    if snap.air_dash_ready && snap.locomotion != LocomotionState::Grounded {
        draw_circle(
            base_x - f * 12.0,
            feet_y - 42.0,
            2.8,
            Color::new(1.0, 0.54, 0.66, 0.90),
        );
    }
}

/// Builds the realistic dark-fantasy **Silk Knight** multi-material PBR mesh (zero allocations).
pub fn build_silk_knight_mesh(
    mesh: &mut CharMeshBuilder,
    snap: &PlayerVisualSnapshot,
    cape: &VerletCape,
) {
    mesh.clear();
    if snap.death_progress > 0.25 {
        return;
    }
    let r = compute_rig(snap);
    let f = r.f;
    let alpha = if snap.invuln_blink { 0.58 } else { 1.0 };
    let flash = if snap.flash_white { 1.0 } else { 0.0 };

    // Material color palettes matching the Silk Knight concept art
    let chitin_dark = [0.18, 0.22, 0.27, alpha];
    let chitin_mid = [0.29, 0.34, 0.40, alpha];
    let chitin_far = [0.15, 0.19, 0.24, alpha];
    let bone_ivory = [0.88, 0.83, 0.74, alpha];
    let bone_horn = [0.82, 0.76, 0.66, alpha];
    let cloak_main = [0.68, 0.16, 0.20, alpha];
    let cloak_deep = [0.46, 0.10, 0.14, alpha];
    let cowl_col = [0.74, 0.19, 0.23, alpha];
    let steel = [0.82, 0.86, 0.90, alpha];
    let hilt_dark = [0.20, 0.18, 0.17, alpha];
    let eye_void = [0.02, 0.02, 0.03, alpha];
    let silk_col = [0.96, 0.95, 0.92, alpha * 0.92];

    let mk_c = |p: Vec2, n: [f32; 3], u: f32, v: f32, col: [f32; 4], mat: f32, ao: f32| CharVertex {
        pos: [p.x, p.y],
        normal: n,
        uv: [u, v],
        color: col,
        mat_ao: [mat, ao, 0.0, flash],
    };

    // 1. Far trailing tattered crimson cloak layer (6-node Verlet tail)
        let mut tail_l = [Vec2::ZERO; TAIL_NODES];
        let mut tail_r = [Vec2::ZERO; TAIL_NODES];
    for i in 0..TAIL_NODES {
        let t = i as f32 / (TAIL_NODES - 1) as f32;
        let tan = if i == 0 {
            (cape.tail[1].pos - cape.tail[0].pos).normalize_or_zero()
        } else {
            (cape.tail[i].pos - cape.tail[i - 1].pos).normalize_or_zero()
        };
        let norm = vec2(-tan.y, tan.x);
        let hw = 6.0 * (1.0 - t * 0.35) + 1.8 * t;
        let mut pl = cape.tail[i].pos + norm * hw;
        let mut pr = cape.tail[i].pos - norm * hw;
        if snap.locomotion == LocomotionState::Grounded {
            pl.y = pl.y.min(r.feet_y + 2.5);
            pr.y = pr.y.min(r.feet_y + 2.5);
        }
        tail_l[i] = pl;
        tail_r[i] = pr;
    }
    mesh.push_cloth_strip(&tail_l, &tail_r, cloak_deep, 0.72, flash, true);

    // 1b. Primary Tattered Woven Crimson Cloak drawn BEHIND torso & legs so obsidian chitin armor pops!
    let mut cape_l = [Vec2::ZERO; CAPE_NODES];
    let mut cape_r = [Vec2::ZERO; CAPE_NODES];
    let flare = 1.0 + cape.billow() * 0.42;
    for i in 0..CAPE_NODES {
        let t = i as f32 / (CAPE_NODES - 1) as f32;
        let tan = if i == 0 {
            (cape.nodes[1].pos - cape.nodes[0].pos).normalize_or_zero()
        } else if i == CAPE_NODES - 1 {
            (cape.nodes[CAPE_NODES - 1].pos - cape.nodes[CAPE_NODES - 2].pos).normalize_or_zero()
        } else {
            (cape.nodes[i + 1].pos - cape.nodes[i - 1].pos).normalize_or_zero()
        };
        let norm = vec2(-tan.y, tan.x);
        // Wide flared shoulder mantle billowing cleanly behind the Silk Knight's armor
        let hw = (8.4 + t * 5.2) * flare;
        let mut pl = cape.nodes[i].pos + norm * hw;
        let mut pr = cape.nodes[i].pos - norm * hw;
        if snap.locomotion == LocomotionState::Grounded {
            pl.y = pl.y.min(r.feet_y + 2.5);
            pr.y = pr.y.min(r.feet_y + 2.5);
        }
        cape_l[i] = pl;
        cape_r[i] = pr;
    }
    mesh.push_cloth_strip(&cape_l, &cape_r, cloak_main, 0.94, flash, true);

    // Compute athletic hunter foot targets (planted accurately at `feet_y`)
    let stance = 9.0 + snap.run_blend * 2.5;
    let run_s = snap.run_cycle.sin();
    let run_c = snap.run_cycle.cos();
    let mantle_w = snap.mantle_blend.clamp(0.0, 1.0);
    let mantle_p = snap.mantle_progress.clamp(0.0, 1.0);
    let mut foot_far_target = vec2(
        r.base_x + f * stance * (1.0 - snap.dash_blend * 0.9) - run_s * 12.0 * snap.run_blend
            + f * 3.0 * snap.wall_blend
            + f * 6.0 * snap.skid_blend,
        r.feet_y - (run_c.max(0.0) * 5.5 * snap.run_blend)
            - 5.0 * snap.air_blend
            - 3.5 * snap.dash_blend,
    );
    let mut foot_near_target = vec2(
        r.base_x - f * (stance * 0.92) + run_s * 12.0 * snap.run_blend
            + f * 6.0 * snap.air_blend
            - f * 8.0 * snap.dash_blend
            - f * 4.5 * snap.skid_blend,
        r.feet_y - ((-run_c).max(0.0) * 5.5 * snap.run_blend)
            - 2.0 * snap.air_blend
            - 1.5 * snap.dash_blend,
    );
    if mantle_w > 0.01 {
        let lift = 1.0 - mantle_p;
        foot_far_target.x += f * (4.0 + 3.0 * mantle_p) * mantle_w;
        foot_far_target.y -= 10.0 * lift * mantle_w;
        foot_near_target.y -= 6.0 * lift * mantle_w;
    }
    let rest_w = snap.rest_blend.clamp(0.0, 1.0);
    if rest_w > 0.01 {
        foot_far_target = foot_far_target.lerp(vec2(r.base_x + f * 12.5, r.feet_y), rest_w);
        foot_near_target = foot_near_target.lerp(vec2(r.base_x + f * 6.5, r.feet_y), rest_w);
    }

    let thigh_len = 13.5 * r.sy;
    let shin_len = 13.5 * r.sy;
    let hip_far = r.pelvis + vec2(f * 3.5, 0.5);
    let hip_near = r.pelvis + vec2(-f * 3.5, 0.5);
    let knee_far = solve_two_bone_ik(hip_far, foot_far_target, thigh_len, shin_len, f);
    let knee_near = solve_two_bone_ik(hip_near, foot_near_target, thigh_len, shin_len, f);

    // 2. Far articulated chitin leg
    mesh.push_beveled_limb(hip_far, knee_far, 3.3, 2.3, chitin_far, 0.0, 0.70, flash);
    mesh.push_beveled_limb(knee_far, foot_far_target, 2.4, 1.5, chitin_far, 0.0, 0.66, flash);
    mesh.push_disc(knee_far, 2.2, 2.2, 6, chitin_mid, 0.0, 0.72, flash);
    // Clawed talon foot
    mesh.push_tri(
        mk_c(foot_far_target + vec2(0.0, -1.6), [0.0, -0.3, 0.95], 0.5, 0.0, chitin_far, 0.0, 0.68),
        mk_c(foot_far_target + vec2(f * 5.5, 0.4), [f * 0.6, 0.0, 0.8], 1.0, 1.0, chitin_far, 0.0, 0.65),
        mk_c(foot_far_target + vec2(-f * 2.4, 0.4), [-f * 0.6, 0.0, 0.8], 0.0, 1.0, chitin_far, 0.0, 0.65),
    );

    // 3. Far off-hand chitin arm (2-bone IK balancing reach, grips ledge lip during mantle)
    let base_off_hand = r.shoulder_far
        + vec2(
            f * (11.5 - snap.run_blend * 4.0) - run_s * 5.0 * snap.run_blend,
            9.5 - snap.air_blend * 4.5 + snap.dash_blend * 2.0,
        );
    let mantle_hand = r.shoulder_far + vec2(f * (12.0 - mantle_p * 4.0), -8.5 + mantle_p * 14.0);
    let bind_hand = r.chest + vec2(f * 3.5, 1.5);
    let off_hand_target = base_off_hand
        .lerp(mantle_hand, mantle_w)
        .lerp(bind_hand, snap.bind_blend.clamp(0.0, 1.0));
    let elbow_far = solve_two_bone_ik(r.shoulder_far, off_hand_target, 10.2, 9.8, -f);
    mesh.push_beveled_limb(r.shoulder_far, elbow_far, 2.3, 1.7, chitin_far, 0.0, 0.74, flash);
    mesh.push_beveled_limb(elbow_far, off_hand_target, 1.8, 1.3, chitin_far, 0.0, 0.72, flash);
    mesh.push_tri(
        mk_c(off_hand_target, [0.0, 0.0, 1.0], 0.5, 0.0, chitin_mid, 0.0, 0.76),
        mk_c(off_hand_target + vec2(f * 3.8, 2.4), [f * 0.5, 0.3, 0.8], 1.0, 1.0, chitin_far, 0.0, 0.7),
        mk_c(off_hand_target + vec2(f * 1.4, 3.8), [0.0, 0.5, 0.8], 0.0, 1.0, chitin_far, 0.0, 0.7),
    );

    // 4. Segmented Dark Chitin Torso & Wasp-Waist Armor
    mesh.push_beveled_limb(r.pelvis + vec2(0.0, 2.0), r.waist, 5.2, 3.2, chitin_dark, 0.0, 0.88, flash);
    // 3 overlapping segmented abdominal chitin plates
    for i in 0..3 {
        let t = i as f32 / 2.0;
        let seg_y = r.pelvis.lerp(r.chest, 0.25 + t * 0.42);
        let seg_w = 3.6 + t * 1.4;
        mesh.push_beveled_limb(
            seg_y + vec2(-seg_w, 0.4),
            seg_y + vec2(seg_w, -0.4),
            1.6,
            1.6,
            chitin_mid,
            0.0,
            0.84 + t * 0.08,
            flash,
        );
    }
    // Flared sculpted chest cuirass + pointed pauldron
    mesh.push_beveled_limb(r.waist, r.chest + vec2(0.0, -1.5), 3.6, 6.4, chitin_mid, 0.0, 0.96, flash);
    mesh.push_beveled_limb(r.chest, r.neck, 4.2, 2.4, chitin_dark, 0.0, 0.92, flash);
    mesh.push_disc(r.shoulder_near + vec2(0.0, -0.5), 4.0, 3.2, 6, chitin_mid, 0.0, 0.98, flash);

    // 5. Near articulated chitin leg (with spiked knee guard & clawed talon foot)
    mesh.push_beveled_limb(hip_near, knee_near, 3.7, 2.5, chitin_mid, 0.0, 0.98, flash);
    mesh.push_beveled_limb(knee_near, foot_near_target, 2.7, 1.7, chitin_mid, 0.0, 0.96, flash);
    mesh.push_disc(knee_near, 2.7, 2.7, 6, chitin_mid, 0.0, 1.0, flash);
    mesh.push_tri(
        mk_c(knee_near + vec2(f * 1.2, -2.0), [f * 0.5, -0.5, 0.7], 0.5, 0.0, chitin_mid, 0.0, 1.0),
        mk_c(knee_near + vec2(f * 4.5, -3.5), [f * 0.7, -0.3, 0.65], 1.0, 0.5, chitin_mid, 0.0, 1.0),
        mk_c(knee_near + vec2(f * 1.8, 1.5), [f * 0.4, 0.4, 0.8], 0.5, 1.0, chitin_dark, 0.0, 0.9),
    );
    mesh.push_tri(
        mk_c(foot_near_target + vec2(0.0, -1.9), [0.0, -0.3, 0.95], 0.5, 0.0, chitin_mid, 0.0, 1.0),
        mk_c(foot_near_target + vec2(f * 6.0, 0.4), [f * 0.6, 0.0, 0.8], 1.0, 1.0, chitin_mid, 0.0, 0.95),
        mk_c(foot_near_target + vec2(-f * 2.8, 0.4), [-f * 0.6, 0.0, 0.8], 0.0, 1.0, chitin_dark, 0.0, 0.92),
    );

    // 7. Layered Wrapped Crimson Neck Cowl / Scarf Collar (in front of torso collar)
    let cowl_pts_l = [
        r.chest + vec2(-f * 9.5, -2.5),
        r.chest + vec2(-f * 10.5, 2.5),
        r.chest + vec2(-f * 7.8, 6.2),
    ];
    let cowl_pts_r = [
        r.chest + vec2(f * 8.5, -2.8),
        r.chest + vec2(f * 9.8, 2.0),
        r.chest + vec2(f * 7.2, 5.5),
    ];
    mesh.push_cloth_strip(&cowl_pts_l, &cowl_pts_r, cowl_col, 1.0, flash, false);
    mesh.push_beveled_limb(
        r.neck + vec2(-7.5, -0.5),
        r.neck + vec2(7.5, -0.5),
        3.2,
        3.0,
        cowl_col,
        2.0,
        1.0,
        flash,
    );

    // 8. Weathered Twin-Horn Bone Mask + Deep Almond Eye Sockets
    let head = r.head_c;
    // Far curved horn
    let horn_far_pts = [
        head + vec2(f * 3.8, -3.5),
        head + vec2(f * 5.6, -7.8),
        head + vec2(f * 5.9, -12.0),
        head + vec2(f * 4.9, -16.0),
        head + vec2(f * 2.8, -19.2),
    ];
    let horn_far_r = [3.8, 3.2, 2.5, 1.5, 0.35];
    mesh.push_tapered_horn(&horn_far_pts, &horn_far_r, bone_horn, 1.0, 0.86, flash);

    // Near curved horn
    let horn_near_pts = [
        head + vec2(-f * 4.2, -3.0),
        head + vec2(-f * 6.4, -7.5),
        head + vec2(-f * 6.8, -12.2),
        head + vec2(-f * 5.5, -16.6),
        head + vec2(-f * 3.0, -20.2),
    ];
    let horn_near_r = [4.2, 3.5, 2.7, 1.6, 0.35];
    mesh.push_tapered_horn(&horn_near_pts, &horn_near_r, bone_ivory, 1.0, 1.0, flash);

    // Sculpted angular bone mask skull & pointed chin
    mesh.push_disc(head + vec2(f * 0.5, -0.8), 7.8, 6.8, 8, bone_ivory, 1.0, 1.0, flash);
    mesh.push_tri(
        mk_c(head + vec2(-6.5, 0.8), [-0.6, 0.25, 0.75], 0.1, 0.35, bone_ivory, 1.0, 0.96),
        mk_c(head + vec2(6.5, 0.8), [0.6, 0.25, 0.75], 0.9, 0.35, bone_horn, 1.0, 0.90),
        mk_c(head + vec2(f * 1.4, 8.8), [0.0, 0.55, 0.84], 0.5, 0.05, bone_ivory, 1.0, 0.95),
    );
    // Subtle cheek ridge shading
    mesh.push_beveled_limb(
        head + vec2(f * 0.8, -4.8),
        head + vec2(f * 1.3, 6.8),
        1.4,
        0.5,
        bone_ivory,
        1.0,
        1.0,
        flash,
    );

    // Deep almond-shaped obsidian eye sockets
    if !snap.flash_white {
        let eye_shift_y = match snap.slash_dir {
            SlashDir::Up if snap.slash_progress.is_some() => -1.0,
            SlashDir::Down if snap.slash_progress.is_some() => 1.5,
            _ => 0.5,
        };
        for &(ox, ew, eh, tilt) in &[(-2.4f32, 1.9f32, 3.0f32, -0.25f32), (3.1f32, 1.7f32, 2.7f32, 0.28f32)] {
            let ec = head + vec2(f * 2.1 + ox, eye_shift_y + 1.0);
            let top = ec + vec2(tilt * 1.2, -eh);
            let bot = ec + vec2(-tilt * 0.9, eh);
            let in_pt = ec + vec2(-ew, -tilt * 0.4);
            let out_pt = ec + vec2(ew, tilt * 0.8);
            mesh.push_quad(
                mk_c(top, [0.0, -0.2, 0.98], 0.5, 1.0, eye_void, 4.0, 0.25),
                mk_c(out_pt, [0.3, 0.0, 0.95], 1.0, 0.5, eye_void, 4.0, 0.25),
                mk_c(bot, [0.0, 0.3, 0.95], 0.5, 0.0, eye_void, 4.0, 0.25),
                mk_c(in_pt, [-0.3, 0.0, 0.95], 0.0, 0.5, eye_void, 4.0, 0.25),
            );
        }
    }

    // 9. Near weapon arm + Forged Steel Beveled Needle + Ring Pommel + Dynamic Verlet Silk Thread
    let elbow_near = solve_two_bone_ik(r.shoulder_near, r.weapon_hand, 10.5, 10.5, -f);
    mesh.push_beveled_limb(r.shoulder_near, elbow_near, 2.6, 1.9, chitin_mid, 0.0, 1.0, flash);
    mesh.push_beveled_limb(elbow_near, r.weapon_hand, 2.0, 1.5, chitin_mid, 0.0, 1.0, flash);
    mesh.push_disc(elbow_near, 2.0, 2.0, 6, chitin_mid, 0.0, 1.0, flash);

    // Forged Steel Needle (wrapped hilt -> engraved guard -> diamond-bevel steel blade -> ring pommel)
    let n_dir = vec2(r.needle_angle.cos(), r.needle_angle.sin());
    let guard_pos = r.weapon_hand + n_dir * 4.2;
    let blade_len = if snap.slash_progress.is_some() { 44.0 } else { 38.0 };
    let blade_tip = guard_pos + n_dir * blade_len;
    let hilt_end = r.needle_pommel;

    // Wrapped cord grip
    mesh.push_beveled_limb(hilt_end, guard_pos, 1.5, 1.8, hilt_dark, 0.0, 0.88, flash);
    // Flared engraved bolster guard
    let n_perp = vec2(-n_dir.y, n_dir.x);
    mesh.push_beveled_limb(
        guard_pos - n_perp * 4.2,
        guard_pos + n_perp * 4.2,
        1.5,
        1.5,
        steel,
        3.0,
        1.0,
        flash,
    );
    // Razor diamond-bevel steel blade
    mesh.push_beveled_blade(guard_pos, blade_tip, 3.2, 0.25, steel, 3.0, 1.0, flash);
    // Metallic ring pommel
    mesh.push_disc(hilt_end, 2.8, 2.8, 8, steel, 3.0, 0.96, flash);
    mesh.push_disc(hilt_end, 1.3, 1.3, 6, eye_void, 4.0, 0.4, flash);
    // Armored hand clasping hilt
    mesh.push_disc(r.weapon_hand, 2.2, 2.1, 6, chitin_mid, 0.0, 1.0, flash);

    // 6-node Verlet gossamer white silk thread trailing smoothly from ring pommel
    for i in 0..THREAD_NODES - 1 {
        let t0 = i as f32 / (THREAD_NODES - 1) as f32;
        let t1 = (i + 1) as f32 / (THREAD_NODES - 1) as f32;
        let p0 = if i == 0 {
            cape.needle_thread[0].pos
        } else {
            (cape.needle_thread[i - 1].pos + cape.needle_thread[i].pos) * 0.5
        };
        let ctrl = cape.needle_thread[i].pos;
        let p1 = if i + 1 == THREAD_NODES - 1 {
            cape.needle_thread[i + 1].pos
        } else {
            (cape.needle_thread[i].pos + cape.needle_thread[i + 1].pos) * 0.5
        };
        let mid = p0 * 0.25 + ctrl * 0.5 + p1 * 0.25;
        let hw0 = (0.52 * (1.0 - t0 * 0.55)).max(0.22);
        let hwm = (0.52 * (1.0 - (t0 + t1) * 0.275)).max(0.20);
        let hw1 = (0.52 * (1.0 - t1 * 0.55)).max(0.18);
        mesh.push_beveled_limb(p0, mid, hw0, hwm, silk_col, 4.0, 1.0, flash);
        mesh.push_beveled_limb(mid, p1, hwm, hw1, silk_col, 4.0, 1.0, flash);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_bone_ik_preserves_bone_lengths_and_bend_direction() {
        let root = vec2(100.0, 100.0);
        let target = vec2(104.0, 120.0);
        let l1 = 14.0;
        let l2 = 14.0;
        let knee_r = solve_two_bone_ik(root, target, l1, l2, 1.0);
        let knee_l = solve_two_bone_ik(root, target, l1, l2, -1.0);

        assert!(((knee_r - root).length() - l1).abs() < 0.05);
        assert!(((target - knee_r).length() - l2).abs() < 0.05);
        assert!((knee_r - knee_l).length() > 4.0, "bend_sign must flip knee side");
    }

    #[test]
    fn silk_knight_mesh_fits_aabb_ground_alignment_and_vertex_budget() {
        let snap = PlayerVisualSnapshot {
            x: 200.0,
            y: 716.0,
            w: 24.0,
            h: 44.0,
            facing: 1,
            scale_x: 1.0,
            scale_y: 1.0,
            lean_angle: 0.0,
            run_cycle: 0.0,
            locomotion: LocomotionState::Grounded,
            action: ActionState::Ready,
            flash_white: false,
            invuln_blink: false,
            slash_dir: SlashDir::Right,
            slash_progress: None,
            air_dash_ready: true,
            bind_flash: 0.0,
            run_blend: 0.0,
            air_blend: 0.0,
            wall_blend: 0.0,
            dash_blend: 0.0,
            mantle_blend: 0.0,
            mantle_progress: 0.0,
            bind_blend: 0.0,
            bind_progress: 0.0,
            rest_blend: 0.0,
            death_progress: 0.0,
            skid_blend: 0.0,
            breath_phase: 0.0,
            slash_anticipation: 0.0,
        };
        let mut cape = VerletCape::new(vec2(208.0, 731.0), CAPE_NODES, 5.6);
        let pommel = compute_needle_pommel(&snap);
        for _ in 0..12 {
            cape.step_fixed(1.0 / 120.0, vec2(208.0, 731.0), Vec2::ZERO, 1, 760.0, true);
            cape.step_needle_thread(1.0 / 120.0, pommel, Vec2::ZERO, 1);
        }
        let mut mesh = CharMeshBuilder::new();
        build_silk_knight_mesh(&mut mesh, &snap, &cape);

        assert!(mesh.verts.len() > 150, "expected detailed mesh, got {}", mesh.verts.len());
        assert!(mesh.verts.len() <= super::super::player_pbr::MAX_CHAR_VERTS);
        assert!(mesh.indices.len() <= super::super::player_pbr::MAX_CHAR_INDICES);

        let mut max_y = f32::NEG_INFINITY;
        let mut min_y = f32::INFINITY;
        for v in &mesh.verts {
            assert!(v.pos[0].is_finite() && v.pos[1].is_finite());
            max_y = max_y.max(v.pos[1]);
            min_y = min_y.min(v.pos[1]);
        }
        let feet_y = snap.y + snap.h;
        assert!((max_y - feet_y).abs() < 6.0, "feet drifted from AABB bottom: max_y={max_y}, feet_y={feet_y}");
        assert!(feet_y - min_y > 54.0 && feet_y - min_y < 82.0, "unexpected Silk Knight height: {}", feet_y - min_y);
    }
}
