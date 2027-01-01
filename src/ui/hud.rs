use std::f32::consts::{PI, TAU};

use macroquad::prelude::*;

use crate::enemy::{Enemy, EnemyKind};
use crate::level::world_graph::{LoreTabletDef, RoomDef, WorldGraph};
use crate::physics::collision::{TileGrid, TileKind};
use crate::player::Player;
use crate::render::textures::GameTextures;

/// Single-line Area Title Card (fade-in 0.55s -> hold 2.0s -> fade-out 0.95s = 3.5s).
/// Only re-triggers when entering a different `area_name`.
pub struct TitleCard {
    timer: f32,
    duration: f32,
    title: &'static str,
    last_area: &'static str,
}

impl TitleCard {
    pub fn new(area_name: &'static str) -> Self {
        Self {
            timer: 0.0,
            duration: 3.5,
            title: area_name,
            last_area: area_name,
        }
    }

    pub fn trigger(&mut self) {
        self.timer = 0.0;
    }

    pub fn reset_to(&mut self, area_name: &'static str) {
        self.title = area_name;
        self.last_area = area_name;
        self.timer = 0.0;
    }

    /// Shows the title card ONLY when `area_name` differs from the previously entered Area.
    pub fn show_if_new_area(&mut self, area_name: &'static str) -> bool {
        if area_name == self.last_area {
            return false;
        }
        self.last_area = area_name;
        self.title = area_name;
        self.timer = 0.0;
        true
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
        let alpha = if self.timer < 0.55 {
            let t = self.timer / 0.55;
            t * t * (3.0 - 2.0 * t)
        } else if self.timer < 2.55 {
            1.0
        } else {
            let t = 1.0 - (self.timer - 2.55) / 0.95;
            (t * t * (3.0 - 2.0 * t)).clamp(0.0, 1.0)
        };
        if alpha <= 0.01 {
            return;
        }

        let sw = screen_width();
        let sh = screen_height();
        let cx = sw * 0.5;
        let cy = sh * 0.42;
        let spread = 165.0 + alpha * 60.0;

        draw_rectangle(
            0.0,
            cy - 54.0,
            sw,
            108.0,
            Color::new(0.015, 0.025, 0.03, alpha * 0.36),
        );

        let ivory = Color::new(0.97, 0.94, 0.88, alpha);
        let ivory_dim = Color::new(0.84, 0.80, 0.72, alpha * 0.78);
        let shadow = Color::new(0.0, 0.0, 0.0, alpha * 0.78);

        let draw_ornament = |y: f32| {
            draw_line(cx - spread, y, cx - 12.0, y, 1.4, ivory_dim);
            draw_line(cx + 12.0, y, cx + spread, y, 1.4, ivory_dim);
            draw_line(
                cx - spread - 28.0,
                y,
                cx - spread,
                y,
                0.8,
                Color::new(0.9, 0.86, 0.78, alpha * 0.42),
            );
            draw_line(
                cx + spread,
                y,
                cx + spread + 28.0,
                y,
                0.8,
                Color::new(0.9, 0.86, 0.78, alpha * 0.42),
            );
            let d = 6.0;
            draw_triangle(vec2(cx, y - d), vec2(cx - d, y), vec2(cx + d, y), ivory);
            draw_triangle(vec2(cx, y + d), vec2(cx - d, y), vec2(cx + d, y), ivory_dim);
        };

        draw_ornament(cy - 34.0);
        draw_ornament(cy + 34.0);

        let title_size = 42.0;
        let title_m = measure_text(self.title, None, title_size as u16, 1.0);
        draw_text(
            self.title,
            cx - title_m.width * 0.5 + 2.5,
            cy + 14.0 + 2.5,
            title_size,
            shadow,
        );
        draw_text(
            self.title,
            cx - title_m.width * 0.5,
            cy + 14.0,
            title_size,
            ivory,
        );
    }
}

/// Full-screen transition fade curtain + delicate Silksong weaving silk-knot loading icon.
pub fn draw_transition_overlay(fade_alpha: f32, loading_alpha: f32, time_sec: f32) {
    if fade_alpha > 0.004 {
        draw_rectangle(
            0.0,
            0.0,
            screen_width(),
            screen_height(),
            Color::new(0.015, 0.020, 0.026, fade_alpha.clamp(0.0, 1.0)),
        );
    }
    if loading_alpha > 0.01 {
        let cx = screen_width() - 56.0;
        let cy = screen_height() - 56.0;
        let a = loading_alpha.clamp(0.0, 1.0);
        let ivory = Color::new(0.96, 0.93, 0.86, a);
        let silk_dim = Color::new(0.84, 0.80, 0.72, a * 0.48);

        draw_circle_lines(cx, cy, 18.0, 1.5, silk_dim);
        // Rotating silk thread arc
        let start = time_sec * 5.2;
        let segs = 12;
        for i in 0..segs {
            let t0 = i as f32 / segs as f32;
            let t1 = (i + 1) as f32 / segs as f32;
            let a0 = start + t0 * PI * 1.35;
            let a1 = start + t1 * PI * 1.35;
            let p0 = vec2(cx + a0.cos() * 18.0, cy + a0.sin() * 18.0);
            let p1 = vec2(cx + a1.cos() * 18.0, cy + a1.sin() * 18.0);
            draw_line(p0.x, p0.y, p1.x, p1.y, 2.2 * t1 + 0.5, Color::new(1.0, 0.96, 0.88, a * t1));
        }
        // Central spinning diamond knot
        let rot = -time_sec * 2.8;
        for k in 0..2 {
            let ang = rot + k as f32 * (TAU * 0.25);
            let dx = ang.cos() * 8.0;
            let dy = ang.sin() * 8.0;
            draw_line(cx - dx, cy - dy, cx + dx, cy + dy, 1.6, ivory);
        }
    }
}

pub fn draw_silksong_hud(player: &Player, time_sec: f32, tex: &GameTextures) {
    let sx = 46.0;
    let sy = 46.0;
    let outer_r = 28.0;
    let bind_ready = player.silk >= 60.0;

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

    draw_circle(sx, sy, outer_r + 3.0, Color::new(0.05, 0.06, 0.08, 0.88));
    draw_circle(sx, sy, outer_r - 1.0, Color::new(0.11, 0.12, 0.16, 0.95));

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

    draw_circle_lines(sx, sy, outer_r, 2.6, Color::new(0.88, 0.85, 0.78, 0.92));
    draw_circle_lines(sx, sy, outer_r - 5.0, 1.2, Color::new(0.55, 0.56, 0.62, 0.75));
    draw_circle_lines(sx, sy, 6.0, 1.4, Color::new(0.94, 0.91, 0.86, 0.85));

    // Active Binding spool channel ring
    if player.bind_blend > 0.05 {
        let bp = player.bind_progress.clamp(0.0, 1.0);
        let segs = 20;
        let max_seg = ((segs as f32) * bp).ceil() as usize;
        for i in 0..max_seg {
            let a0 = -PI * 0.5 + (i as f32 / segs as f32) * TAU;
            let a1 = -PI * 0.5 + ((i + 1) as f32 / segs as f32) * TAU;
            draw_line(
                sx + a0.cos() * (outer_r + 5.0),
                sy + a0.sin() * (outer_r + 5.0),
                sx + a1.cos() * (outer_r + 5.0),
                sy + a1.sin() * (outer_r + 5.0),
                3.0,
                Color::new(1.0, 0.96, 0.86, 0.95),
            );
        }
    }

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
    let notch_x = bar_x + bar_w * 0.60;
    draw_line(
        notch_x,
        bar_y - 3.0,
        notch_x,
        bar_y + bar_h + 3.0,
        1.4,
        Color::new(0.96, 0.82, 0.58, 0.9),
    );
    draw_rectangle_lines(bar_x, bar_y, bar_w, bar_h, 1.0, Color::new(0.68, 0.66, 0.62, 0.75));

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
            draw_triangle(
                vec2(mx - 8.0, my - 4.0),
                vec2(mx - 2.0, my - 7.0),
                vec2(mx - 7.0, my - 15.0),
                shade,
            );
            draw_triangle(
                vec2(mx + 2.0, my - 7.0),
                vec2(mx + 8.0, my - 4.0),
                vec2(mx + 7.0, my - 15.0),
                ivory,
            );
            draw_ellipse(mx, my, 9.0, 10.5, 0.0, ivory);
            let eye = Color::new(0.06, 0.07, 0.10, 1.0);
            draw_ellipse(mx - 3.3, my + 0.5, 1.9, 3.2, 0.0, eye);
            draw_ellipse(mx + 3.3, my + 0.5, 1.9, 3.2, 0.0, eye);
        } else {
            let empty_col = Color::new(0.28, 0.30, 0.34, 0.65);
            draw_ellipse(mx, my, 8.6, 10.0, 0.0, Color::new(0.04, 0.05, 0.07, 0.68));
            draw_circle_lines(mx, my, 8.6, 1.3, empty_col);
            draw_line(mx - 4.0, my - 5.0, mx + 3.0, my + 6.0, 1.0, empty_col);
        }
    }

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

    let rx = sx - 8.0;
    let ry = sy + outer_r + 18.0;
    let pulse_t = (player.currency_pulse_timer / 0.28).clamp(0.0, 1.0);
    let r_scale = 1.0 + pulse_t * 0.42;
    draw_texture_ex(
        &tex.radial_glow,
        rx - 14.0 * r_scale,
        ry - 14.0 * r_scale,
        Color::new(0.95, 0.24, 0.32, 0.32 + pulse_t * 0.38),
        DrawTextureParams {
            dest_size: Some(vec2(28.0 * r_scale, 28.0 * r_scale)),
            ..Default::default()
        },
    );
    draw_circle(rx, ry, 6.2 * r_scale, Color::new(0.84, 0.16, 0.25, 1.0));
    draw_circle(rx - 1.8, ry - 1.8, 2.0 * r_scale, Color::new(1.0, 0.66, 0.72, 0.9));
    draw_text(
        &format!("{}", player.rosaries),
        rx + 12.0,
        ry + 5.0,
        18.0 + pulse_t * 3.0,
        if pulse_t > 0.1 {
            Color::new(1.0, 0.98, 0.86, 1.0)
        } else {
            Color::new(0.96, 0.94, 0.90, 0.95)
        },
    );
}

/// Atmospheric dark-fantasy Lore Tablet inspection overlay.
pub fn draw_lore_overlay(tablet: Option<&LoreTabletDef>, alpha: f32) {
    let Some(t) = tablet else {
        return;
    };
    if alpha <= 0.01 {
        return;
    }
    let sw = screen_width();
    let sh = screen_height();
    let cx = sw * 0.5;
    let cy = sh * 0.48;
    draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.01, 0.016, 0.022, 0.64 * alpha));

    let box_w = 560.0f32.min(sw - 64.0);
    let box_h = 216.0f32;
    let bx = cx - box_w * 0.5;
    let by = cy - box_h * 0.5;

    draw_rectangle(bx, by, box_w, box_h, Color::new(0.022, 0.030, 0.038, 0.90 * alpha));
    let gold = Color::new(0.90, 0.84, 0.68, 0.78 * alpha);
    let ivory = Color::new(0.96, 0.93, 0.86, 0.96 * alpha);
    draw_rectangle_lines(bx, by, box_w, box_h, 1.4, gold);
    draw_line(cx - box_w * 0.36, by + 56.0, cx + box_w * 0.36, by + 56.0, 1.1, gold);

    let tm = measure_text(t.title, None, 26, 1.0);
    draw_text(t.title, cx - tm.width * 0.5, by + 40.0, 26.0, ivory);

    for (i, &line) in t.lines.iter().enumerate() {
        let lm = measure_text(line, None, 18, 1.0);
        draw_text(
            line,
            cx - lm.width * 0.5,
            by + 92.0 + i as f32 * 28.0,
            18.0,
            Color::new(0.88, 0.86, 0.80, 0.92 * alpha),
        );
    }

    let hint = "[W / Space / X] Close";
    let hm = measure_text(hint, None, 14, 1.0);
    draw_text(
        hint,
        cx - hm.width * 0.5,
        by + box_h - 18.0,
        14.0,
        Color::new(0.80, 0.76, 0.66, 0.72 * alpha),
    );
}

/// Layered crimson screen-edge vignette when the player loses a Mask.
pub fn draw_damage_vignette(timer: f32) {
    if timer <= 0.005 {
        return;
    }
    let alpha = (timer / 0.48).clamp(0.0, 1.0).powf(1.4) * 0.48;
    let sw = screen_width();
    let sh = screen_height();
    let layers = 4;
    for i in 0..layers {
        let t = (i + 1) as f32 / layers as f32;
        let thick = 24.0 + t * 52.0;
        let a = alpha * (1.0 - t * 0.62) * 0.62;
        let col = Color::new(0.76, 0.06, 0.12, a);
        draw_rectangle(0.0, 0.0, sw, thick, col);
        draw_rectangle(0.0, sh - thick, sw, thick, col);
        draw_rectangle(0.0, thick, thick, (sh - thick * 2.0).max(0.0), col);
        draw_rectangle(sw - thick, thick, thick, (sh - thick * 2.0).max(0.0), col);
    }
}

/// Multi-room World Minimap tracking visited rooms, connector doorways, and per-room fog-of-war.
pub struct WorldMinimap {
    visited: Vec<bool>,
    explored: Vec<Vec<bool>>,
    room_dims: Vec<(usize, usize)>,
}

impl WorldMinimap {
    pub fn new(world: &WorldGraph) -> Self {
        let rooms = world.rooms();
        let mut visited = vec![false; rooms.len()];
        let mut explored = Vec::with_capacity(rooms.len());
        let mut room_dims = Vec::with_capacity(rooms.len());
        for r in rooms {
            explored.push(vec![false; r.grid.cols * r.grid.rows]);
            room_dims.push((r.grid.cols, r.grid.rows));
        }
        if !visited.is_empty() {
            visited[0] = true;
        }
        Self {
            visited,
            explored,
            room_dims,
        }
    }

    pub fn reset(&mut self) {
        self.visited.fill(false);
        if !self.visited.is_empty() {
            self.visited[0] = true;
        }
        for exp in &mut self.explored {
            exp.fill(false);
        }
    }

    pub fn mark_visited(&mut self, room_idx: usize) {
        if room_idx < self.visited.len() {
            self.visited[room_idx] = true;
        }
    }

    pub fn reveal_around(&mut self, room_idx: usize, world_x: f32, world_y: f32, tile_size: f32) {
        if room_idx >= self.explored.len() {
            return;
        }
        self.visited[room_idx] = true;
        let (cols, rows) = self.room_dims[room_idx];
        let pc = (world_x / tile_size).floor() as isize;
        let pr = (world_y / tile_size).floor() as isize;
        let radius = 10isize;
        let r2 = radius * radius;
        let exp = &mut self.explored[room_idx];
        for dr in -radius..=radius {
            for dc in -radius..=radius {
                if dc * dc + dr * dr <= r2 {
                    let c = pc + dc;
                    let r = pr + dr;
                    if c >= 0 && r >= 0 && c < cols as isize && r < rows as isize {
                        exp[r as usize * cols + c as usize] = true;
                    }
                }
            }
        }
    }

    pub fn draw(
        &self,
        world: &WorldGraph,
        active_idx: usize,
        active_grid: &TileGrid,
        player: &Player,
        enemies: &[Enemy],
        time_sec: f32,
        top_offset_y: f32,
    ) {
        let rooms = world.rooms();
        let rw = 64.0f32;
        let rh = 38.0f32;
        let gap = 8.0f32;
        let count = rooms.len() as f32;
        let total_w = count * rw + (count - 1.0).max(0.0) * gap;
        let panel_x = screen_width() - total_w - 22.0;
        let panel_y = top_offset_y;

        draw_rectangle(
            panel_x - 6.0,
            panel_y - 6.0,
            total_w + 12.0,
            rh + 12.0,
            Color::new(0.025, 0.036, 0.044, 0.86),
        );
        draw_rectangle_lines(
            panel_x - 6.0,
            panel_y - 6.0,
            total_w + 12.0,
            rh + 12.0,
            1.4,
            Color::new(0.76, 0.74, 0.68, 0.80),
        );

        // Draw golden doorway connectors between visited adjacent rooms
        for (i, room) in rooms.iter().enumerate() {
            if !self.visited[i] {
                continue;
            }
            let rx = panel_x + room.map_pos.0 as f32 * (rw + gap);
            let ry = panel_y + room.map_pos.1 as f32 * (rh + gap);
            for g in &room.gates {
                if let Some(ti) = world.room_index(g.target_room) {
                    if self.visited[ti] && rooms[ti].map_pos.0 > room.map_pos.0 {
                        draw_rectangle(
                            rx + rw,
                            ry + rh * 0.56,
                            gap,
                            4.5,
                            Color::new(0.98, 0.84, 0.44, 0.90),
                        );
                    }
                }
            }
        }

        // Draw visited room cells
        for (i, room) in rooms.iter().enumerate() {
            if !self.visited[i] {
                continue;
            }
            let rx = panel_x + room.map_pos.0 as f32 * (rw + gap);
            let ry = panel_y + room.map_pos.1 as f32 * (rh + gap);
            let is_active = i == active_idx;
            let base = Color::new(
                room.map_color[0] * (if is_active { 0.48 } else { 0.34 }),
                room.map_color[1] * (if is_active { 0.48 } else { 0.34 }),
                room.map_color[2] * (if is_active { 0.48 } else { 0.34 }),
                0.92,
            );
            draw_rectangle(rx, ry, rw, rh, base);

            // Fog-of-war tile detail for explored tiles
            let (cols, rows) = self.room_dims[i];
            let cw = rw / cols as f32;
            let ch = rh / rows as f32;
            let grid: &TileGrid = if is_active { active_grid } else { &room.grid };
            let exp = &self.explored[i];
            for r in 0..rows {
                for c in 0..cols {
                    let idx = r * cols + c;
                    if !exp[idx] {
                        continue;
                    }
                    let col = match grid.tiles[idx] {
                        TileKind::Empty => continue,
                        TileKind::Solid => Color::new(0.54, 0.56, 0.50, 0.85),
                        TileKind::Water => Color::new(0.24, 0.82, 0.82, 0.90),
                        TileKind::Spike => Color::new(0.95, 0.28, 0.38, 0.95),
                        TileKind::OneWay => Color::new(0.90, 0.86, 0.78, 0.78),
                    };
                    draw_rectangle(rx + c as f32 * cw, ry + r as f32 * ch, cw.max(1.2), ch.max(1.2), col);
                }
            }

            let border = if is_active {
                Color::new(0.99, 0.95, 0.84, 0.98)
            } else {
                Color::new(room.map_color[0], room.map_color[1], room.map_color[2], 0.72)
            };
            draw_rectangle_lines(rx, ry, rw, rh, if is_active { 1.8 } else { 1.0 }, border);

            // Small warm golden Bench / Silk Shrine marker icons in visited rooms
            for b in &room.benches {
                let bx = rx + (b.x / grid.world_width()).clamp(0.0, 1.0) * rw;
                let by = ry + (b.floor_y / grid.world_height()).clamp(0.0, 1.0) * rh - 3.0;
                let gold = Color::new(1.0, 0.88, 0.54, 0.96);
                draw_rectangle(bx - 3.0, by - 1.5, 6.0, 2.2, gold);
                draw_line(bx - 2.2, by + 0.5, bx - 2.2, by + 2.8, 1.0, gold);
                draw_line(bx + 2.2, by + 0.5, bx + 2.2, by + 2.8, 1.0, gold);
            }

            // Active room lantern pips & pulsing hero marker
            if is_active {
                for e in enemies {
                    if e.kind == EnemyKind::PogoOrb {
                        let ex = rx + (e.aabb.center_x() / grid.world_width()) * rw;
                        let ey = ry + (e.aabb.center_y() / grid.world_height()) * rh;
                        draw_circle(ex, ey, 1.5, Color::new(1.0, 0.82, 0.42, 0.95));
                    }
                }
                let hx = rx + (player.aabb.center_x() / grid.world_width()).clamp(0.0, 1.0) * rw;
                let hy = ry + (player.aabb.center_y() / grid.world_height()).clamp(0.0, 1.0) * rh;
                let pulse = 2.4 + 0.8 * (time_sec * 5.5).sin();
                draw_circle(hx, hy, pulse, Color::new(1.0, 0.97, 0.90, 1.0));
            }
        }

        // Tiny subtle current area label below minimap
        let area = rooms[active_idx].area_name;
        let am = measure_text(area, None, 13, 1.0);
        draw_text(
            area,
            panel_x + total_w - am.width,
            panel_y + rh + 20.0,
            13.0,
            Color::new(0.86, 0.84, 0.78, 0.82),
        );
        let _ = std::mem::size_of::<RoomDef>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_card_suppresses_repeat_within_same_area_and_triggers_on_new_area() {
        let mut tc = TitleCard::new("MOSSGROTTO");
        assert!(!tc.show_if_new_area("MOSSGROTTO"));
        assert!(tc.show_if_new_area("SUNLIT CROSSING"));
        assert!(!tc.show_if_new_area("SUNLIT CROSSING"));
        assert!(tc.show_if_new_area("BONEBOTTOM OUTSKIRTS"));
        assert!(!tc.show_if_new_area("BONEBOTTOM OUTSKIRTS"));
    }

    #[test]
    fn world_minimap_tracks_visited_rooms_and_fog_of_war() {
        let world = WorldGraph::new_vertical_slice();
        let mut mm = WorldMinimap::new(&world);
        assert!(mm.visited[0]);
        assert!(!mm.visited[1]);

        mm.mark_visited(1);
        assert!(mm.visited[1]);
        mm.reveal_around(1, 200.0, 680.0, 40.0);
        assert!(mm.explored[1].iter().any(|&v| v));

        mm.reset();
        assert!(mm.visited[0]);
        assert!(!mm.visited[1]);
        assert!(mm.explored[1].iter().all(|&v| !v));
    }
}
