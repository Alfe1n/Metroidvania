use macroquad::prelude::*;

use crate::core::tuning::TuningParams;
use crate::player::Player;

pub struct DebugOverlay {
    pub open: bool,
    pub show_hitboxes: bool,
    pub show_intgrid: bool,
    pub show_verlet: bool,
    pub enable_reflections: bool,
    pub enable_bloom: bool,
    pub bloom_intensity: f32,
    pub enable_volumetric: bool,
    pub volumetric_intensity: f32,
    pub grade_preset: u8, // 0 Auto (Biome), 1 Silksong Moss, 2 Crimson Citadel, 3 Abyssal Nocturne, 4 Warm Relic, 5 OFF
    pub grade_intensity: f32,
    pub audio_mode: u8, // 0 Music + Ambience, 1 Ambience Only, 2 SFX Only, 3 Muted
    pub pbr_debug_mode: u8, // 0 Final PBR, 1 Albedo, 2 Normal Map, 3 ORM
    active_slider: Option<usize>,
}

impl Default for DebugOverlay {
    fn default() -> Self {
        Self {
            open: false,
            show_hitboxes: false,
            show_intgrid: false,
            show_verlet: false,
            enable_reflections: true,
            enable_bloom: true,
            bloom_intensity: 0.95,
            enable_volumetric: true,
            volumetric_intensity: 1.0,
            grade_preset: 0,
            grade_intensity: 1.0,
            audio_mode: 0,
            pbr_debug_mode: 0,
            active_slider: None,
        }
    }
}

impl DebugOverlay {
    pub fn toggle(&mut self) {
        self.open = !self.open;
        if !self.open {
            self.active_slider = None;
            self.pbr_debug_mode = 0;
        }
    }

    pub fn draw_and_update(
        &mut self,
        tuning: &mut TuningParams,
        player: &Player,
        fps: i32,
        hitstop_ticks: u32,
        audio_unlocked: bool,
        gamepad_connected: bool,
        gpu_instances: (usize, usize, usize, usize),
    ) {
        // Subtle bottom-left control bar (always visible)
        let sw = screen_width();
        let sh = screen_height();
        let hint = "KB: WASD/Arrows Space/Z/K X/J C/L/Shift H=Bind R F1 | Pad: Stick/D-Pad A=Jump X=Slash RT/RB/B=Dash Y/LB=Bind";
        draw_rectangle(10.0, sh - 32.0, (sw - 20.0).min(900.0), 24.0, Color::new(0.04, 0.05, 0.09, 0.66));
        draw_text(hint, 18.0, sh - 16.0, 14.0, Color::new(0.84, 0.85, 0.92, 0.88));

        let mut top_right_y = 12.0;
        if !audio_unlocked {
            let msg = "Press any key/button or click to enable audio";
            let w = 320.0;
            draw_rectangle(sw - w - 12.0, top_right_y, w, 26.0, Color::new(0.08, 0.09, 0.14, 0.78));
            draw_text(msg, sw - w - 2.0, top_right_y + 18.0, 14.0, Color::new(0.98, 0.72, 0.76, 0.95));
            top_right_y += 32.0;
        }
        if gamepad_connected {
            let msg = "Gamepad: Connected";
            let w = 165.0;
            draw_rectangle(sw - w - 12.0, top_right_y, w, 24.0, Color::new(0.06, 0.14, 0.10, 0.82));
            draw_rectangle_lines(sw - w - 12.0, top_right_y, w, 24.0, 1.0, Color::new(0.32, 0.85, 0.56, 0.85));
            draw_text(msg, sw - w - 2.0, top_right_y + 16.0, 14.0, Color::new(0.62, 0.96, 0.76, 0.98));
        }

        if !self.open {
            return;
        }

        let px = 16.0;
        let py = 88.0;
        let pw = 340.0;
        let ph = 562.0;

        draw_rectangle(px, py, pw, ph, Color::new(0.05, 0.06, 0.10, 0.92));
        draw_rectangle_lines(px, py, pw, ph, 1.5, Color::new(0.82, 0.25, 0.36, 0.85));

        draw_text("SILK-WASM DEBUG TUNER (F1/`)", px + 14.0, py + 21.0, 17.0, Color::new(0.98, 0.94, 0.92, 1.0));
        draw_line(px + 12.0, py + 27.0, px + pw - 12.0, py + 27.0, 1.0, Color::new(0.35, 0.38, 0.48, 0.8));

        // Live telemetry
        let t_y = py + 42.0;
        let tele = format!("FPS: {}   Hitstop ticks: {}   AirDash: {}", fps, hitstop_ticks, player.air_dash_available);
        draw_text(&tele, px + 14.0, t_y, 14.0, Color::new(0.74, 0.86, 0.98, 1.0));
        let states = format!("Loco: {}   Action: {}", player.locomotion.label(), player.action.label());
        draw_text(&states, px + 14.0, t_y + 14.5, 14.0, Color::new(0.94, 0.78, 0.84, 1.0));
        let vel = format!(
            "Pos: ({:.0}, {:.0})   Vel: ({:.0}, {:.0})",
            player.aabb.x, player.aabb.y, player.vx, player.vy
        );
        draw_text(&vel, px + 14.0, t_y + 29.0, 14.0, Color::new(0.82, 0.84, 0.90, 1.0));
        let gp_txt = if gamepad_connected { "Gamepad: ON" } else { "Gamepad: OFF" };
        let gp_col = if gamepad_connected {
            Color::new(0.55, 0.95, 0.72, 1.0)
        } else {
            Color::new(0.68, 0.70, 0.78, 0.9)
        };
        draw_text(gp_txt, px + 14.0, t_y + 43.5, 14.0, gp_col);
        let inst_txt = format!(
            "GPU: {}f+{}s+{}p+{}w (4 draws)",
            gpu_instances.0, gpu_instances.1, gpu_instances.2, gpu_instances.3
        );
        draw_text(&inst_txt, px + 14.0, t_y + 58.0, 13.0, Color::new(0.58, 0.92, 0.72, 0.95));

        // Mouse state for sliders
        let (mx, my) = mouse_position();
        let down = is_mouse_button_down(MouseButton::Left);
        let pressed = is_mouse_button_pressed(MouseButton::Left);
        if !down {
            self.active_slider = None;
        }

        let mut sy = py + 118.0;
        let mut draw_slider = |idx: usize, label: &str, val: &mut f32, min: f32, max: f32| {
            let track_x = px + 14.0;
            let track_y = sy + 9.0;
            let track_w = pw - 28.0;
            let track_h = 8.0;

            let hit = mx >= track_x - 4.0
                && mx <= track_x + track_w + 4.0
                && my >= track_y - 6.0
                && my <= track_y + track_h + 6.0;
            if pressed && hit {
                self.active_slider = Some(idx);
            }
            if self.active_slider == Some(idx) && down {
                let norm = ((mx - track_x) / track_w).clamp(0.0, 1.0);
                *val = min + norm * (max - min);
            }

            let norm = ((*val - min) / (max - min)).clamp(0.0, 1.0);
            draw_text(&format!("{label}: {:.0}", *val), track_x, sy + 3.0, 14.0, WHITE);
            draw_rectangle(track_x, track_y, track_w, track_h, Color::new(0.18, 0.20, 0.28, 1.0));
            draw_rectangle(
                track_x,
                track_y,
                track_w * norm,
                track_h,
                Color::new(0.88, 0.24, 0.38, 1.0),
            );
            draw_circle(track_x + track_w * norm, track_y + track_h * 0.5, 5.5, WHITE);
            sy += 27.0;
        };

        draw_slider(0, "Gravity Fall", &mut tuning.gravity_fall, 1200.0, 4200.0);
        draw_slider(1, "Jump Vel (neg)", &mut tuning.jump_velocity, -880.0, -400.0);
        draw_slider(2, "Coyote ms", &mut tuning.coyote_ms, 0.0, 220.0);
        draw_slider(3, "Dash Speed", &mut tuning.dash_speed, 450.0, 1200.0);
        draw_slider(4, "Pogo Vel (neg)", &mut tuning.pogo_velocity, -850.0, -350.0);
        draw_slider(5, "Hitstop ms", &mut tuning.hitstop_ms, 0.0, 140.0);
        let mut bloom_pct = self.bloom_intensity * 100.0;
        draw_slider(6, "Bloom %", &mut bloom_pct, 0.0, 200.0);
        self.bloom_intensity = bloom_pct * 0.01;
        let mut vol_pct = self.volumetric_intensity * 100.0;
        draw_slider(7, "Volumetric %", &mut vol_pct, 0.0, 200.0);
        self.volumetric_intensity = vol_pct * 0.01;
        let mut grade_pct = self.grade_intensity * 100.0;
        draw_slider(8, "Grade %", &mut grade_pct, 0.0, 150.0);
        self.grade_intensity = grade_pct * 0.01;

        sy += 4.0;
        // 2-column x 3-row toggle grid
        let toggles: [(&str, &mut bool); 6] = [
            ("Hitboxes", &mut self.show_hitboxes),
            ("IntGrid", &mut self.show_intgrid),
            ("Verlet", &mut self.show_verlet),
            ("Reflect", &mut self.enable_reflections),
            ("Bloom", &mut self.enable_bloom),
            ("Volumetric", &mut self.enable_volumetric),
        ];
        let col_gap = 6.0;
        let cw = (pw - 28.0 - col_gap) * 0.5;
        let bh_tog = 22.0;
        for (i, (label, flag)) in toggles.into_iter().enumerate() {
            let col = (i % 2) as f32;
            let row = (i / 2) as f32;
            let tx = px + 14.0 + col * (cw + col_gap);
            let ty = sy + row * 25.0;
            let hover = mx >= tx && mx <= tx + cw && my >= ty && my <= ty + bh_tog;
            if pressed && hover {
                *flag = !*flag;
            }
            let bg = if *flag {
                Color::new(0.76, 0.20, 0.34, 0.85)
            } else if hover {
                Color::new(0.22, 0.24, 0.34, 0.9)
            } else {
                Color::new(0.13, 0.15, 0.22, 0.9)
            };
            draw_rectangle(tx, ty, cw, bh_tog, bg);
            draw_rectangle_lines(tx, ty, cw, bh_tog, 1.0, Color::new(0.45, 0.48, 0.60, 0.8));
            let mark = if *flag { "[ON] " } else { "[OFF]" };
            draw_text(&format!("{mark} {label}"), tx + 8.0, ty + 15.0, 13.0, WHITE);
        }
        sy += 3.0 * 25.0 + 2.0;

        let bx = px + 14.0;
        let bw = pw - 28.0;
        let bh = 23.0;

        // Color Grading Preset cycle button (persists when F1 closes)
        let hover_grade = mx >= bx && mx <= bx + bw && my >= sy && my <= sy + bh;
        if pressed && hover_grade {
            self.grade_preset = (self.grade_preset + 1) % 6;
        }
        let grade_label = match self.grade_preset {
            0 => "Grade: Auto (Biome)",
            1 => "Grade: Silksong Moss",
            2 => "Grade: Crimson Citadel",
            3 => "Grade: Abyssal Nocturne",
            4 => "Grade: Warm Relic",
            _ => "Grade: OFF",
        };
        let grade_bg = if self.grade_preset == 5 {
            if hover_grade {
                Color::new(0.22, 0.24, 0.32, 0.92)
            } else {
                Color::new(0.13, 0.15, 0.22, 0.92)
            }
        } else if hover_grade {
            Color::new(0.20, 0.42, 0.36, 0.95)
        } else {
            Color::new(0.14, 0.34, 0.28, 0.92)
        };
        draw_rectangle(bx, sy, bw, bh, grade_bg);
        draw_rectangle_lines(bx, sy, bw, bh, 1.0, Color::new(0.68, 0.78, 0.50, 0.85));
        draw_text(grade_label, bx + 10.0, sy + 16.0, 14.0, WHITE);
        sy += 27.0;

        // Audio Mode cycle button (M hotkey toggles music)
        let hover_aud = mx >= bx && mx <= bx + bw && my >= sy && my <= sy + bh;
        if pressed && hover_aud {
            self.audio_mode = (self.audio_mode + 1) % 4;
        }
        let aud_label = match self.audio_mode {
            0 => "Audio: Music + Ambience",
            1 => "Audio: Ambience Only",
            2 => "Audio: SFX Only",
            _ => "Audio: Muted",
        };
        let aud_bg = if self.audio_mode == 3 {
            if hover_aud {
                Color::new(0.26, 0.16, 0.20, 0.92)
            } else {
                Color::new(0.18, 0.11, 0.14, 0.92)
            }
        } else if hover_aud {
            Color::new(0.24, 0.34, 0.44, 0.95)
        } else {
            Color::new(0.14, 0.22, 0.30, 0.92)
        };
        draw_rectangle(bx, sy, bw, bh, aud_bg);
        draw_rectangle_lines(bx, sy, bw, bh, 1.0, Color::new(0.55, 0.72, 0.88, 0.85));
        draw_text(aud_label, bx + 10.0, sy + 16.0, 14.0, WHITE);
        sy += 27.0;

        // PBR Channel Inspector cycle button
        let hover_pbr = mx >= bx && mx <= bx + bw && my >= sy && my <= sy + bh;
        if pressed && hover_pbr {
            self.pbr_debug_mode = (self.pbr_debug_mode + 1) % 4;
        }
        let pbr_label = match self.pbr_debug_mode {
            0 => "PBR View: Final PBR",
            1 => "PBR View: Albedo",
            2 => "PBR View: Normal Map",
            _ => "PBR View: ORM (AO/R/M)",
        };
        let pbr_bg = if self.pbr_debug_mode != 0 {
            Color::new(0.24, 0.34, 0.62, 0.90)
        } else if hover_pbr {
            Color::new(0.22, 0.28, 0.38, 0.92)
        } else {
            Color::new(0.13, 0.17, 0.24, 0.92)
        };
        draw_rectangle(bx, sy, bw, bh, pbr_bg);
        draw_rectangle_lines(bx, sy, bw, bh, 1.0, Color::new(0.45, 0.62, 0.85, 0.85));
        draw_text(pbr_label, bx + 10.0, sy + 16.0, 14.0, WHITE);
        sy += 27.0;

        // Reset defaults button
        let hover = mx >= bx && mx <= bx + bw && my >= sy && my <= sy + bh;
        if pressed && hover {
            tuning.reset_defaults();
        }
        let bg = if hover {
            Color::new(0.32, 0.35, 0.48, 0.95)
        } else {
            Color::new(0.18, 0.20, 0.30, 0.95)
        };
        draw_rectangle(bx, sy, bw, bh, bg);
        draw_rectangle_lines(bx, sy, bw, bh, 1.0, Color::new(0.60, 0.62, 0.72, 0.9));
        draw_text("Reset Tuning Defaults", bx + 72.0, sy + 16.0, 14.0, WHITE);
    }
}
