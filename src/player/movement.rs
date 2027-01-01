use crate::core::input::InputState;
use crate::core::tuning::TuningParams;
use crate::physics::collision::TileGrid;

use super::fsm::{ActionState, LocomotionState};
use super::{Player, PlayerEvent};

fn move_towards(current: f32, target: f32, max_delta: f32) -> f32 {
    if (target - current).abs() <= max_delta {
        target
    } else {
        current + (target - current).signum() * max_delta
    }
}

fn try_start_ledge_mantle_or_step_up(
    player: &mut Player,
    input: &mut InputState,
    grid: &TileGrid,
    tuning: &TuningParams,
    events: &mut Vec<PlayerEvent>,
    wall_dir: i8,
    pre_vx: f32,
    allow_foot_lip_only: bool,
) -> bool {
    let max_lip_gap = if allow_foot_lip_only { 10.0 } else { 38.0 };
    let Some(target) = grid.find_ledge_target(&player.aabb, wall_dir, max_lip_gap, 5.0) else {
        return false;
    };

    if target.lip_gap <= 10.0 {
        // Foot-lip forgiveness: smoothly step up onto the platform lip preserving momentum
        player.aabb.y = target.target_y;
        player.aabb.x = if wall_dir > 0 {
            player.aabb.x.max(target.target_x)
        } else {
            player.aabb.x.min(target.target_x)
        };
        player.vx = if pre_vx.abs() > 80.0 && pre_vx.signum() as i8 == wall_dir {
            pre_vx * 0.92
        } else {
            wall_dir as f32 * tuning.run_max_speed * 0.55
        };
        player.vy = 0.0;
        player.facing = wall_dir;
        player.locomotion = LocomotionState::Grounded;
        player.air_dash_available = true;
        player.coyote_timer = tuning.coyote_ms / 1000.0;
        player.wall_stick_timer = 0.0;
        player.wall_coyote_timer = 0.0;
        player.wall_coyote_dir = 0;
        player.wall_stick_dir = 0;
        player.squash_spring.val = -0.08;
        player.squash_spring.vel = -0.8;
        events.push(PlayerEvent::Mantled {
            x: player.aabb.center_x(),
            y: target.ledge_y,
            wall_dir,
        });
        return true;
    }

    if !allow_foot_lip_only && target.lip_gap <= 38.0 {
        player.locomotion = LocomotionState::LedgeMantle {
            wall_dir,
            timer: 0.0,
            duration: 0.125,
            start_x: player.aabb.x,
            start_y: player.aabb.y,
            target_x: target.target_x,
            target_y: target.target_y,
        };
        player.action = ActionState::Ready;
        player.vx = 0.0;
        player.vy = 0.0;
        player.facing = wall_dir;
        player.wall_stick_timer = 0.0;
        player.wall_coyote_timer = 0.0;
        player.wall_coyote_dir = 0;
        player.wall_stick_dir = 0;
        player.wall_jump_lock_timer = 0.0;
        player.air_dash_available = true;
        input.jump_buffer_ticks = 0;
        player.squash_spring.val = 0.14;
        player.squash_spring.vel = 1.2;
        player.mantle_progress = 0.0;
        events.push(PlayerEvent::Mantled {
            x: target.target_x + player.aabb.w * 0.5,
            y: target.ledge_y,
            wall_dir,
        });
        return true;
    }

    false
}

pub fn update_locomotion(
    player: &mut Player,
    dt: f32,
    input: &mut InputState,
    grid: &TileGrid,
    tuning: &TuningParams,
    events: &mut Vec<PlayerEvent>,
) {
    let was_grounded = player.locomotion == LocomotionState::Grounded;
    let prev_vy = player.vy;

    // Handle Dead sequence (1.0s pause + shatter + fade-to-black before cross-room checkpoint swap)
    if let LocomotionState::Dead {
        timer,
        duration,
        respawn_requested,
    } = player.locomotion
    {
        let next = timer + dt;
        player.death_progress = (next / duration.max(0.001)).clamp(0.0, 1.0);
        player.vx = 0.0;
        player.vy = 0.0;
        let mut sent = respawn_requested;
        if next >= duration && !sent {
            sent = true;
            events.push(PlayerEvent::DeathRespawnReady);
        }
        player.locomotion = LocomotionState::Dead {
            timer: next,
            duration,
            respawn_requested: sent,
        };
        return;
    }

    // Handle Resting at Bench / Silk Shrine (move left/right or Jump stands up smoothly)
    if let LocomotionState::Resting {
        bench_x,
        bench_floor_y,
        seat_facing,
    } = player.locomotion
    {
        if input.move_x != 0 || input.jump_buffer_ticks > 0 {
            player.locomotion = LocomotionState::Grounded;
            events.push(PlayerEvent::StoodUpFromBench);
        } else {
            let target_x = bench_x - player.aabb.w * 0.5;
            player.aabb.x = move_towards(player.aabb.x, target_x, 220.0 * dt);
            player.aabb.y = bench_floor_y - player.aabb.h;
            player.vx = 0.0;
            player.vy = 0.0;
            player.facing = seat_facing;
            player.air_dash_available = true;
            player.coyote_timer = tuning.coyote_ms / 1000.0;
            return;
        }
    }

    // Handle Inspecting Lore Tablet (holds movement cleanly until dismissed)
    if player.locomotion == LocomotionState::Inspecting {
        player.vx = 0.0;
        player.vy = 0.0;
        return;
    }

    // Handle HurtStun first (no input cancels during brief stun)
    if let LocomotionState::HurtStun { timer } = player.locomotion {
        let next = timer - dt;
        player.vy = (player.vy + tuning.gravity_fall * dt).min(tuning.max_fall_speed);
        let res = grid.move_and_collide(
            &mut player.aabb,
            player.vx * dt,
            player.vy * dt,
            tuning.corner_correction_px,
            false,
        );
        if res.hit_floor {
            player.vy = 0.0;
        }
        if next <= 0.0 {
            player.locomotion = if grid.is_grounded(&player.aabb) {
                LocomotionState::Grounded
            } else {
                LocomotionState::Airborne
            };
        } else {
            player.locomotion = LocomotionState::HurtStun { timer: next };
        }
        return;
    }

    // Handle active Binding channel (Silksong hover/grounded silk weave)
    if let LocomotionState::Binding { timer, duration } = player.locomotion {
        let next = timer + dt;
        player.vx = move_towards(player.vx, 0.0, 1400.0 * dt);
        player.vy = 0.0;
        let progress = (next / duration.max(0.001)).clamp(0.0, 1.0);
        player.bind_progress = progress;
        player.squash_spring.val = (progress * 0.12).min(0.12);
        if next >= duration {
            player.silk = (player.silk - 60.0).max(0.0);
            player.hp = (player.hp + 1).min(player.max_hp);
            player.bind_flash_timer = 0.48;
            player.bind_progress = 0.0;
            player.squash_spring.val = 0.20;
            player.squash_spring.vel = 1.4;
            player.locomotion = if grid.is_grounded(&player.aabb) {
                LocomotionState::Grounded
            } else {
                LocomotionState::Airborne
            };
            events.push(PlayerEvent::BoundHeal {
                x: player.aabb.center_x(),
                y: player.aabb.center_y(),
            });
        } else {
            player.locomotion = LocomotionState::Binding {
                timer: next,
                duration,
            };
        }
        return;
    }

    // Handle active LedgeMantle (smooth curved climb-up, cancelable near the end)
    if let LocomotionState::LedgeMantle {
        wall_dir,
        timer,
        duration,
        start_x,
        start_y,
        target_x,
        target_y,
    } = player.locomotion
    {
        let next_timer = timer + dt;
        let progress = (next_timer / duration.max(0.001)).clamp(0.0, 1.0);
        player.mantle_progress = progress;
        player.facing = wall_dir;

        // Early cancel with Dash or Jump once past the midpoint
        if progress >= 0.55 {
            if player.dash_cooldown <= 0.0 && input.consume_dash() {
                player.aabb.x = target_x;
                player.aabb.y = target_y;
                let dash_dir = if input.move_x != 0 {
                    input.move_x
                } else {
                    wall_dir
                };
                player.action = ActionState::Ready;
                player.facing = dash_dir;
                player.vx = dash_dir as f32 * tuning.dash_speed;
                player.vy = 0.0;
                player.locomotion = LocomotionState::Dash {
                    dir: dash_dir,
                    timer: tuning.dash_duration_ms / 1000.0,
                };
                player.dash_cooldown = tuning.dash_cooldown_ms / 1000.0;
                player.air_dash_available = true;
                player.mantle_progress = 0.0;
                player.squash_spring.val = -0.26;
                player.squash_spring.vel = -2.0;
                player.lean_spring.val = dash_dir as f32 * 0.28;
                player.scale_x = 1.34;
                player.scale_y = 0.74;
                events.push(PlayerEvent::Dashed { dir: dash_dir });
                return;
            }
            if input.jump_buffer_ticks > 0 {
                input.consume_jump();
                player.aabb.x = target_x;
                player.aabb.y = target_y;
                player.vy = tuning.jump_velocity;
                player.vx = if input.move_x != 0 {
                    input.move_x as f32 * tuning.run_max_speed * 0.78
                } else {
                    wall_dir as f32 * 140.0
                };
                player.locomotion = LocomotionState::Airborne;
                player.air_dash_available = true;
                player.mantle_progress = 0.0;
                player.squash_spring.val = 0.24;
                player.squash_spring.vel = 1.6;
                player.scale_x = 0.80;
                player.scale_y = 1.24;
                events.push(PlayerEvent::Jumped);
                return;
            }
        }

        // Curved 2-phase arc: rise first (cubic ease-out), then glide over the lip (smoothstep)
        let ease_y = 1.0 - (1.0 - progress).powi(3);
        let tx = ((progress - 0.12) / 0.88).clamp(0.0, 1.0);
        let ease_x = tx * tx * (3.0 - 2.0 * tx);
        let next_x = start_x + (target_x - start_x) * ease_x;
        let next_y = start_y + (target_y - start_y) * ease_y;

        let next_rect = crate::physics::aabb::Aabb::new(next_x, next_y, player.aabb.w, player.aabb.h);
        if !grid.overlaps_solid(&next_rect) {
            player.aabb.x = next_x;
            player.aabb.y = next_y;
        } else {
            let rise_only = crate::physics::aabb::Aabb::new(start_x, next_y, player.aabb.w, player.aabb.h);
            if !grid.overlaps_solid(&rise_only) {
                player.aabb.y = next_y;
            } else {
                player.locomotion = LocomotionState::Airborne;
                player.mantle_progress = 0.0;
                return;
            }
        }
        player.vx = 0.0;
        player.vy = 0.0;

        if next_timer >= duration {
            player.aabb.x = target_x;
            player.aabb.y = target_y;
            player.vx = if input.move_x == wall_dir {
                wall_dir as f32 * tuning.run_max_speed * 0.45
            } else {
                0.0
            };
            player.vy = 0.0;
            player.locomotion = LocomotionState::Grounded;
            player.air_dash_available = true;
            player.coyote_timer = tuning.coyote_ms / 1000.0;
            player.squash_spring.val = -0.11;
            player.squash_spring.vel = -1.1;
            player.mantle_progress = 0.0;
        } else {
            player.locomotion = LocomotionState::LedgeMantle {
                wall_dir,
                timer: next_timer,
                duration,
                start_x,
                start_y,
                target_x,
                target_y,
            };
        }
        return;
    }

    // Dash trigger (supports Dash-Cancel from SlashRecovery or post-hit SlashActive!)
    let can_dash_now = !matches!(player.locomotion, LocomotionState::Dash { .. })
        && player.dash_cooldown <= 0.0
        && player.action.can_dash_cancel()
        && (player.locomotion == LocomotionState::Grounded
            || matches!(player.locomotion, LocomotionState::WallSlide { .. })
            || player.air_dash_available);

    if can_dash_now && input.consume_dash() {
        let dash_dir = if let LocomotionState::WallSlide { wall_dir } = player.locomotion {
            -wall_dir
        } else if input.move_x != 0 {
            input.move_x
        } else {
            player.facing
        };

        if player.locomotion == LocomotionState::Airborne {
            player.air_dash_available = false;
        }

        // Cancel slash cleanly
        player.action = ActionState::Ready;
        player.facing = dash_dir;
        player.vx = dash_dir as f32 * tuning.dash_speed;
        player.vy = 0.0;
        player.locomotion = LocomotionState::Dash {
            dir: dash_dir,
            timer: tuning.dash_duration_ms / 1000.0,
        };
        player.dash_cooldown = tuning.dash_cooldown_ms / 1000.0;
        player.squash_spring.val = -0.26;
        player.squash_spring.vel = -2.0;
        player.lean_spring.val = dash_dir as f32 * 0.28;
        player.scale_x = 1.34;
        player.scale_y = 0.74;
        events.push(PlayerEvent::Dashed { dir: dash_dir });
        return;
    }

    // Active Dash state
    if let LocomotionState::Dash { dir, timer } = player.locomotion {
        let next = timer - dt;
        player.vx = dir as f32 * tuning.dash_speed;
        player.vy = 0.0;
        let res = grid.move_and_collide(
            &mut player.aabb,
            player.vx * dt,
            0.0,
            tuning.corner_correction_px,
            false,
        );
        if next <= 0.0 || res.collided_x {
            player.vx = dir as f32 * tuning.run_max_speed * 0.85;
            if grid.is_grounded(&player.aabb) {
                player.locomotion = LocomotionState::Grounded;
                player.air_dash_available = true;
            } else {
                player.locomotion = LocomotionState::Airborne;
            }
        } else {
            player.locomotion = LocomotionState::Dash { dir, timer: next };
        }
        return;
    }

    // Facing update (locked during SlashStartup / SlashActive)
    if !player.action.is_facing_locked()
        && player.wall_jump_lock_timer <= 0.0
        && input.move_x != 0
    {
        player.facing = input.move_x;
    }

    // Horizontal acceleration / deceleration + Water detection
    let grounded = grid.is_grounded(&player.aabb);
    let now_in_water = grid.overlaps_water(&player.aabb.inset(2.0, 6.0));
    if now_in_water != player.in_water {
        let speed = player.vy.abs();
        if now_in_water {
            player.vy *= 0.48;
        }
        if player.water_splash_cooldown <= 0.0 {
            player.water_splash_cooldown = 0.30;
            events.push(PlayerEvent::WaterSplash {
                x: player.aabb.center_x(),
                y: player.aabb.bottom(),
                entering: now_in_water,
                speed,
            });
        }
        player.in_water = now_in_water;
    }
    if now_in_water {
        player.air_dash_available = true;
        if player.vx.abs() > 45.0 {
            player.water_wade_timer -= dt;
            if player.water_wade_timer <= 0.0 {
                player.water_wade_timer = 0.36;
                events.push(PlayerEvent::WaterWade {
                    x: player.aabb.center_x(),
                    y: player.aabb.bottom(),
                });
            }
        } else {
            player.water_wade_timer = 0.14;
        }
    } else if grounded && player.vx.abs() > 65.0 {
        player.footstep_timer -= dt;
        if player.footstep_timer <= 0.0 {
            player.footstep_timer = 0.25;
            events.push(PlayerEvent::Footstep {
                x: player.aabb.center_x(),
                y: player.aabb.bottom(),
            });
        }
    } else {
        player.footstep_timer = 0.08;
    }

    if grounded {
        player.coyote_timer = tuning.coyote_ms / 1000.0;
        player.wall_coyote_timer = 0.0;
        player.wall_coyote_dir = 0;
        player.wall_stick_timer = 0.0;
        player.wall_stick_dir = 0;
        player.air_dash_available = true;
    }

    // Track forgiving wall coyote while airborne (skip during wall-jump lockout)
    if !grounded && player.wall_jump_lock_timer <= 0.0 {
        if grid.is_near_wall(&player.aabb, -1, 7.0) {
            player.wall_coyote_timer = tuning.wall_coyote_ms / 1000.0;
            player.wall_coyote_dir = -1;
        } else if grid.is_near_wall(&player.aabb, 1, 7.0) {
            player.wall_coyote_timer = tuning.wall_coyote_ms / 1000.0;
            player.wall_coyote_dir = 1;
        }
    }

    if player.wall_jump_lock_timer <= 0.0 {
        let sticking = !grounded
            && player.wall_stick_timer > 0.0
            && player.wall_stick_dir != 0
            && grid.is_touching_wall(&player.aabb, player.wall_stick_dir);

        if sticking && input.move_x == player.wall_stick_dir {
            player.wall_stick_timer = tuning.wall_stick_ms / 1000.0;
            player.vx = 0.0;
        } else if sticking && input.move_x != player.wall_stick_dir {
            // Brief stickiness prevents peeling off 1-2 frames before pressing Jump
            player.vx = 0.0;
        } else {
            let speed_scale = if now_in_water { 0.78 } else { 1.0 };
            let target_vx = input.move_x as f32 * tuning.run_max_speed * speed_scale;
            let (accel, decel) = if grounded {
                (tuning.ground_accel * speed_scale, tuning.ground_decel)
            } else {
                (tuning.air_accel * speed_scale, tuning.air_decel)
            };
            let rate = if input.move_x != 0
                && (target_vx.signum() == player.vx.signum() || player.vx.abs() < 10.0)
            {
                accel
            } else if input.move_x != 0 {
                if grounded && player.vx.abs() > 170.0 && (input.move_x as f32 * player.vx) < 0.0 {
                    player.skid_timer = 0.14;
                    if player.skid_dust_timer <= 0.0 {
                        player.skid_dust_timer = 0.045;
                        events.push(PlayerEvent::Skidded {
                            x: player.aabb.center_x(),
                            y: player.aabb.bottom(),
                            dir: player.vx.signum() as i8,
                        });
                    }
                }
                accel * 1.45 // snappy turn-around
            } else {
                decel
            };
            player.vx = move_towards(player.vx, target_vx, rate * dt);
        }
    }

    // Drop through one-way platform: Down + Jump on ground
    if grounded && input.down_held && input.jump_buffer_ticks > 0 {
        let foot_probe = crate::physics::aabb::Aabb::new(
            player.aabb.x + 2.0,
            player.aabb.bottom(),
            (player.aabb.w - 4.0).max(1.0),
            3.0,
        );
        if !grid.overlaps_solid(&foot_probe) {
            input.consume_jump();
            player.drop_through_timer = 0.22;
            player.aabb.y += 4.0;
            player.vy = 110.0;
            player.coyote_timer = 0.0;
            player.locomotion = LocomotionState::Airborne;
        }
    }

    // Ledge mantle / foot-lip forgiveness check before jump/wall-slide when climbing toward a ledge
    if !grounded && !now_in_water && player.vy >= -420.0 {
        let climb_dir = if input.move_x != 0 {
            input.move_x
        } else if let LocomotionState::WallSlide { wall_dir } = player.locomotion {
            if input.up_held || input.jump_buffer_ticks > 0 {
                wall_dir
            } else {
                0
            }
        } else if input.up_held || input.jump_buffer_ticks > 0 {
            player.facing
        } else {
            0
        };
        if climb_dir != 0
            && try_start_ledge_mantle_or_step_up(
                player,
                input,
                grid,
                tuning,
                events,
                climb_dir,
                player.vx,
                false,
            )
        {
            return;
        }
    }

    // Jump check (grounded, coyote time, buoyant water-leap, or wall-jump with wall coyote)
    if input.jump_buffer_ticks > 0 {
        if grounded || player.coyote_timer > 0.0 {
            input.consume_jump();
            player.vy = tuning.jump_velocity;
            player.coyote_timer = 0.0;
            player.locomotion = LocomotionState::Airborne;
            player.squash_spring.val = 0.24;
            player.squash_spring.vel = 1.6;
            player.scale_x = 0.80;
            player.scale_y = 1.24;
            events.push(PlayerEvent::Jumped);
        } else if now_in_water {
            input.consume_jump();
            player.vy = tuning.jump_velocity * 0.90;
            player.air_dash_available = true;
            player.locomotion = LocomotionState::Airborne;
            player.squash_spring.val = 0.26;
            player.squash_spring.vel = 1.7;
            player.scale_x = 0.78;
            player.scale_y = 1.26;
            events.push(PlayerEvent::Jumped);
            if player.water_splash_cooldown <= 0.0 {
                player.water_splash_cooldown = 0.34;
                events.push(PlayerEvent::WaterSplash {
                    x: player.aabb.center_x(),
                    y: player.aabb.bottom(),
                    entering: false,
                    speed: 240.0,
                });
            }
        } else {
            let wall_dir = if let LocomotionState::WallSlide { wall_dir } = player.locomotion {
                Some(wall_dir)
            } else if grid.is_near_wall(&player.aabb, -1, 7.0) {
                Some(-1)
            } else if grid.is_near_wall(&player.aabb, 1, 7.0) {
                Some(1)
            } else if player.wall_coyote_timer > 0.0 && player.wall_coyote_dir != 0 {
                Some(player.wall_coyote_dir)
            } else {
                None
            };

            if let Some(wd) = wall_dir {
                input.consume_jump();
                let away = -wd;
                player.vx = away as f32 * tuning.wall_jump_vx;
                player.vy = tuning.wall_jump_vy;
                player.facing = away;
                player.wall_jump_lock_timer = tuning.wall_jump_lock_ms / 1000.0;
                player.wall_coyote_timer = 0.0;
                player.wall_coyote_dir = 0;
                player.wall_stick_timer = 0.0;
                player.wall_stick_dir = 0;
                player.air_dash_available = true;
                player.locomotion = LocomotionState::Airborne;
                player.squash_spring.val = 0.25;
                player.squash_spring.vel = 1.6;
                player.scale_x = 0.78;
                player.scale_y = 1.25;
                events.push(PlayerEvent::WallJumped { wall_dir: wd });
            }
        }
    }

    // Variable jump height cut (protected during wall-jump lockout so rapid taps keep full climb)
    if input.take_jump_released() && player.vy < 0.0 && player.wall_jump_lock_timer <= 0.0 {
        player.vy *= tuning.jump_cut_mult;
    }

    // Gravity (gentler & buoyant while submerged in cavern water)
    let base_gravity = if player.vy < 0.0 {
        tuning.gravity_rise
    } else {
        tuning.gravity_fall
    };
    let (gravity, fall_cap) = if now_in_water {
        (base_gravity * 0.42, tuning.max_fall_speed * 0.34)
    } else {
        (base_gravity, tuning.max_fall_speed)
    };
    player.vy = (player.vy + gravity * dt).min(fall_cap);

    // Wall-slide check (airborne, falling/apex, upper-body contact, and NOT on a mantleable ledge lip)
    let touch_left = grid.has_upper_wall_contact(&player.aabb, -1, 2.5);
    let touch_right = grid.has_upper_wall_contact(&player.aabb, 1, 2.5);
    let mut wall_slide_dir = if !grounded && player.vy >= -15.0 {
        if touch_left
            && (input.move_x < 0 || (player.wall_stick_timer > 0.0 && player.wall_stick_dir == -1))
            && !(grid.find_ledge_target(&player.aabb, -1, 38.0, 5.0).is_some()
                && (input.move_x == -1 || input.up_held))
        {
            Some(-1)
        } else if touch_right
            && (input.move_x > 0 || (player.wall_stick_timer > 0.0 && player.wall_stick_dir == 1))
            && !(grid.find_ledge_target(&player.aabb, 1, 38.0, 5.0).is_some()
                && (input.move_x == 1 || input.up_held))
        {
            Some(1)
        } else {
            None
        }
    } else {
        None
    };

    if let Some(wd) = wall_slide_dir {
        player.vy = player.vy.min(tuning.wall_slide_speed);
        player.wall_stick_timer = tuning.wall_stick_ms / 1000.0;
        player.wall_stick_dir = wd;
        player.air_dash_available = true;
        player.wall_dust_timer -= dt;
        if player.wall_dust_timer <= 0.0 {
            player.wall_dust_timer = 0.075;
            events.push(PlayerEvent::WallSlideTick { wall_dir: wd });
        }
    }

    // Axis-separated AABB collision sweep
    let pre_vx = player.vx;
    let res = grid.move_and_collide(
        &mut player.aabb,
        player.vx * dt,
        player.vy * dt,
        tuning.corner_correction_px,
        player.drop_through_timer > 0.0,
    );

    if !grid.is_grounded(&player.aabb)
        && res.collided_x
        && res.hit_wall_dir != 0
        && player.vy >= -420.0
    {
        let active_climb = input.move_x == res.hit_wall_dir || input.up_held;
        if active_climb || (pre_vx.signum() as i8 == res.hit_wall_dir && pre_vx.abs() > 10.0) {
            if try_start_ledge_mantle_or_step_up(
                player,
                input,
                grid,
                tuning,
                events,
                res.hit_wall_dir,
                pre_vx,
                !active_climb,
            ) {
                return;
            }
        }
    }

    if res.collided_x {
        player.vx = 0.0;
    }
    if res.hit_ceiling && player.vy < 0.0 {
        player.vy = 0.0;
    }
    if res.hit_floor {
        if !was_grounded && prev_vy > 120.0 {
            let s = ((prev_vy - 120.0) / 700.0).clamp(0.08, 0.30);
            player.squash_spring.val = -s;
            player.squash_spring.vel = -s * 7.5;
            player.scale_x = (1.0 + s * 0.85).clamp(1.0, 1.34);
            player.scale_y = (1.0 - s).clamp(0.72, 1.0);
            events.push(PlayerEvent::Landed { impact_vy: prev_vy });
        }
        player.vy = 0.0;
    }

    // Update final locomotion state (immediate wall grip only on true upper-body contact!)
    let now_grounded = grid.is_grounded(&player.aabb);
    if now_grounded {
        player.locomotion = LocomotionState::Grounded;
        player.air_dash_available = true;
    } else {
        if res.collided_x
            && res.hit_wall_dir != 0
            && player.wall_jump_lock_timer <= 0.0
            && player.vy >= -20.0
            && grid.has_upper_wall_contact(&player.aabb, res.hit_wall_dir, 2.5)
            && grid
                .find_ledge_target(&player.aabb, res.hit_wall_dir, 38.0, 5.0)
                .is_none()
        {
            player.wall_stick_timer = tuning.wall_stick_ms / 1000.0;
            player.wall_stick_dir = res.hit_wall_dir;
            player.wall_coyote_timer = tuning.wall_coyote_ms / 1000.0;
            player.wall_coyote_dir = res.hit_wall_dir;
            player.vy = player.vy.min(tuning.wall_slide_speed);
            player.air_dash_available = true;
            wall_slide_dir = Some(res.hit_wall_dir);
        }

        if let Some(wd) = wall_slide_dir {
            player.locomotion = LocomotionState::WallSlide { wall_dir: wd };
        } else {
            player.locomotion = LocomotionState::Airborne;
        }
    }
}
