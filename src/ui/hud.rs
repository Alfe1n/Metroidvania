use macroquad::prelude::*;

use crate::enemy::{Enemy, EnemyKind};
use crate::physics::collision::{TileGrid, TileKind};
use crate::player::Player;
use crate::render::textures::GameTextures;

pub struct TitleCard {
    timer: f32,
    duration: f32,
    subtitle: &'static str,
    title: &'static str,
}

impl TitleCard {
    pub fn new(subtitle: &'static str, title: &'static str) -> Self {
        Self {
            timer: 0.0,
            duration: 4.2,
            subtitle,
            title,
        }
    }

    pub fn trigger(&mut self) {
        self.timer = 0.0;
    }

    pub fn show(&mut self, subtitle: &'static str, title: &'static str) {
        self.subtitle = subtitle;
        self.title = title;
        self.timer = 0.0;
    }

    pub fn update(&mut self, dt: f32) {
        if self.timer < self.duration {
            self.timer = (self.timer + dt).min(self.duration);
        }
    }

    pub fn draw(&self) {
        if self.timer >= self.duration {
            return;
        }
        // Smooth ease-in (0.0–0.7s), hold (0.7–3.0s), ease-out (3.0–4.2s)
        let alpha = if self.timer < 0.7 {
            let t = self.timer / 0.7;
            t * t * (3.0 - 2.0 * t)
        } else if self.timer < 3.0 {
            1.0
        } else {
            let t = 1.0 - (self.timer - 3.0) / 1.2;
            (t * t * (3.0 - 2.0 * t)).clamp(0.0, 1.0)
        };
        if alpha <= 0.01 {
            return;
        }

        let sw = screen_width();
        let sh = screen_height();
        let cx = sw * 0.5;
        let cy = sh * 0.44;
        let spread = 180.0 + alpha * 55.0;

        // Soft feathered dark horizontal banner behind the text
        draw_rectangle(
            0.0,
            cy - 74.0,
            sw,
            148.0,
            Color::new(0.02, 0.035, 0.04, alpha * 0.42),
        );

        let ivory = Color::new(0.96, 0.94, 0.89, alpha);
        let ivory_dim = Color::new(0.84, 0.82, 0.76, alpha * 0.78);
        let shadow = Color::new(0.0, 0.0, 0.0, alpha * 0.78);

        // Ornate filigree divider (helper closure)
        let draw_divider = |y: f32| {
            draw_line(cx - spread, y, cx - 14.0, y, 1.6, ivory_dim);
            draw_line(cx + 14.0, y, cx + spread, y, 1.6, ivory_dim);
            // Tapered outer wisps
            draw_line(cx - spread - 32.0, y, cx - spread, y, 0.8, Color::new(0.9, 0.88, 0.82, alpha * 0.45));
            draw_line(cx + spread, y, cx + spread + 32.0, y, 0.8, Color::new(0.9, 0.88, 0.82, alpha * 0.45));
            // Central diamond emblem
            let d = 7.0;
            draw_triangle(vec2(cx, y - d), vec2(cx - d, y), vec2(cx + d, y), ivory);
            draw_triangle(vec2(cx, y + d), vec2(cx - d, y), vec2(cx + d, y), ivory_dim);
            // Side flourishes
            draw_circle(cx - spread * 0.45, y, 2.2, ivory_dim);
            draw_circle(cx + spread * 0.45, y, 2.2, ivory_dim);
        };

        draw_divider(cy - 44.0);
        draw_divider(cy + 46.0);

        // Subtitle
        let sub_size = 18.0;
        let sub_m = measure_text(self.subtitle, None, sub_size as u16, 1.0);
        draw_text(
            self.subtitle,
            cx - sub_m.width * 0.5 + 1.5,
            cy - 18.0 + 1.5,
            sub_size,
            shadow,
        );
        draw_text(
            self.subtitle,
            cx - sub_m.width * 0.5,
            cy - 18.0,
            sub_size,
            ivory_dim,
        );

        // Main Title
        let title_size = 44.0;
        let title_m = measure_text(self.title, None, title_size as u16, 1.0);
        draw_text(
            self.title,
            cx - title_m.width * 0.5 + 2.5,
            cy + 24.0 + 2.5,
            title_size,
            shadow,
        );
        draw_text(
            self.title,
            cx - title_m.width * 0.5,
            cy + 24.0,
            title_size,
            ivory,
        );
    }
}

pub fn draw_silksong_hud(player: &Player, time_sec: f32, tex: &GameTextures) {
    let sx = 46.0;
    let sy = 46.0;
    let outer_r = 28.0;
    let bind_ready = player.silk >= 60.0;

    // Subtle pulsing pearlescent halo around the Silk Spool when Bind is ready
    if bind_ready {
        let pulse = 0.35 + 0.18 * (time_sec * 5.2).sin();
        draw_texture_ex(
            &tex.radial_glow,
            sx - 54.0,
            sy - 54.0,
            Color::new(1.0, 0.96, 0.88, pulse),
            DrawTextureParams {
                dest_size: Some(vec2(108.0, 108.0)),
                ..Default::default()
            },
        );
    }

    // Ornate circular Silk Spool bobbin frame
    draw_circle(sx, sy, outer_r + 3.0, Color::new(0.05, 0.06, 0.08, 0.88));
    draw_circle(sx, sy, outer_r - 1.0, Color::new(0.11, 0.12, 0.16, 0.95));

    // Luminous silk thread level fill clipped visually inside circular spool
    let ratio = (player.silk / 100.0).clamp(0.0, 1.0);
    if ratio > 0.01 {
        let inner_r = outer_r - 5.0;
        let fill_top = sy + inner_r - (inner_r * 2.0 * ratio);
        let slices = 18;
        for i in 0..slices {
            let y0 = fill_top + (sy + inner_r - fill_top) * (i as f32 / slices as f32);
            let y1 = fill_top + (sy + inner_r - fill_top) * ((i + 1) as f32 / slices as f32);
            let ym = (y0 + y1) * 0.5;
            let dy = ym - sy;
            if dy.abs() < inner_r {
                let half_w = (inner_r * inner_r - dy * dy).sqrt();
                let shimmer = 0.88 + 0.12 * ((ym * 0.35) + time_sec * 4.0).sin();
                let col = if bind_ready {
                    Color::new(0.99 * shimmer, 0.97 * shimmer, 0.92 * shimmer, 0.96)
                } else {
                    Color::new(0.84 * shimmer, 0.86 * shimmer, 0.92 * shimmer, 0.88)
                };
                draw_rectangle(sx - half_w, y0, half_w * 2.0, (y1 - y0).max(1.5), col);
            }
        }
    }

    // Bobbin rim & ornate ivory crest lines
    draw_circle_lines(sx, sy, outer_r, 2.6, Color::new(0.88, 0.85, 0.78, 0.92));
    draw_circle_lines(sx, sy, outer_r - 5.0, 1.2, Color::new(0.55, 0.56, 0.62, 0.75));
    // Crossed bobbin spokes at center
    draw_circle_lines(sx, sy, 6.0, 1.4, Color::new(0.94, 0.91, 0.86, 0.85));

    // Horizontal luminous Silk Filament Gauge bar extending from spool
    let bar_x = sx + outer_r + 6.0;
    let bar_y = sy + 14.0;
    let bar_w = 152.0;
    let bar_h = 6.0;
    draw_rectangle(bar_x, bar_y, bar_w, bar_h, Color::new(0.06, 0.07, 0.10, 0.85));
    draw_rectangle(
        bar_x + 1.0,
        bar_y + 1.0,
        (bar_w - 2.0) * ratio,
        bar_h - 2.0,
        if bind_ready {
            Color::new(1.0, 0.98, 0.92, 0.98)
        } else {
            Color::new(0.82, 0.84, 0.90, 0.86)
        },
    );
    // 60% Bind threshold notch
    let notch_x = bar_x + bar_w * 0.60;
    draw_line(notch_x, bar_y - 3.0, notch_x, bar_y + bar_h + 3.0, 1.4, Color::new(0.96, 0.82, 0.58, 0.9));
    draw_rectangle_lines(bar_x, bar_y, bar_w, bar_h, 1.0, Color::new(0.68, 0.66, 0.62, 0.75));

    // 5 Sculpted Ivory Health Masks lined horizontally beside the spool
    let shake = if player.mask_shake_timer > 0.0 {
        ((time_sec * 65.0).sin() * 3.0) * (player.mask_shake_timer / 0.38)
    } else {
        0.0
    };
    for i in 0..player.max_hp {
        let mx = bar_x + 14.0 + i as f32 * 30.0 + shake;
        let my = sy - 8.0 + if i % 2 == 0 { 0.0 } else { 1.0 };
        let full = i < player.hp;

        if full {
            let ivory = Color::new(0.97, 0.95, 0.90, 0.98);
            let shade = Color::new(0.76, 0.74, 0.70, 0.98);
            // Tiny twin horns
            draw_triangle(vec2(mx - 8.0, my - 4.0), vec2(mx - 2.0, my - 7.0), vec2(mx - 7.0, my - 15.0), shade);
            draw_triangle(vec2(mx + 2.0, my - 7.0), vec2(mx + 8.0, my - 4.0), vec2(mx + 7.0, my - 15.0), ivory);
            draw_ellipse(mx, my, 9.0, 10.5, 0.0, ivory);
            // Hollow dark eyes
            let eye = Color::new(0.06, 0.07, 0.10, 1.0);
            draw_ellipse(mx - 3.3, my + 0.5, 1.9, 3.2, 0.0, eye);
            draw_ellipse(mx + 3.3, my + 0.5, 1.9, 3.2, 0.0, eye);
        } else {
            let empty_col = Color::new(0.28, 0.30, 0.34, 0.65);
            draw_ellipse(mx, my, 8.6, 10.0, 0.0, Color::new(0.04, 0.05, 0.07, 0.68));
            draw_circle_lines(mx, my, 8.6, 1.3, empty_col);
            // Subtle fracture line
            draw_line(mx - 4.0, my - 5.0, mx + 3.0, my + 6.0, 1.0, empty_col);
        }
    }

    // Bind ready prompt right beside the silk gauge
    if bind_ready && player.hp < player.max_hp {
        let pulse = 0.75 + 0.25 * (time_sec * 6.0).sin();
        draw_text(
            "BIND [H/Y]",
            bar_x + bar_w + 10.0,
            bar_y + 7.0,
            14.0,
            Color::new(1.0, 0.94, 0.78, pulse),
        );
    }

    // Rosary bead counter beneath the spool
    let rx = sx - 8.0;
    let ry = sy + outer_r + 18.0;
    draw_texture_ex(
        &tex.radial_glow,
        rx - 14.0,
        ry - 14.0,
        Color::new(0.95, 0.24, 0.32, 0.32),
        DrawTextureParams {
            dest_size: Some(vec2(28.0, 28.0)),
            ..Default::default()
        },
    );
    draw_circle(rx, ry, 6.2, Color::new(0.84, 0.16, 0.25, 1.0));
    draw_circle(rx - 1.8, ry - 1.8, 2.0, Color::new(1.0, 0.66, 0.72, 0.9));
    draw_text(
        &format!("{}", player.rosaries),
        rx + 12.0,
        ry + 5.0,
        18.0,
        Color::new(0.96, 0.94, 0.90, 0.95),
    );
}

pub struct CavernMinimap {
    cols: usize,
    rows: usize,
    explored: Vec<bool>,
}

impl CavernMinimap {
    pub fn new(cols: usize, rows: usize) -> Self {
        Self {
            cols,
            rows,
            explored: vec![false; cols * rows],
        }
    }

    pub fn reset(&mut self) {
        self.explored.fill(false);
    }

    pub fn reveal_around(&mut self, world_x: f32, world_y: f32, tile_size: f32) {
        let pc = (world_x / tile_size).floor() as isize;
        let pr = (world_y / tile_size).floor() as isize;
        let radius = 11isize;
        let r2 = radius * radius;
        for dr in -radius..=radius {
            for dc in -radius..=radius {
                if dc * dc + dr * dr <= r2 {
                    let c = pc + dc;
                    let r = pr + dr;
                    if c >= 0 && r >= 0 && c < self.cols as isize && r < self.rows as isize {
                        self.explored[r as usize * self.cols + c as usize] = true;
                    }
                }
            }
        }
    }

    pub fn draw(
        &self,
        grid: &TileGrid,
        player: &Player,
        enemies: &[Enemy],
        time_sec: f32,
        top_offset_y: f32,
    ) {
        let cell = 2.0f32;
        let mw = self.cols as f32 * cell;
        let mh = self.rows as f32 * cell;
        let mx = screen_width() - mw - 14.0;
        let my = top_offset_y;

        draw_rectangle(mx - 4.0, my - 4.0, mw + 8.0, mh + 8.0, Color::new(0.03, 0.045, 0.05, 0.84));
        draw_rectangle_lines(
            mx - 4.0,
            my - 4.0,
            mw + 8.0,
            mh + 8.0,
            1.4,
            Color::new(0.76, 0.74, 0.68, 0.82),
        );

        for r in 0..self.rows {
            for c in 0..self.cols {
                let idx = r * self.cols + c;
                if !self.explored[idx] {
                    continue;
                }
                let col = match grid.tiles[idx] {
                    TileKind::Empty => Color::new(0.07, 0.12, 0.12, 0.55),
                    TileKind::Solid => Color::new(0.42, 0.45, 0.40, 0.92),
                    TileKind::Water => Color::new(0.18, 0.72, 0.72, 0.92),
                    TileKind::Spike => Color::new(0.90, 0.24, 0.34, 0.95),
                    TileKind::OneWay => Color::new(0.84, 0.82, 0.76, 0.80),
                };
                draw_rectangle(mx + c as f32 * cell, my + r as f32 * cell, cell, cell, col);
            }
        }

        // Discovered bell-lantern pips
        for e in enemies {
            if e.kind == EnemyKind::PogoOrb {
                let ec = (e.aabb.center_x() / grid.tile_size).floor() as isize;
                let er = (e.aabb.center_y() / grid.tile_size).floor() as isize;
                if ec >= 0 && er >= 0 && ec < self.cols as isize && er < self.rows as isize {
                    if self.explored[er as usize * self.cols + ec as usize] {
                        draw_circle(
                            mx + ec as f32 * cell + 1.0,
                            my + er as f32 * cell + 1.0,
                            1.8,
                            Color::new(1.0, 0.78, 0.40, 0.95),
                        );
                    }
                }
            }
        }

        // Pulsing hero marker
        let pc = player.aabb.center_x() / grid.tile_size;
        let pr = player.aabb.center_y() / grid.tile_size;
        let pulse = 2.6 + 0.9 * (time_sec * 5.5).sin();
        draw_circle(
            mx + pc * cell,
            my + pr * cell,
            pulse,
            Color::new(1.0, 0.96, 0.90, 0.98),
        );
    }
}
