use crate::core::input::InputState;
use crate::core::tuning::TuningParams;
use crate::enemy::Enemy;
use crate::physics::aabb::Aabb;
use crate::physics::collision::TileGrid;

use super::fsm::{ActionState, LocomotionState, SlashDir};
use super::{Player, PlayerEvent};

const SPIKE_POGO_SYNTHETIC_ID: u32 = u32::MAX;

pub fn slash_hitbox(player_aabb: &Aabb, dir: SlashDir) -> Aabb {
    let cx = player_aabb.center_x();
    let cy = player_aabb.center_y();
    match dir {
        SlashDir::Right => Aabb::new(player_aabb.right() - 6.0, cy - 34.0, 74.0, 68.0),
        SlashDir::Left => Aabb::new(player_aabb.left() - 68.0, cy - 34.0, 74.0, 68.0),
        SlashDir::Up => Aabb::new(cx - 38.0, player_aabb.top() - 66.0, 76.0, 72.0),
        SlashDir::Down => Aabb::new(cx - 36.0, player_aabb.bottom() - 8.0, 72.0, 66.0),
    }
}

fn resolve_slash_dir(player: &Player, input: &InputState) -> SlashDir {
    // Wall-slide slash always swings away from the wall
    if let LocomotionState::WallSlide { wall_dir } = player.locomotion {
        return if wall_dir < 0 {
            SlashDir::Right
        } else {
            SlashDir::Left
        };
    }

    let grounded = player.locomotion == LocomotionState::Grounded;
    if input.up_held {
        SlashDir::Up
    } else if input.down_held && !grounded {
        SlashDir::Down
    } else if player.facing < 0 {
        SlashDir::Left
    } else {
        SlashDir::Right
    }
}

/// Returns `true` if hitstop should be triggered this tick.
pub fn update_action(
    player: &mut Player,
    dt: f32,
    input: &mut InputState,
    grid: &TileGrid,
    enemies: &mut [Enemy],
    tuning: &TuningParams,
    events: &mut Vec<PlayerEvent>,
) -> bool {
    let mut trigger_hitstop = false;

    // Cannot start a slash while dashing, hurt-stunned, mantling, binding, resting, inspecting, or dead
    if matches!(
        player.locomotion,
        LocomotionState::Dash { .. }
            | LocomotionState::HurtStun { .. }
            | LocomotionState::LedgeMantle { .. }
            | LocomotionState::Binding { .. }
            | LocomotionState::Resting { .. }
            | LocomotionState::Inspecting
            | LocomotionState::Dead { .. }
    ) {
        return false;
    }

    let current = std::mem::replace(&mut player.action, ActionState::Ready);
    match current {
        ActionState::Ready => {
            if player.slash_cooldown <= 0.0 && input.consume_slash() {
                let dir = resolve_slash_dir(player, input);
                if dir == SlashDir::Left {
                    player.facing = -1;
                } else if dir == SlashDir::Right {
                    player.facing = 1;
                }
                player.last_slash_dir = dir;
                player.slash_arc_facing = player.facing;
                player.slash_arc_duration =
                    (tuning.slash_active_ms + tuning.slash_recovery_ms) / 1000.0;
                player.slash_cooldown = tuning.slash_cooldown_ms / 1000.0;
                player.slash_seq = player.slash_seq.wrapping_add(1).max(1);
                player.slash_anticipation = 0.15;
                player.squash_spring.val = -0.09;
                player.squash_spring.vel = -0.8;
                player.action = ActionState::SlashStartup {
                    dir,
                    timer: tuning.slash_startup_ms / 1000.0,
                };
            }
        }
        ActionState::SlashStartup { dir, timer } => {
            let next = timer - dt;
            let dur = (tuning.slash_startup_ms / 1000.0).max(0.001);
            player.slash_anticipation = (1.0 - (next / dur).clamp(0.0, 1.0)).clamp(0.0, 1.0);
            if next <= 0.0 {
                player.slash_anticipation = 0.0;
                player.slash_arc_timer = player.slash_arc_duration;
                events.push(PlayerEvent::Slashed { dir });
                player.action = ActionState::SlashActive {
                    dir,
                    timer: tuning.slash_active_ms / 1000.0,
                    hit_ids: Vec::new(),
                };
                // Run immediate hit check on frame 1 of active slash
                if check_slash_hits(player, dir, grid, enemies, tuning, events) {
                    trigger_hitstop = true;
                }
            } else {
                player.action = ActionState::SlashStartup { dir, timer: next };
            }
        }
        ActionState::SlashActive {
            dir,
            timer,
            hit_ids,
        } => {
            player.action = ActionState::SlashActive {
                dir,
                timer,
                hit_ids,
            };
            if check_slash_hits(player, dir, grid, enemies, tuning, events) {
                trigger_hitstop = true;
            }
            if let ActionState::SlashActive {
                dir,
                timer,
                hit_ids,
            } = std::mem::replace(&mut player.action, ActionState::Ready)
            {
                let next = timer - dt;
                if next <= 0.0 {
                    player.action = ActionState::SlashRecovery {
                        dir,
                        timer: tuning.slash_recovery_ms / 1000.0,
                    };
                } else {
                    player.action = ActionState::SlashActive {
                        dir,
                        timer: next,
                        hit_ids,
                    };
                }
            }
        }
        ActionState::SlashRecovery { dir, timer } => {
            let next = timer - dt;
            if next <= 0.0 {
                player.action = ActionState::Ready;
            } else {
                player.action = ActionState::SlashRecovery { dir, timer: next };
            }
        }
    }

    trigger_hitstop
}

fn check_slash_hits(
    player: &mut Player,
    dir: SlashDir,
    grid: &TileGrid,
    enemies: &mut [Enemy],
    tuning: &TuningParams,
    events: &mut Vec<PlayerEvent>,
) -> bool {
    let mut trigger_hitstop = false;
    let hitbox = slash_hitbox(&player.aabb, dir);

    let ActionState::SlashActive { hit_ids, .. } = &mut player.action else {
        return false;
    };

    // Enemy hits (PatrolBeetle & PogoOrb)
    for enemy in enemies.iter_mut() {
        if !enemy.alive || hit_ids.contains(&enemy.id) {
            continue;
        }
        if hitbox.overlaps(&enemy.aabb) {
            hit_ids.push(enemy.id);
            let killed = enemy.take_hit(dir, tuning.recoil_vx);
            let hx = enemy.aabb.center_x();
            let hy = enemy.aabb.center_y();
            trigger_hitstop = true;

            if dir == SlashDir::Down {
                player.vy = tuning.pogo_velocity;
                player.air_dash_available = true;
                let silk_gain = enemy.silk_on_hit() * 0.75
                    + if killed { enemy.silk_kill_bonus() } else { 0.0 };
                player.silk = (player.silk + silk_gain).min(100.0);
                if killed {
                    player.rosaries += enemy.rosary_reward();
                }
                player.squash_spring.val = 0.24;
                player.squash_spring.vel = 1.5;
                player.scale_x = 0.80;
                player.scale_y = 1.24;
                events.push(PlayerEvent::Pogoed {
                    x: hx,
                    y: hy,
                    is_spike: false,
                });
            } else {
                let silk_gain = enemy.silk_on_hit()
                    + if killed { enemy.silk_kill_bonus() } else { 0.0 };
                player.silk = (player.silk + silk_gain).min(100.0);
                if killed {
                    player.rosaries += enemy.rosary_reward();
                }
                // Horizontal recoil
                let recoil_dir = match dir {
                    SlashDir::Right => -1.0,
                    SlashDir::Left => 1.0,
                    _ => 0.0,
                };
                if recoil_dir != 0.0 {
                    player.vx = recoil_dir * tuning.recoil_vx;
                }
                events.push(PlayerEvent::HitEnemy {
                    x: hx,
                    y: hy,
                    dir,
                    killed,
                    kind: enemy.kind,
                });
            }
        }
    }

    // Spike pogo (only when slashing downward)
    if dir == SlashDir::Down && !hit_ids.contains(&SPIKE_POGO_SYNTHETIC_ID) {
        if grid.overlaps_spike(&hitbox) {
            hit_ids.push(SPIKE_POGO_SYNTHETIC_ID);
            player.vy = tuning.pogo_velocity;
            player.air_dash_available = true;
            player.silk = (player.silk + 6.0).min(100.0);
            player.squash_spring.val = 0.24;
            player.squash_spring.vel = 1.5;
            player.scale_x = 0.80;
            player.scale_y = 1.24;
            trigger_hitstop = true;
            events.push(PlayerEvent::Pogoed {
                x: hitbox.center_x(),
                y: hitbox.bottom() - 16.0,
                is_spike: true,
            });
        }
    }

    trigger_hitstop
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::timestep::FIXED_DT;
    use crate::physics::collision::TileKind;

    fn test_room() -> TileGrid {
        let cols = 20;
        let rows = 12;
        let mut tiles = vec![TileKind::Empty; cols * rows];
        for c in 0..cols {
            tiles[c] = TileKind::Solid;
            tiles[(rows - 1) * cols + c] = TileKind::Solid;
        }
        for r in 0..rows {
            tiles[r * cols] = TileKind::Solid;
            tiles[r * cols + (cols - 1)] = TileKind::Solid;
        }
        TileGrid::new(cols, rows, 40.0, tiles)
    }

    #[test]
    fn coyote_time_allows_jump_after_leaving_ledge() {
        let tuning = TuningParams::default();
        let grid = test_room();
        let mut enemies = Vec::new();
        let mut events = Vec::new();
        let mut input = InputState::new();
        // Start mid-air with remaining coyote timer
        let mut player = Player::new(160.0, 160.0, &tuning);
        player.coyote_timer = 0.08;
        input.jump_buffer_ticks = 6;

        player.step_sim(FIXED_DT, &mut input, &grid, &mut enemies, &[], &tuning, &mut events);
        assert!(player.vy < -500.0);
        assert!(events.iter().any(|e| matches!(e, PlayerEvent::Jumped)));
    }

    #[test]
    fn jump_buffer_fires_on_landing() {
        let tuning = TuningParams::default();
        let grid = test_room();
        let mut enemies = Vec::new();
        let mut events = Vec::new();
        let mut input = InputState::new();
        // Floor is at y = 11 * 40 = 440; player height = 44 -> feet at 440 when y = 396
        let mut player = Player::new(160.0, 394.0, &tuning);
        player.vy = 200.0;
        player.locomotion = LocomotionState::Airborne;
        input.jump_buffer_ticks = 10;

        // Tick 1: lands on floor, Tick 2: buffered jump fires
        for _ in 0..3 {
            player.step_sim(FIXED_DT, &mut input, &grid, &mut enemies, &[], &tuning, &mut events);
            input.decay_buffers();
        }
        assert!(player.vy < -400.0);
        assert!(events.iter().any(|e| matches!(e, PlayerEvent::Jumped)));
    }

    #[test]
    fn dash_cancels_slash_recovery() {
        let tuning = TuningParams::default();
        let grid = test_room();
        let mut enemies = Vec::new();
        let mut events = Vec::new();
        let mut input = InputState::new();
        let mut player = Player::new(200.0, 396.0, &tuning);
        player.locomotion = LocomotionState::Grounded;
        player.action = ActionState::SlashRecovery {
            dir: SlashDir::Right,
            timer: 0.08,
        };
        input.dash_buffer_ticks = 8;

        player.step_sim(FIXED_DT, &mut input, &grid, &mut enemies, &[], &tuning, &mut events);
        assert_eq!(player.action, ActionState::Ready);
        assert!(matches!(player.locomotion, LocomotionState::Dash { .. }));
        assert!(events.iter().any(|e| matches!(e, PlayerEvent::Dashed { .. })));
    }

    #[test]
    fn down_slash_pogo_bounces_and_refreshes_air_dash() {
        let tuning = TuningParams::default();
        let grid = test_room();
        let mut orb = Enemy::new_pogo_orb(1, 200.0, 260.0);
        let mut enemies = vec![orb.clone()];
        let mut events = Vec::new();
        let mut input = InputState::new();
        let mut player = Player::new(205.0, 200.0, &tuning);
        player.locomotion = LocomotionState::Airborne;
        player.air_dash_available = false;
        player.vy = 220.0;
        player.action = ActionState::SlashActive {
            dir: SlashDir::Down,
            timer: 0.05,
            hit_ids: Vec::new(),
        };

        let hitstop = player.step_sim(
            FIXED_DT,
            &mut input,
            &grid,
            &mut enemies,
            &[],
            &tuning,
            &mut events,
        );
        orb = enemies[0].clone();
        assert!(hitstop);
        assert!(player.air_dash_available);
        assert!((player.vy - tuning.pogo_velocity).abs() < 20.0);
        assert!(orb.pulse_timer > 0.0);
        assert!(events.iter().any(|e| matches!(e, PlayerEvent::Pogoed { is_spike: false, .. })));
    }

    #[test]
    fn wall_jump_crosses_three_tile_shaft_without_stalling() {
        let tuning = TuningParams::default();
        let cols = 12;
        let rows = 14;
        let mut tiles = vec![TileKind::Empty; cols * rows];
        for c in 0..cols {
            tiles[c] = TileKind::Solid;
            tiles[(rows - 1) * cols + c] = TileKind::Solid;
        }
        for r in 0..rows {
            tiles[r * cols] = TileKind::Solid;
            tiles[r * cols + (cols - 1)] = TileKind::Solid;
        }
        // 3-tile inner shaft: left wall at col 3 (right edge x = 160), right wall at col 7 (left edge x = 280)
        for r in 1..rows - 1 {
            tiles[r * cols + 3] = TileKind::Solid;
            tiles[r * cols + 7] = TileKind::Solid;
        }
        let grid = TileGrid::new(cols, rows, 40.0, tiles);

        let mut enemies = Vec::new();
        let mut events = Vec::new();
        let mut input = InputState::new();
        // Start sliding on right wall: x = 280 - 24 = 256
        let start_y = 320.0;
        let mut player = Player::new(256.0, start_y, &tuning);
        player.locomotion = LocomotionState::WallSlide { wall_dir: 1 };
        player.vy = 100.0;
        input.jump_buffer_ticks = 8;

        let mut reached_left_wall = false;
        let ticks = (0.35 / FIXED_DT).round() as usize;
        for _ in 0..ticks {
            player.step_sim(
                FIXED_DT,
                &mut input,
                &grid,
                &mut enemies,
                &[],
                &tuning,
                &mut events,
            );
            input.decay_buffers();
            if grid.is_touching_wall(&player.aabb, -1)
                || player.locomotion == (LocomotionState::WallSlide { wall_dir: -1 })
            {
                reached_left_wall = true;
                break;
            }
        }

        assert!(
            reached_left_wall,
            "player stalled at x={:.1}, y={:.1}, vx={:.1}, vy={:.1}",
            player.aabb.x, player.aabb.y, player.vx, player.vy
        );
        assert!(
            player.aabb.y < start_y - 60.0,
            "expected significant upward climb, start_y={start_y}, end_y={:.1}",
            player.aabb.y
        );
    }

    #[test]
    fn wall_coyote_allows_jump_after_flicking_away() {
        let tuning = TuningParams::default();
        let cols = 12;
        let rows = 12;
        let mut tiles = vec![TileKind::Empty; cols * rows];
        for c in 0..cols {
            tiles[c] = TileKind::Solid;
            tiles[(rows - 1) * cols + c] = TileKind::Solid;
        }
        for r in 0..rows {
            tiles[r * cols] = TileKind::Solid;
            tiles[r * cols + (cols - 1)] = TileKind::Solid;
            tiles[r * cols + 7] = TileKind::Solid; // right wall at x = 280
        }
        let grid = TileGrid::new(cols, rows, 40.0, tiles);

        let mut enemies = Vec::new();
        let mut events = Vec::new();
        let mut input = InputState::new();
        let mut player = Player::new(256.0, 240.0, &tuning);
        player.locomotion = LocomotionState::WallSlide { wall_dir: 1 };
        player.vy = 80.0;

        // Flick stick left for 4 ticks (33ms) before pressing Jump
        input.move_x = -1;
        for _ in 0..4 {
            player.step_sim(
                FIXED_DT,
                &mut input,
                &grid,
                &mut enemies,
                &[],
                &tuning,
                &mut events,
            );
            input.decay_buffers();
        }

        // Now press Jump
        input.jump_buffer_ticks = 8;
        player.step_sim(
            FIXED_DT,
            &mut input,
            &grid,
            &mut enemies,
            &[],
            &tuning,
            &mut events,
        );

        assert!(
            events
                .iter()
                .any(|e| matches!(e, PlayerEvent::WallJumped { wall_dir: 1 })),
            "expected WallJumped off right wall, got events={events:?}"
        );
        assert!(player.vx < -300.0);
        assert!(player.vy < -500.0);
    }

    #[test]
    fn silk_gain_and_bind_restores_mask() {
        let tuning = TuningParams::default();
        let grid = test_room();
        let stalker = Enemy::new_moss_stalker(1, 240.0, 396.0);
        let mut enemies = vec![stalker];
        let mut events = Vec::new();
        let mut input = InputState::new();
        let mut player = Player::new(200.0, 396.0, &tuning);
        player.locomotion = LocomotionState::Grounded;
        player.hp = 4;
        player.silk = 45.0;
        player.action = ActionState::SlashActive {
            dir: SlashDir::Right,
            timer: 0.05,
            hit_ids: Vec::new(),
        };

        // Hit MossStalker -> grants +16 silk (45 -> 61)
        player.step_sim(FIXED_DT, &mut input, &grid, &mut enemies, &[], &tuning, &mut events);
        assert!((player.silk - 61.0).abs() < 0.01);

        // Press Bind -> enters 0.75s Binding channel, completes after 92 ticks (~0.77s)
        input.bind_pressed = true;
        player.invuln_timer = 1.2;
        player.step_sim(FIXED_DT, &mut input, &grid, &mut enemies, &[], &tuning, &mut events);
        assert!(matches!(player.locomotion, LocomotionState::Binding { .. }));
        for _ in 0..95 {
            player.step_sim(FIXED_DT, &mut input, &grid, &mut enemies, &[], &tuning, &mut events);
        }
        assert_eq!(player.hp, 5);
        assert!((player.silk - 1.0).abs() < 0.01);
        assert!(events.iter().any(|e| matches!(e, PlayerEvent::BoundHeal { .. })));
    }

    #[test]
    fn water_entry_cushions_fall_and_allows_water_leap() {
        let tuning = TuningParams::default();
        let mut grid = test_room();
        for r in 6..11 {
            for c in 4..10 {
                grid.tiles[r * grid.cols + c] = TileKind::Water;
            }
        }
        let mut enemies = Vec::new();
        let mut events = Vec::new();
        let mut input = InputState::new();
        let mut player = Player::new(240.0, 260.0, &tuning);
        player.vy = 500.0;

        // First step enters water -> emits WaterSplash and cushions vy (~240)
        player.step_sim(FIXED_DT, &mut input, &grid, &mut enemies, &[], &tuning, &mut events);
        assert!(player.in_water);
        assert!(player.vy < 320.0, "expected cushioned fall, got {}", player.vy);
        assert!(events.iter().any(|e| matches!(e, PlayerEvent::WaterSplash { entering: true, .. })));

        // Press Jump while swimming -> buoyant water-leap upward
        input.jump_buffer_ticks = 6;
        player.step_sim(FIXED_DT, &mut input, &grid, &mut enemies, &[], &tuning, &mut events);
        assert!(player.vy < -500.0, "expected water leap upward, got {}", player.vy);
        assert!(events.iter().any(|e| matches!(e, PlayerEvent::Jumped)));
    }

    #[test]
    fn water_leap_suppresses_duplicate_exit_splash() {
        let tuning = TuningParams::default();
        let mut grid = test_room();
        // Water starts at row 6 (y = 240)
        for r in 6..11 {
            for c in 4..10 {
                grid.tiles[r * grid.cols + c] = TileKind::Water;
            }
        }
        let mut enemies = Vec::new();
        let mut events = Vec::new();
        let mut input = InputState::new();
        let mut player = Player::new(240.0, 210.0, &tuning);
        player.in_water = true;
        player.water_splash_cooldown = 0.0;
        input.jump_buffer_ticks = 6;

        for _ in 0..20 {
            player.step_sim(FIXED_DT, &mut input, &grid, &mut enemies, &[], &tuning, &mut events);
            input.decay_buffers();
        }
        let splash_count = events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::WaterSplash { .. }))
            .count();
        assert_eq!(
            splash_count, 1,
            "expected exactly 1 splash on water leap exit, got {splash_count} ({events:?})"
        );
    }

    #[test]
    fn spring_damper_is_snappy_and_skid_emits_event() {
        let mut sp = crate::player::Spring1D { val: -0.28, vel: -1.8 };
        for _ in 0..36 {
            sp.step(0.0, 380.0, 36.0, FIXED_DT);
        }
        assert!(sp.val.abs() < 0.03, "expected snappy critically-damped settle, got {}", sp.val);

        let tuning = TuningParams::default();
        let grid = test_room();
        let mut enemies = Vec::new();
        let mut events = Vec::new();
        let mut input = InputState::new();
        let mut player = Player::new(200.0, 396.0, &tuning);
        player.locomotion = LocomotionState::Grounded;
        player.vx = 320.0;
        input.move_x = -1;

        player.step_sim(FIXED_DT, &mut input, &grid, &mut enemies, &[], &tuning, &mut events);
        assert!(
            events.iter().any(|e| matches!(e, PlayerEvent::Skidded { .. })),
            "expected Skidded event on sudden turnaround, got {events:?}"
        );
        assert!(player.skid_timer > 0.0);
    }

    #[test]
    fn short_jump_at_platform_lip_mantles_cleanly_onto_top() {
        let tuning = TuningParams::default();
        let mut grid = test_room();
        // Elevated solid platform at cols 8..=11, row 8 (top y = 320, left x = 320, right x = 480)
        for c in 8..=11 {
            grid.tiles[8 * grid.cols + c] = TileKind::Solid;
        }

        // (a) Left side: Foot-lip forgiveness (feet 8px below platform top y=320 -> bottom = 328 => y = 284)
        let mut enemies = Vec::new();
        let mut events = Vec::new();
        let mut input = InputState::new();
        let mut player_l = Player::new(294.0, 284.0, &tuning);
        player_l.locomotion = LocomotionState::Airborne;
        player_l.vx = 280.0;
        player_l.vy = 20.0;
        input.move_x = 1;

        player_l.step_sim(FIXED_DT, &mut input, &grid, &mut enemies, &[], &tuning, &mut events);
        assert_eq!(player_l.locomotion, LocomotionState::Grounded);
        assert!((player_l.aabb.bottom() - 320.0).abs() < 0.05);
        assert!(player_l.vx > 150.0, "foot-lip step-up should keep horizontal momentum, got {}", player_l.vx);
        assert!(events.iter().any(|e| matches!(e, PlayerEvent::Mantled { wall_dir: 1, .. })));

        // (b) Right side: Short jump catching mid-ledge (lip_gap = 24px -> bottom = 344 => y = 300)
        events.clear();
        let mut player_r = Player::new(482.0, 300.0, &tuning);
        player_r.locomotion = LocomotionState::Airborne;
        player_r.facing = -1;
        player_r.vx = -220.0;
        player_r.vy = -40.0;
        input.move_x = -1;

        let mut entered_mantle = false;
        for _ in 0..22 {
            player_r.step_sim(FIXED_DT, &mut input, &grid, &mut enemies, &[], &tuning, &mut events);
            if matches!(player_r.locomotion, LocomotionState::LedgeMantle { wall_dir: -1, .. }) {
                entered_mantle = true;
            }
            assert!(!grid.overlaps_solid(&player_r.aabb), "player clipped into solid during mantle");
        }
        assert!(entered_mantle, "expected right-side catch to enter LedgeMantle");
        assert_eq!(player_r.locomotion, LocomotionState::Grounded);
        assert!((player_r.aabb.bottom() - 320.0).abs() < 0.05);
        assert!(player_r.aabb.right() <= 480.0);
        assert!(events.iter().any(|e| matches!(e, PlayerEvent::Mantled { wall_dir: -1, .. })));
    }

    #[test]
    fn wall_slide_near_platform_top_holding_toward_wall_auto_mantles() {
        let tuning = TuningParams::default();
        let mut grid = test_room();
        for c in 8..=11 {
            grid.tiles[8 * grid.cols + c] = TileKind::Solid; // top = 320, left = 320
        }
        let mut enemies = Vec::new();
        let mut events = Vec::new();
        let mut input = InputState::new();
        // Sliding on left face of platform near top (x = 296, bottom = 342 => lip_gap = 22px)
        let mut player = Player::new(296.0, 298.0, &tuning);
        player.locomotion = LocomotionState::WallSlide { wall_dir: 1 };
        player.vy = 90.0;
        input.move_x = 1;

        let mut saw_mantle = false;
        for _ in 0..20 {
            player.step_sim(FIXED_DT, &mut input, &grid, &mut enemies, &[], &tuning, &mut events);
            if matches!(player.locomotion, LocomotionState::LedgeMantle { .. }) {
                saw_mantle = true;
            }
        }

        assert!(saw_mantle, "expected wall-slide near ledge top to trigger LedgeMantle");
        assert_eq!(player.locomotion, LocomotionState::Grounded);
        assert!((player.aabb.bottom() - 320.0).abs() < 0.05);
        assert!(player.aabb.x >= 320.0);
    }

    #[test]
    fn blocked_ceiling_ledge_refuses_mantle_and_never_clips_solid() {
        let tuning = TuningParams::default();
        let mut grid = test_room();
        // Platform at row 8 (y = 320..360), with solid ceiling block right above leaving only 40px (< player_h=44px)
        for c in 8..=11 {
            grid.tiles[8 * grid.cols + c] = TileKind::Solid;
            grid.tiles[6 * grid.cols + c] = TileKind::Solid; // gap is row 7 only = 40px tall
        }
        let mut enemies = Vec::new();
        let mut events = Vec::new();
        let mut input = InputState::new();
        let mut player = Player::new(296.0, 298.0, &tuning);
        player.locomotion = LocomotionState::WallSlide { wall_dir: 1 };
        player.vy = 60.0;
        input.move_x = 1;

        for _ in 0..20 {
            player.step_sim(FIXED_DT, &mut input, &grid, &mut enemies, &[], &tuning, &mut events);
            assert!(
                !matches!(player.locomotion, LocomotionState::LedgeMantle { .. }),
                "must NOT mantle into low ceiling gap"
            );
            assert!(!grid.overlaps_solid(&player.aabb), "player clipped into solid tile");
            assert!(
                player.aabb.right() <= 320.01,
                "player penetrated platform wall face: right={}",
                player.aabb.right()
            );
        }
    }

    #[test]
    fn player_slash_damages_enemy_and_gains_silk() {
        let tuning = TuningParams::default();
        let grid = test_room();
        let mut enemies = vec![Enemy::new_mossbound_husk(1, 240.0, 384.0)];
        let mut events = Vec::new();
        let mut input = InputState::new();
        let mut player = Player::new(200.0, 396.0, &tuning);
        player.locomotion = LocomotionState::Grounded;
        player.silk = 20.0;
        player.action = ActionState::SlashActive {
            dir: SlashDir::Right,
            timer: 0.05,
            hit_ids: Vec::new(),
        };

        let hitstop = player.step_sim(FIXED_DT, &mut input, &grid, &mut enemies, &[], &tuning, &mut events);
        assert!(hitstop);
        assert_eq!(enemies[0].hp, 5, "MossboundHusk should take 1 damage (6 -> 5)");
        assert!(matches!(enemies[0].state, crate::enemy::EnemyState::HurtStagger { .. }));
        assert!((player.silk - 44.0).abs() < 0.01, "expected +24 silk on Husk hit, got {}", player.silk);
    }

    #[test]
    fn down_slash_on_enemy_triggers_pogo_bounce() {
        let tuning = TuningParams::default();
        let grid = test_room();
        let mut enemies = vec![Enemy::new_spore_wasp(1, 200.0, 260.0)];
        let mut events = Vec::new();
        let mut input = InputState::new();
        let mut player = Player::new(204.0, 200.0, &tuning);
        player.locomotion = LocomotionState::Airborne;
        player.air_dash_available = false;
        player.vy = 220.0;
        player.action = ActionState::SlashActive {
            dir: SlashDir::Down,
            timer: 0.05,
            hit_ids: Vec::new(),
        };

        let hitstop = player.step_sim(FIXED_DT, &mut input, &grid, &mut enemies, &[], &tuning, &mut events);
        assert!(hitstop);
        assert!(player.air_dash_available);
        assert!((player.vy - tuning.pogo_velocity).abs() < 25.0);
        assert_eq!(enemies[0].hp, 1);
        assert!(events.iter().any(|e| matches!(e, PlayerEvent::Pogoed { is_spike: false, .. })));
    }

    #[test]
    fn bind_heals_mask_after_channel_and_cancels_when_damaged() {
        let tuning = TuningParams::default();
        let grid = test_room();
        let mut enemies = Vec::new();
        let mut events = Vec::new();
        let mut input = InputState::new();
        let mut player = Player::new(200.0, 396.0, &tuning);
        player.locomotion = LocomotionState::Grounded;
        player.hp = 3;
        player.silk = 70.0;
        input.bind_pressed = true;

        // Start channel -> enters Binding without instant heal
        player.step_sim(FIXED_DT, &mut input, &grid, &mut enemies, &[], &tuning, &mut events);
        assert!(matches!(player.locomotion, LocomotionState::Binding { .. }));
        assert_eq!(player.hp, 3);
        assert!((player.silk - 70.0).abs() < 0.01);

        // Complete 0.75s channel -> +1 HP, -60 Silk
        for _ in 0..95 {
            player.step_sim(FIXED_DT, &mut input, &grid, &mut enemies, &[], &tuning, &mut events);
        }
        assert_eq!(player.hp, 4);
        assert!((player.silk - 10.0).abs() < 0.01);
        assert!(events.iter().any(|e| matches!(e, PlayerEvent::BoundHeal { .. })));

        // Interruption test: start Binding with 65 silk, enemy collides mid-channel -> aborts heal & damages
        events.clear();
        player.silk = 65.0;
        player.invuln_timer = 0.0;
        input.bind_pressed = true;
        player.step_sim(FIXED_DT, &mut input, &grid, &mut enemies, &[], &tuning, &mut events);
        assert!(matches!(player.locomotion, LocomotionState::Binding { .. }));
        let mut attacker = vec![Enemy::new_moss_stalker(9, player.aabb.x, player.aabb.y)];
        player.step_sim(FIXED_DT, &mut input, &grid, &mut attacker, &[], &tuning, &mut events);
        assert_eq!(player.hp, 3, "interrupted Bind should NOT heal and must take 1 damage");
        assert!(matches!(player.locomotion, LocomotionState::HurtStun { .. }));
        assert!(events.iter().any(|e| matches!(e, PlayerEvent::BindInterrupted { .. })));
    }

    #[test]
    fn invulnerability_frames_prevent_consecutive_damage() {
        let tuning = TuningParams::default();
        let grid = test_room();
        let mut enemies = vec![Enemy::new_moss_stalker(1, 200.0, 396.0)];
        let mut events = Vec::new();
        let mut input = InputState::new();
        let mut player = Player::new(200.0, 396.0, &tuning);
        player.hp = 5;

        // First collision takes 1 mask and grants 1.0s i-frames
        player.step_sim(FIXED_DT, &mut input, &grid, &mut enemies, &[], &tuning, &mut events);
        assert_eq!(player.hp, 4);
        assert!(player.invuln_timer > 0.9);

        // Place enemy directly on player again during i-frames -> must NOT take second hit
        for _ in 0..30 {
            enemies[0].aabb.x = player.aabb.x;
            enemies[0].aabb.y = player.aabb.y;
            player.step_sim(FIXED_DT, &mut input, &grid, &mut enemies, &[], &tuning, &mut events);
        }
        assert_eq!(player.hp, 4, "i-frames must block consecutive hits");
    }

    #[test]
    fn room_transition_resets_enemy_pool_cleanly() {
        let world = crate::level::world_graph::WorldGraph::new_vertical_slice();
        let mut pool = crate::enemy::EnemyPool::new();
        let r0 = world.room(0);
        let r1 = world.room(1);

        pool.spawn_room(&r0.enemy_spawns);
        let cap_before = pool.capacity();
        assert_eq!(pool.len(), r0.enemy_spawns.len());
        // Kill / damage Room 0 enemies
        pool.as_mut_slice()[0].hp = 0;
        pool.as_mut_slice()[0].alive = false;

        // Swap to Room 1 -> fresh enemies, zero heap growth
        pool.spawn_room(&r1.enemy_spawns);
        assert_eq!(pool.len(), r1.enemy_spawns.len());
        assert_eq!(pool.capacity(), cap_before);
        for e in pool.as_slice() {
            assert!(e.alive);
            assert_eq!(e.hp, e.max_hp);
            assert_eq!(e.state, crate::enemy::EnemyState::Patrol);
        }
    }

    #[test]
    fn bench_rest_heals_full_masks_and_updates_checkpoint() {
        let tuning = TuningParams::default();
        let world = crate::level::world_graph::WorldGraph::new_vertical_slice();
        let r0 = world.room(0);
        let bench = r0.benches[0];
        let mut checkpoint = crate::level::world_graph::CheckpointState::initial(&world);
        assert_eq!(checkpoint.bench_id, None);

        let mut player = Player::new(bench.x - 12.0, bench.floor_y - 44.0, &tuning);
        player.locomotion = LocomotionState::Grounded;
        player.hp = 2;
        let mut input = InputState::new();
        input.up_pressed = true;
        let mut events = Vec::new();

        let rested = player.try_rest_at_bench(r0.id, &r0.benches, &mut input, &mut checkpoint, &mut events);
        assert!(rested.is_some());
        assert_eq!(player.hp, player.max_hp);
        assert!(matches!(player.locomotion, LocomotionState::Resting { .. }));
        assert_eq!(checkpoint.room_id, r0.id);
        assert_eq!(checkpoint.bench_id, Some(bench.id));
        assert!(events.iter().any(|e| matches!(e, PlayerEvent::RestedAtBench { .. })));
    }

    #[test]
    fn movement_or_jump_exits_resting_state_cleanly() {
        let tuning = TuningParams::default();
        let grid = test_room();
        let mut enemies = Vec::new();
        let mut events = Vec::new();
        let mut input = InputState::new();
        let mut player = Player::new(140.0, 396.0, &tuning);
        player.locomotion = LocomotionState::Resting {
            bench_x: 140.0,
            bench_floor_y: 440.0,
            seat_facing: 1,
        };

        input.move_x = 1;
        player.step_sim(FIXED_DT, &mut input, &grid, &mut enemies, &[], &tuning, &mut events);
        assert_eq!(player.locomotion, LocomotionState::Grounded);
        assert!(events.iter().any(|e| matches!(e, PlayerEvent::StoodUpFromBench)));

        // Re-seat and stand via Jump
        events.clear();
        player.locomotion = LocomotionState::Resting {
            bench_x: 140.0,
            bench_floor_y: 440.0,
            seat_facing: 1,
        };
        input.move_x = 0;
        input.jump_buffer_ticks = 6;
        player.step_sim(FIXED_DT, &mut input, &grid, &mut enemies, &[], &tuning, &mut events);
        assert_eq!(player.locomotion, LocomotionState::Airborne);
        assert!(player.vy < -400.0);
        assert!(events.iter().any(|e| matches!(e, PlayerEvent::StoodUpFromBench)));
    }

    #[test]
    fn death_in_other_room_respawns_at_last_bench_and_resets_enemies() {
        let tuning = TuningParams::default();
        let world = crate::level::world_graph::WorldGraph::new_vertical_slice();
        let r0 = world.room(0);
        let r1 = world.room(1);
        let mut checkpoint = crate::level::world_graph::CheckpointState::initial(&world);
        checkpoint.set_bench(r0.id, &r0.benches[0]);

        let mut enemy_pool = crate::enemy::EnemyPool::new();
        enemy_pool.spawn_room(&r1.enemy_spawns);
        enemy_pool.as_mut_slice()[0].alive = false;

        let mut player = Player::new(300.0, 676.0, &tuning);
        player.hp = 1;
        let mut events = Vec::new();
        let mut input = InputState::new();
        let mut killer = vec![Enemy::new_moss_stalker(99, 300.0, 676.0)];

        // Lethal hit starts Dead sequence (1.0s)
        player.step_sim(FIXED_DT, &mut input, &r1.grid, &mut killer, &[], &tuning, &mut events);
        assert!(matches!(player.locomotion, LocomotionState::Dead { .. }));
        assert_eq!(player.hp, 0);

        // Advance 1.05s -> emits DeathRespawnReady
        for _ in 0..130 {
            player.step_sim(FIXED_DT, &mut input, &r1.grid, &mut killer, &[], &tuning, &mut events);
        }
        assert!(events.iter().any(|e| matches!(e, PlayerEvent::DeathRespawnReady)));

        // Trigger checkpoint transition swap
        let mut tc = crate::level::transition::TransitionController::new();
        tc.trigger_checkpoint_respawn(checkpoint);
        let (swap, _) = tc.step(FIXED_DT);
        assert_eq!(swap, Some(crate::level::transition::SwapTarget::Checkpoint(checkpoint)));

        let target_room = world.room(world.room_index(checkpoint.room_id).unwrap());
        enemy_pool.spawn_room(&target_room.enemy_spawns);
        let bench = checkpoint.bench_id.and_then(|bid| target_room.bench_by_id(bid));
        player.respawn_at_checkpoint(&checkpoint, bench);

        assert_eq!(target_room.id, r0.id);
        assert_eq!(player.hp, player.max_hp);
        assert!(matches!(player.locomotion, LocomotionState::Resting { .. }));
        assert!(enemy_pool.as_slice().iter().all(|e| e.alive && e.hp == e.max_hp));
    }

    #[test]
    fn death_without_bench_falls_back_to_initial_room_spawn() {
        let tuning = TuningParams::default();
        let world = crate::level::world_graph::WorldGraph::new_vertical_slice();
        let cp = crate::level::world_graph::CheckpointState::initial(&world);
        assert_eq!(cp.room_id, world.room(0).id);
        assert_eq!(cp.bench_id, None);

        let mut player = Player::new(800.0, 500.0, &tuning);
        player.hp = 0;
        player.respawn_at_checkpoint(&cp, None);
        assert_eq!(player.hp, player.max_hp);
        assert_eq!(player.locomotion, LocomotionState::Grounded);
        assert!((player.aabb.x - cp.spawn_x).abs() < 0.01);
        assert!((player.aabb.y - cp.spawn_y).abs() < 0.01);
    }

    #[test]
    fn lever_slash_opens_gate_and_persists_across_room_swap_and_bench_respawn() {
        let world = crate::level::world_graph::WorldGraph::new_vertical_slice();
        let r0 = world.room(0);
        let r1 = world.room(1);
        let mut progress = crate::level::progress::WorldProgress::new();
        let mut grid = r0.grid.clone();
        let mut ia = crate::level::interactables::RoomInteractables::new();
        ia.spawn_room(r0, &progress, &mut grid);

        // Gate initially blocks col 24, row 14..=17
        assert!(grid.is_solid_cell(24, 16));
        let lever_rect = ia.levers[0].aabb;
        let mut events = Vec::new();
        assert!(ia.handle_slash(&lever_rect, 1, &mut grid, &mut progress, &mut events));
        assert!(ia.levers[0].triggered);
        assert!(ia.gates[0].open);
        assert!(!grid.is_solid_cell(24, 16));

        // Swap to Room 1 and back to Room 0 -> gate remains permanently open!
        let mut grid1 = r1.grid.clone();
        ia.spawn_room(r1, &progress, &mut grid1);
        let mut grid0_re = r0.grid.clone();
        ia.spawn_room(r0, &progress, &mut grid0_re);
        assert!(ia.levers[0].triggered);
        assert!(ia.gates[0].open);
        assert!(!grid0_re.is_solid_cell(24, 16));
    }

    #[test]
    fn breakable_wall_shatters_after_hits_and_persists_across_room_swap() {
        let world = crate::level::world_graph::WorldGraph::new_vertical_slice();
        let r0 = world.room(0);
        let r1 = world.room(1);
        let mut progress = crate::level::progress::WorldProgress::new();
        let mut grid = r0.grid.clone();
        let mut ia = crate::level::interactables::RoomInteractables::new();
        ia.spawn_room(r0, &progress, &mut grid);

        let wall_box = ia.walls[0].aabb;
        let col = ia.walls[0].def.col as isize;
        let row = ia.walls[0].def.row_top as isize;
        assert!(grid.is_solid_cell(col, row));

        let mut events = Vec::new();
        // Same slash_id twice must only count once
        assert!(ia.handle_slash(&wall_box, 1, &mut grid, &mut progress, &mut events));
        assert!(!ia.handle_slash(&wall_box, 1, &mut grid, &mut progress, &mut events));
        assert_eq!(ia.walls[0].hp, 2);
        assert!(grid.is_solid_cell(col, row));

        assert!(ia.handle_slash(&wall_box, 2, &mut grid, &mut progress, &mut events));
        assert_eq!(ia.walls[0].hp, 1);
        assert!(ia.handle_slash(&wall_box, 3, &mut grid, &mut progress, &mut events));
        assert!(ia.walls[0].broken);
        assert!(!grid.is_solid_cell(col, row));

        // Swap out and back -> wall stays shattered
        let mut grid1 = r1.grid.clone();
        ia.spawn_room(r1, &progress, &mut grid1);
        let mut grid0_re = r0.grid.clone();
        ia.spawn_room(r0, &progress, &mut grid0_re);
        assert!(ia.walls[0].broken);
        assert!(!grid0_re.is_solid_cell(col, row));
    }

    #[test]
    fn destructible_prop_drops_currency_and_updates_persistent_rosaries() {
        let world = crate::level::world_graph::WorldGraph::new_vertical_slice();
        let r0 = world.room(0);
        let mut progress = crate::level::progress::WorldProgress::new();
        let mut grid = r0.grid.clone();
        let mut ia = crate::level::interactables::RoomInteractables::new();
        ia.spawn_room(r0, &progress, &mut grid);

        let prop_box = ia.props[0].aabb;
        let mut events = Vec::new();
        assert!(ia.handle_slash(&prop_box, 1, &mut grid, &mut progress, &mut events));
        assert!(ia.props[0].broken);
        let active_drops = ia.pickups.iter().filter(|p| p.active).count();
        assert_eq!(active_drops, ia.props[0].def.drop_count as usize);

        // Advance simulation with player standing near drops -> pickups magnetize and add to progress.rosaries
        let player_box = Aabb::new(prop_box.x - 16.0, prop_box.y - 16.0, 24.0, 44.0);
        for _ in 0..90 {
            ia.update_sim(FIXED_DT, &grid, &player_box, &mut progress, &mut events);
        }
        assert!(progress.rosaries >= (ia.props[0].def.drop_count as u32) * 5);
    }

    #[test]
    fn lore_tablet_inspect_opens_and_closes_cleanly() {
        let tuning = TuningParams::default();
        let world = crate::level::world_graph::WorldGraph::new_vertical_slice();
        let r0 = world.room(0);
        let tablet = r0.lore_tablets[0];
        let mut player = Player::new(tablet.x - 12.0, tablet.floor_y - 44.0, &tuning);
        player.locomotion = LocomotionState::Grounded;
        let mut input = InputState::new();

        input.up_pressed = true;
        assert!(player.try_interact_lore(&r0.lore_tablets, &mut input));
        assert_eq!(player.locomotion, LocomotionState::Inspecting);
        assert!(player.active_lore.is_some());

        // Close with Jump
        input.jump_buffer_ticks = 6;
        assert!(player.try_interact_lore(&r0.lore_tablets, &mut input));
        assert_eq!(player.locomotion, LocomotionState::Grounded);
        assert!(player.active_lore.is_none());
    }
}
