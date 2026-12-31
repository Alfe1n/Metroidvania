use macroquad::prelude::*;

use crate::player::fsm::{ActionState, LocomotionState, SlashDir};
use crate::player::Player;

use super::textures::GameTextures;

/// Decoupled snapshot boundary so future Aseprite / HD spritesheet renderers
/// can replace the procedural silhouette without touching physics or FSM code.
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
        }
    }
}

pub fn draw_player(snap: &PlayerVisualSnapshot, tex: &GameTextures) {
    let base_x = snap.x + snap.w * 0.5;
    let feet_y = snap.y + snap.h;
    let f = snap.facing as f32;

    let alpha = if snap.invuln_blink { 0.55 } else { 1.0 };
    let body_color = if snap.flash_white {
        Color::new(1.0, 0.98, 0.95, alpha)
    } else {
        Color::new(0.08, 0.08, 0.11, alpha)
    };
    let cloak_dark = if snap.flash_white {
        Color::new(1.0, 0.85, 0.88, alpha)
    } else {
        Color::new(0.46, 0.08, 0.15, alpha)
    };
    let cloak_mid = if snap.flash_white {
        Color::new(1.0, 0.88, 0.90, alpha)
    } else {
        Color::new(0.76, 0.16, 0.25, alpha)
    };
    let cloak_hi = Color::new(0.96, 0.38, 0.48, alpha);
    let mask_shadow = if snap.flash_white {
        WHITE
    } else {
        Color::new(0.76, 0.78, 0.82, alpha)
    };
    let mask_color = if snap.flash_white {
        WHITE
    } else {
        Color::new(0.97, 0.95, 0.91, alpha)
    };

    let sx = snap.scale_x;
    let sy = snap.scale_y;
    let bob = if snap.locomotion == LocomotionState::Grounded {
        (snap.run_cycle.sin().abs()) * -3.0
    } else {
        0.0
    };
    let lean = snap.lean_angle * 18.0;

    // Subtle warm hero backlight aura so protagonist pops against mossy stone
    draw_texture_ex(
        &tex.radial_glow,
        base_x - 42.0,
        feet_y - 68.0,
        Color::new(0.96, 0.84, 0.76, 0.14),
        DrawTextureParams {
            dest_size: Some(vec2(84.0, 84.0)),
            ..Default::default()
        },
    );

    // Expanding luminous white Silk Bind aura
    if snap.bind_flash > 0.0 {
        let t = (snap.bind_flash / 0.45).clamp(0.0, 1.0);
        let r = 68.0 + (1.0 - t) * 58.0;
        draw_texture_ex(
            &tex.radial_glow,
            base_x - r,
            feet_y - 26.0 - r,
            Color::new(1.0, 0.98, 0.92, t * 0.55),
            DrawTextureParams {
                dest_size: Some(vec2(r * 2.0, r * 2.0)),
                ..Default::default()
            },
        );
        draw_circle_lines(
            base_x,
            feet_y - 24.0,
            24.0 + (1.0 - t) * 34.0,
            2.5 * t + 0.8,
            Color::new(1.0, 0.98, 0.94, t * 0.9),
        );
    }

    // Soft ground contact shadow when running
    if snap.locomotion == LocomotionState::Grounded {
        draw_ellipse(
            base_x,
            feet_y + 1.0,
            15.0 * sx,
            3.8,
            0.0,
            Color::new(0.0, 0.0, 0.0, 0.52),
        );
    }

    // Little animated legs
    let leg_stride = if snap.locomotion == LocomotionState::Grounded {
        snap.run_cycle.sin() * 6.0
    } else if snap.locomotion == LocomotionState::Airborne {
        2.5 * f
    } else {
        0.0
    };
    draw_line(
        base_x - 3.0 * sx,
        feet_y - 12.0 * sy + bob,
        base_x - 4.0 * sx + leg_stride,
        feet_y,
        3.2,
        body_color,
    );
    draw_line(
        base_x + 3.0 * sx,
        feet_y - 12.0 * sy + bob,
        base_x + 4.0 * sx - leg_stride,
        feet_y,
        3.2,
        body_color,
    );

    // Two-tone layered crimson dress/torso cloak (Silksong silhouette)
    let shoulder = vec2(base_x + lean * 0.45, feet_y - 28.0 * sy + bob);
    let hem_y = feet_y - 7.0 * sy + bob;
    let hem_l = vec2(base_x - 14.0 * sx - lean * 0.25, hem_y);
    let hem_r = vec2(base_x + 14.0 * sx - lean * 0.25, hem_y);
    let hem_mid = vec2(base_x + f * 2.0 - lean * 0.25, hem_y + 1.5);
    draw_triangle(shoulder, hem_l, hem_r, cloak_dark);
    draw_triangle(shoulder, hem_mid, if f > 0.0 { hem_r } else { hem_l }, cloak_mid);
    // Cloak inner fold & rim highlight
    draw_line(shoulder.x, shoulder.y, hem_l.x, hem_l.y, 1.8, cloak_hi);
    draw_line(shoulder.x, shoulder.y, hem_r.x, hem_r.y, 1.8, cloak_hi);

    // Shaded pale ivory pointed mask with twin curved horns
    let head_c = vec2(base_x + lean * 0.72, feet_y - 36.0 * sy + bob);
    let horn_l_tip = head_c + vec2(-10.0 * sx + lean * 0.15, -21.0 * sy);
    let horn_r_tip = head_c + vec2(10.0 * sx + lean * 0.15, -21.0 * sy);
    let horn_l_b1 = head_c + vec2(-8.2 * sx, -4.0 * sy);
    let horn_l_b2 = head_c + vec2(-1.4 * sx, -6.5 * sy);
    let horn_r_b1 = head_c + vec2(1.4 * sx, -6.5 * sy);
    let horn_r_b2 = head_c + vec2(8.2 * sx, -4.0 * sy);

    draw_triangle(horn_l_b1, horn_l_b2, horn_l_tip, mask_shadow);
    draw_triangle(horn_r_b1, horn_r_b2, horn_r_tip, mask_color);
    draw_ellipse(head_c.x, head_c.y, 10.6 * sx, 9.6 * sy, snap.lean_angle * 0.6, mask_shadow);
    draw_ellipse(
        head_c.x + f * 1.4,
        head_c.y - 0.8,
        9.2 * sx,
        8.4 * sy,
        snap.lean_angle * 0.6,
        mask_color,
    );

    // Expressive dark eyes shifted toward facing direction
    if !snap.flash_white {
        let eye_col = Color::new(0.04, 0.05, 0.08, alpha);
        let eye_shift_x = f * 3.0;
        let eye_shift_y = match snap.slash_dir {
            SlashDir::Up if snap.slash_progress.is_some() => -1.5,
            SlashDir::Down if snap.slash_progress.is_some() => 2.0,
            _ => 0.5,
        };
        draw_ellipse(
            head_c.x + eye_shift_x - 2.6,
            head_c.y + eye_shift_y,
            2.1,
            3.3,
            snap.lean_angle * 0.5,
            eye_col,
        );
        draw_ellipse(
            head_c.x + eye_shift_x + 3.4,
            head_c.y + eye_shift_y,
            2.1,
            3.3,
            snap.lean_angle * 0.5,
            eye_col,
        );
    }

    // Gleaming metallic Needle with dynamic slash lunge & looped hilt
    let (needle_base, needle_tip, is_slashing) = if let Some(p) = snap.slash_progress {
        let p = p.clamp(0.0, 1.0);
        let reach = 42.0 * (1.0 - p * 0.28);
        let swing_offset = (0.5 - p) * 0.55;
        let ang = match snap.slash_dir {
            SlashDir::Right => swing_offset,
            SlashDir::Left => std::f32::consts::PI - swing_offset,
            SlashDir::Up => -std::f32::consts::FRAC_PI_2 + swing_offset * f,
            SlashDir::Down => std::f32::consts::FRAC_PI_2 - swing_offset * f,
        };
        let d = vec2(ang.cos(), ang.sin());
        let base = shoulder - d * 4.0;
        (base, base + d * reach, true)
    } else {
        let base = shoulder + vec2(-f * 5.0, 4.0);
        (base, shoulder + vec2(f * 28.0, -3.5 + bob * 0.3), false)
    };
    draw_line(
        needle_base.x,
        needle_base.y,
        needle_tip.x,
        needle_tip.y,
        if is_slashing { 3.2 } else { 2.6 },
        if is_slashing {
            Color::new(1.0, 0.99, 0.98, alpha)
        } else {
            Color::new(0.72, 0.78, 0.86, alpha * 0.95)
        },
    );
    draw_line(
        needle_base.x,
        needle_base.y - 0.7,
        needle_tip.x,
        needle_tip.y - 0.7,
        if is_slashing { 1.6 } else { 1.1 },
        Color::new(1.0, 1.0, 1.0, alpha),
    );
    let n_dir = (needle_tip - needle_base).normalize_or_zero();
    draw_circle_lines(
        needle_base.x - n_dir.x * 2.5,
        needle_base.y - n_dir.y * 2.5,
        2.8,
        1.3,
        Color::new(0.88, 0.90, 0.94, alpha * 0.9),
    );

    // Air-dash silk indicator glinting at shoulder
    if snap.air_dash_ready && snap.locomotion != LocomotionState::Grounded {
        draw_circle(
            head_c.x - f * 12.0,
            head_c.y + 8.0,
            2.8,
            Color::new(1.0, 0.52, 0.62, 0.90),
        );
    }
}
