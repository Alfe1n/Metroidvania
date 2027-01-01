use macroquad::prelude::*;

use crate::enemy::{Enemy, EnemyKind};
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

pub fn draw_detailed_enemies(
    enemies: &[Enemy],
    time_sec: f32,
    tex: &GameTextures,
    show_hitboxes: bool,
) {
    for e in enemies {
        if !e.alive {
            if e.kind == EnemyKind::PatrolBeetle {
                let cx = e.spawn_x + e.aabb.w * 0.5;
                let cy = e.spawn_y + e.aabb.h * 0.5;
                draw_circle_lines(cx, cy, 10.0, 1.2, Color::new(0.45, 0.68, 0.55, 0.30));
            }
            continue;
        }

        let flash = e.hit_flash_timer > 0.0;
        let jolt_x = if flash {
            (e.hit_flash_timer * 180.0).sin() * 2.5
        } else {
            0.0
        };
        let cx = e.aabb.center_x() + jolt_x;
        let cy = e.aabb.center_y();
        let puff = if flash { 1.12 } else { 1.0 };

        if flash {
            let fa = (e.hit_flash_timer / 0.11).clamp(0.0, 1.0) * 0.72;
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

                let pulse = (1.0 + e.pulse_timer * 2.0 + (time_sec * 3.1 + e.bob_phase).sin() * 0.05) * puff;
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

                // Ornate dark bronze bell cap & lantern rim
                let bronze = if flash { WHITE } else { Color::new(0.24, 0.19, 0.14, 1.0) };
                let bronze_hi = if flash { WHITE } else { Color::new(0.62, 0.49, 0.32, 1.0) };
                draw_ellipse(cx, cy - 13.0, 13.0 * puff, 6.0 * puff, 0.0, bronze);
                draw_line(cx - 12.0 * puff, cy - 12.0, cx + 12.0 * puff, cy - 12.0, 2.0, bronze_hi);
                draw_circle(cx, cy - 19.0, 3.5 * puff, bronze_hi);

                // Luminous amber lantern core
                let core_r = 13.0 * pulse;
                let outer_col = if flash {
                    WHITE
                } else {
                    Color::new(1.0, 0.72, 0.36, 0.98)
                };
                let inner_col = if flash {
                    WHITE
                } else {
                    Color::new(1.0, 0.95, 0.78, 1.0)
                };
                draw_circle(cx, cy, core_r, outer_col);
                draw_circle(cx, cy - 2.0, core_r * 0.55, inner_col);
                draw_circle_lines(cx, cy, core_r + 2.5, 1.8, bronze_hi);
                // Bottom bell finial
                draw_triangle(
                    vec2(cx - 4.0 * puff, cy + core_r + 1.0),
                    vec2(cx + 4.0 * puff, cy + core_r + 1.0),
                    vec2(cx, cy + core_r + 8.0 * puff),
                    bronze_hi,
                );
            }
            EnemyKind::PatrolBeetle => {
                // Soft contact shadow on mossy stone
                draw_ellipse(
                    cx,
                    e.aabb.bottom() + 1.0,
                    e.aabb.w * 0.56 * puff,
                    4.0,
                    0.0,
                    Color::new(0.0, 0.0, 0.0, 0.48),
                );

                let shell_dark = if flash {
                    WHITE
                } else {
                    Color::new(0.11, 0.14, 0.18, 1.0)
                };
                let shell_mid = if flash {
                    WHITE
                } else {
                    Color::new(0.22, 0.28, 0.34, 1.0)
                };
                let shell_spec = if flash {
                    WHITE
                } else {
                    Color::new(0.46, 0.58, 0.60, 0.85)
                };
                let moss_tuft = if flash {
                    WHITE
                } else {
                    Color::new(0.24, 0.58, 0.32, 0.95)
                };

                // Articulated skittering chitin legs
                let step = (e.bob_phase * 4.5).sin() * 4.5;
                for i in -1..=1 {
                    let lx = cx + i as f32 * 9.5;
                    let knee = vec2(lx + i as f32 * 2.0, cy + 8.0);
                    let foot = vec2(lx + step * (i as f32), e.aabb.bottom());
                    draw_line(lx, cy + 4.0, knee.x, knee.y, 2.5, shell_mid);
                    draw_line(knee.x, knee.y, foot.x, foot.y, 1.8, shell_spec);
                }

                // Multi-plate armored shell
                draw_ellipse(cx, cy + 2.0, e.aabb.w * 0.54 * puff, e.aabb.h * 0.54 * puff, 0.0, shell_dark);
                draw_ellipse(cx - 2.0, cy - 1.0, e.aabb.w * 0.46 * puff, e.aabb.h * 0.38 * puff, 0.0, shell_mid);
                // Specular ridge & shell plate seam lines
                draw_line(cx - 10.0, cy - 7.0, cx + 8.0, cy - 7.0, 2.0, shell_spec);
                draw_line(cx - 4.0, cy - 10.0, cx - 4.0, cy + 9.0, 1.4, shell_dark);
                draw_line(cx + 5.0, cy - 9.0, cx + 5.0, cy + 9.0, 1.4, shell_dark);

                // Moss tufts growing along carapace
                draw_circle(cx - 6.0, cy - 9.0, 4.0 * puff, moss_tuft);
                draw_circle(cx + 2.0, cy - 10.0, 3.2 * puff, moss_tuft);

                // Glowing amber eyes & forward mandibles
                if !flash {
                    let f = e.dir as f32;
                    let ex = cx + f * 12.0;
                    draw_texture_ex(
                        &tex.radial_glow,
                        ex - 10.0,
                        cy - 9.0,
                        Color::new(1.0, 0.72, 0.30, 0.45),
                        DrawTextureParams {
                            dest_size: Some(vec2(20.0, 20.0)),
                            ..Default::default()
                        },
                    );
                    draw_circle(ex, cy + 1.0, 3.2, Color::new(1.0, 0.86, 0.54, 1.0));
                    // Curved horn/mandible
                    draw_line(
                        ex + f * 3.0,
                        cy + 5.0,
                        ex + f * 10.0,
                        cy + 2.0,
                        2.0,
                        shell_spec,
                    );
                }

                // Subtle health pips when damaged
                if e.hp < e.max_hp {
                    for i in 0..e.max_hp {
                        let px = cx - 10.0 + i as f32 * 10.0;
                        let col = if i < e.hp {
                            Color::new(0.96, 0.32, 0.42, 0.95)
                        } else {
                            Color::new(0.18, 0.20, 0.28, 0.8)
                        };
                        draw_circle(px, e.aabb.top() - 9.0, 2.8, col);
                    }
                }
            }
            EnemyKind::CavernWasp => {
                let f = e.dir as f32;
                let flap = (time_sec * 42.0 + e.bob_phase).sin();
                // Soft emerald-gold aura behind hovering wasp
                draw_texture_ex(
                    &tex.radial_glow,
                    cx - 32.0,
                    cy - 32.0,
                    if flash {
                        Color::new(1.0, 1.0, 1.0, 0.65)
                    } else {
                        Color::new(0.68, 0.94, 0.62, 0.22)
                    },
                    DrawTextureParams {
                        dest_size: Some(vec2(64.0, 64.0)),
                        ..Default::default()
                    },
                );
                // Rapidly fluttering translucent wings
                let wing_col = if flash {
                    WHITE
                } else {
                    Color::new(0.84, 0.96, 0.94, 0.58)
                };
                draw_ellipse(
                    cx - f * 4.0,
                    cy - 10.0 + flap * 4.0,
                    12.0 * puff,
                    5.5 * puff,
                    -0.35 * f,
                    wing_col,
                );
                draw_ellipse(
                    cx - f * 9.0,
                    cy - 7.0 - flap * 3.0,
                    9.0 * puff,
                    4.0 * puff,
                    -0.55 * f,
                    wing_col,
                );

                // Dark striped abdomen & amber thorax
                let body_dark = if flash {
                    WHITE
                } else {
                    Color::new(0.12, 0.14, 0.16, 1.0)
                };
                let amber = if flash {
                    WHITE
                } else {
                    Color::new(0.86, 0.62, 0.24, 1.0)
                };
                draw_ellipse(cx - f * 5.0, cy + 2.0, 11.0 * puff, 7.0 * puff, 0.2 * f, body_dark);
                draw_line(cx - f * 6.0, cy - 4.0, cx - f * 6.0, cy + 8.0, 2.2, amber);
                draw_ellipse(cx + f * 6.0, cy, 8.5 * puff, 7.5 * puff, 0.0, body_dark);
                // Stinger
                draw_triangle(
                    vec2(cx - f * 13.0 * puff, cy + 1.0),
                    vec2(cx - f * 13.0 * puff, cy + 5.0),
                    vec2(cx - f * 21.0 * puff, cy + 6.0),
                    amber,
                );
                // Glowing emerald-gold eye
                if !flash {
                    draw_circle(cx + f * 10.0, cy - 1.0, 3.0, Color::new(0.95, 0.98, 0.62, 1.0));
                }
                if e.hp < e.max_hp {
                    for i in 0..e.max_hp {
                        let px = cx - 5.0 + i as f32 * 10.0;
                        let col = if i < e.hp {
                            Color::new(0.96, 0.32, 0.42, 0.95)
                        } else {
                            Color::new(0.18, 0.20, 0.28, 0.8)
                        };
                        draw_circle(px, e.aabb.top() - 9.0, 2.8, col);
                    }
                }
            }
        }

        if show_hitboxes {
            draw_rectangle_lines(e.aabb.x, e.aabb.y, e.aabb.w, e.aabb.h, 1.5, LIME);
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
