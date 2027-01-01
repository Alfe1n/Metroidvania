pub mod combat;
pub mod fsm;
pub mod movement;

use crate::core::input::InputState;
use crate::core::tuning::TuningParams;
use crate::enemy::Enemy;
use crate::physics::aabb::Aabb;
use crate::physics::collision::TileGrid;

use self::fsm::{ActionState, LocomotionState, SlashDir};

/// Critically-damped / snappy 1D spring-damper stepped purely at 120Hz.
#[derive(Debug, Clone, Copy, Default)]
pub struct Spring1D {
    pub val: f32,
    pub vel: f32,
}

impl Spring1D {
    pub fn reset(&mut self, val: f32) {
        self.val = val;
        self.vel = 0.0;
    }

    pub fn step(&mut self, target: f32, stiffness: f32, damping: f32, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 || !target.is_finite() {
            return;
        }
        if !self.val.is_finite() || !self.vel.is_finite() {
            self.reset(target);
            return;
        }
        let h = dt.clamp(0.0, 0.012);
        let accel = (target - self.val) * stiffness - self.vel * damping;
        self.vel = (self.vel + accel * h).clamp(-16.0, 16.0);
        self.val = (self.val + self.vel * h).clamp(-2.0, 2.0);
    }
}

#[derive(Debug, Clone, Copy)]
pub enum PlayerEvent {
    Jumped,
    WallJumped { wall_dir: i8 },
    Landed { impact_vy: f32 },
    Skidded { x: f32, y: f32, dir: i8 },
    Dashed { dir: i8 },
    WallSlideTick { wall_dir: i8 },
    Mantled { x: f32, y: f32, wall_dir: i8 },
    Slashed { dir: SlashDir },
    HitEnemy { x: f32, y: f32, dir: SlashDir, killed: bool, kind: crate::enemy::EnemyKind },
    Pogoed { x: f32, y: f32, is_spike: bool },
    Hurt { x: f32, y: f32 },
    BindStarted { x: f32, y: f32 },
    BindInterrupted { x: f32, y: f32 },
    BoundHeal { x: f32, y: f32 },
    RestedAtBench { x: f32, y: f32 },
    StoodUpFromBench,
    DeathStarted { x: f32, y: f32 },
    DeathRespawnReady,
    WaterSplash { x: f32, y: f32, entering: bool, speed: f32 },
    WaterWade { x: f32, y: f32 },
    Footstep { #[allow(dead_code)] x: f32, #[allow(dead_code)] y: f32 },
}

#[derive(Debug, Clone)]
pub struct Player {
    pub aabb: Aabb,
    pub vx: f32,
    pub vy: f32,
    pub facing: i8, // -1 left, +1 right

    pub locomotion: LocomotionState,
    pub action: ActionState,

    pub coyote_timer: f32,
    pub wall_jump_lock_timer: f32,
    pub wall_coyote_timer: f32,
    pub wall_coyote_dir: i8,
    pub wall_stick_timer: f32,
    pub wall_stick_dir: i8,
    pub dash_cooldown: f32,
    pub slash_cooldown: f32,
    pub air_dash_available: bool,
    pub invuln_timer: f32,
    pub hit_flash_timer: f32,
    pub drop_through_timer: f32,
    pub wall_dust_timer: f32,
    pub in_water: bool,
    pub water_splash_cooldown: f32,
    pub water_wade_timer: f32,
    pub footstep_timer: f32,

    pub safe_respawn_x: f32,
    pub safe_respawn_y: f32,
    pub initial_spawn_x: f32,
    pub initial_spawn_y: f32,

    // Silksong HUD / Vitality state
    pub hp: i32,
    pub max_hp: i32,
    pub silk: f32,
    pub rosaries: u32,
    pub mask_shake_timer: f32,
    pub bind_flash_timer: f32,
    pub damage_vignette_timer: f32,
    pub currency_pulse_timer: f32,
    pub respawn_fade_timer: f32,
    pub slash_seq: u32,
    pub active_lore: Option<crate::level::world_graph::LoreTabletDef>,

    // Procedural kinematics & continuous pose blending (120Hz fixed timestep)
    pub squash_spring: Spring1D,
    pub lean_spring: Spring1D,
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
    pub skid_timer: f32,
    pub skid_dust_timer: f32,
    pub breath_time: f32,
    pub slash_anticipation: f32,

    // Visual spring state (derived from fixed-timestep springs)
    pub scale_x: f32,
    pub scale_y: f32,
    pub lean_angle: f32,
    pub run_cycle: f32,
    pub last_slash_dir: SlashDir,
    pub slash_arc_timer: f32,
    pub slash_arc_duration: f32,
    pub slash_arc_facing: i8,
}

impl Player {
    pub fn new(spawn_x: f32, spawn_y: f32, tuning: &TuningParams) -> Self {
        Self {
            aabb: Aabb::new(spawn_x, spawn_y, tuning.player_w, tuning.player_h),
            vx: 0.0,
            vy: 0.0,
            facing: 1,
            locomotion: LocomotionState::Airborne,
            action: ActionState::Ready,
            coyote_timer: 0.0,
            wall_jump_lock_timer: 0.0,
            wall_coyote_timer: 0.0,
            wall_coyote_dir: 0,
            wall_stick_timer: 0.0,
            wall_stick_dir: 0,
            dash_cooldown: 0.0,
            slash_cooldown: 0.0,
            air_dash_available: true,
            invuln_timer: 0.0,
            hit_flash_timer: 0.0,
            drop_through_timer: 0.0,
            wall_dust_timer: 0.0,
            in_water: false,
            water_splash_cooldown: 0.0,
            water_wade_timer: 0.0,
            footstep_timer: 0.0,
            safe_respawn_x: spawn_x,
            safe_respawn_y: spawn_y,
            initial_spawn_x: spawn_x,
            initial_spawn_y: spawn_y,
            hp: 5,
            max_hp: 5,
            silk: 45.0,
            rosaries: 0,
            mask_shake_timer: 0.0,
            bind_flash_timer: 0.0,
            damage_vignette_timer: 0.0,
            currency_pulse_timer: 0.0,
            respawn_fade_timer: 0.0,
            slash_seq: 0,
            active_lore: None,
            squash_spring: Spring1D::default(),
            lean_spring: Spring1D::default(),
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
            skid_timer: 0.0,
            skid_dust_timer: 0.0,
            breath_time: 0.0,
            slash_anticipation: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            lean_angle: 0.0,
            run_cycle: 0.0,
            last_slash_dir: SlashDir::Right,
            slash_arc_timer: 0.0,
            slash_arc_duration: 0.14,
            slash_arc_facing: 1,
        }
    }

    pub fn reset_to(&mut self, x: f32, y: f32) {
        self.aabb.x = x;
        self.aabb.y = y;
        self.vx = 0.0;
        self.vy = 0.0;
        self.locomotion = LocomotionState::Airborne;
        self.action = ActionState::Ready;
        self.coyote_timer = 0.0;
        self.wall_jump_lock_timer = 0.0;
        self.wall_coyote_timer = 0.0;
        self.wall_coyote_dir = 0;
        self.wall_stick_timer = 0.0;
        self.wall_stick_dir = 0;
        self.dash_cooldown = 0.0;
        self.slash_cooldown = 0.0;
        self.air_dash_available = true;
        self.invuln_timer = 0.0;
        self.hit_flash_timer = 0.0;
        self.drop_through_timer = 0.0;
        self.in_water = false;
        self.water_splash_cooldown = 0.0;
        self.water_wade_timer = 0.0;
        self.footstep_timer = 0.0;
        self.squash_spring.reset(0.0);
        self.lean_spring.reset(0.0);
        self.run_blend = 0.0;
        self.air_blend = 0.0;
        self.wall_blend = 0.0;
        self.dash_blend = 0.0;
        self.mantle_blend = 0.0;
        self.mantle_progress = 0.0;
        self.skid_timer = 0.0;
        self.skid_dust_timer = 0.0;
        self.breath_time = 0.0;
        self.slash_anticipation = 0.0;
        self.scale_x = 1.0;
        self.scale_y = 1.0;
        self.lean_angle = 0.0;
        self.slash_arc_timer = 0.0;
        self.safe_respawn_x = x;
        self.safe_respawn_y = y;
        self.initial_spawn_x = x;
        self.initial_spawn_y = y;
        self.hp = self.max_hp;
        self.silk = 45.0;
        self.rosaries = 0;
        self.mask_shake_timer = 0.0;
        self.bind_flash_timer = 0.0;
        self.damage_vignette_timer = 0.0;
        self.currency_pulse_timer = 0.0;
        self.respawn_fade_timer = 0.0;
        self.slash_seq = 0;
        self.active_lore = None;
    }

    pub fn step_sim(
        &mut self,
        dt: f32,
        input: &mut InputState,
        grid: &TileGrid,
        enemies: &mut [Enemy],
        safe_points: &[(f32, f32)],
        tuning: &TuningParams,
        events: &mut Vec<PlayerEvent>,
    ) -> bool {
        let mut request_hitstop = false;

        // Tick timers
        self.coyote_timer = (self.coyote_timer - dt).max(0.0);
        self.wall_jump_lock_timer = (self.wall_jump_lock_timer - dt).max(0.0);
        self.wall_coyote_timer = (self.wall_coyote_timer - dt).max(0.0);
        self.wall_stick_timer = (self.wall_stick_timer - dt).max(0.0);
        self.dash_cooldown = (self.dash_cooldown - dt).max(0.0);
        self.slash_cooldown = (self.slash_cooldown - dt).max(0.0);
        self.invuln_timer = (self.invuln_timer - dt).max(0.0);
        self.drop_through_timer = (self.drop_through_timer - dt).max(0.0);
        self.water_splash_cooldown = (self.water_splash_cooldown - dt).max(0.0);

        // Update locomotion + movement + dash-cancel
        movement::update_locomotion(self, dt, input, grid, tuning, events);

        // Update combat / action layer
        let hitstop = combat::update_action(self, dt, input, grid, enemies, tuning, events);
        if hitstop {
            request_hitstop = true;
        }

        // Update nearest safe checkpoint when grounded safely
        if self.locomotion == LocomotionState::Grounded && !grid.overlaps_spike(&self.aabb) {
            let px = self.aabb.center_x();
            let py = self.aabb.center_y();
            for &(sx, sy) in safe_points {
                let dist = ((px - sx).powi(2) + (py - sy).powi(2)).sqrt();
                if dist < 96.0 {
                    self.safe_respawn_x = sx - self.aabb.w * 0.5;
                    self.safe_respawn_y = sy - self.aabb.h;
                }
            }
        }

        // Bind / Heal channel (Silksong spool mechanic: 0.75s channel -> 60 silk -> +1 ivory mask)
        if !matches!(
            self.locomotion,
            LocomotionState::Dead { .. } | LocomotionState::Resting { .. } | LocomotionState::Inspecting
        ) && input.bind_pressed
            && self.silk >= 60.0
            && self.hp < self.max_hp
            && matches!(
                self.locomotion,
                LocomotionState::Grounded
                    | LocomotionState::Airborne
                    | LocomotionState::WallSlide { .. }
            )
        {
            input.bind_pressed = false;
            self.locomotion = LocomotionState::Binding {
                timer: 0.0,
                duration: 0.75,
            };
            self.action = ActionState::Ready;
            self.vx *= 0.25;
            self.vy = 0.0;
            self.bind_progress = 0.0;
            events.push(PlayerEvent::BindStarted {
                x: self.aabb.center_x(),
                y: self.aabb.center_y(),
            });
        }

        // Spike body hazard check (skip when resting at a safe Bench, Inspecting lore, or already Dead)
        let hurtbox = self.aabb.inset(3.0, 4.0);
        if !matches!(
            self.locomotion,
            LocomotionState::Dead { .. } | LocomotionState::Resting { .. } | LocomotionState::Inspecting
        ) && self.invuln_timer <= 0.0
            && grid.overlaps_spike(&hurtbox)
        {
            if matches!(self.locomotion, LocomotionState::Binding { .. }) {
                events.push(PlayerEvent::BindInterrupted {
                    x: self.aabb.center_x(),
                    y: self.aabb.center_y(),
                });
            }
            self.hp -= 1;
            self.mask_shake_timer = 0.42;
            self.damage_vignette_timer = 0.45;
            events.push(PlayerEvent::Hurt {
                x: self.aabb.center_x(),
                y: self.aabb.center_y(),
            });
            if self.hp <= 0 {
                self.trigger_death(events);
            } else {
                self.trigger_hazard_respawn();
                self.invuln_timer = 1.0;
            }
            request_hitstop = true;
        }

        // Enemy contact & active melee attack hitbox hazard
        if !matches!(
            self.locomotion,
            LocomotionState::Dead { .. } | LocomotionState::Resting { .. } | LocomotionState::Inspecting
        ) && self.invuln_timer <= 0.0
        {
            for e in enemies.iter() {
                if !e.is_hazardous() {
                    continue;
                }
                let hit_body = hurtbox.overlaps(&e.aabb.inset(3.0, 3.0));
                let hit_attack = e.attack_hitbox().is_some_and(|ab| hurtbox.overlaps(&ab));
                if hit_body || hit_attack {
                    if matches!(self.locomotion, LocomotionState::Binding { .. }) {
                        events.push(PlayerEvent::BindInterrupted {
                            x: self.aabb.center_x(),
                            y: self.aabb.center_y(),
                        });
                    }
                    let knock_dir = if self.aabb.center_x() < e.aabb.center_x() {
                        -1.0
                    } else {
                        1.0
                    };
                    self.hp -= 1;
                    self.mask_shake_timer = 0.42;
                    self.damage_vignette_timer = 0.48;
                    events.push(PlayerEvent::Hurt {
                        x: self.aabb.center_x(),
                        y: self.aabb.center_y(),
                    });
                    if self.hp <= 0 {
                        self.trigger_death(events);
                    } else {
                        self.vx = knock_dir * 320.0;
                        self.vy = -340.0;
                        self.locomotion = LocomotionState::HurtStun { timer: 0.18 };
                        self.action = ActionState::Ready;
                        self.invuln_timer = 1.0;
                        self.hit_flash_timer = 0.22;
                        self.squash_spring.val = -0.22;
                        self.scale_x = 1.25;
                        self.scale_y = 0.78;
                    }
                    request_hitstop = true;
                    break;
                }
            }
        }

        // Run animation phase & 120Hz critically-damped procedural kinematics
        if self.locomotion == LocomotionState::Grounded && self.vx.abs() > 25.0 {
            self.run_cycle += dt * (self.vx.abs() / tuning.run_max_speed) * 14.0;
        } else {
            self.run_cycle = 0.0;
        }

        let target_run = if self.locomotion == LocomotionState::Grounded && self.vx.abs() > 22.0 {
            (self.vx.abs() / (tuning.run_max_speed * 0.65)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let target_air = if self.locomotion == LocomotionState::Airborne { 1.0 } else { 0.0 };
        let target_wall = if matches!(self.locomotion, LocomotionState::WallSlide { .. }) { 1.0 } else { 0.0 };
        let target_dash = if matches!(self.locomotion, LocomotionState::Dash { .. }) { 1.0 } else { 0.0 };
        let target_mantle = if matches!(self.locomotion, LocomotionState::LedgeMantle { .. }) {
            1.0
        } else {
            self.mantle_progress = 0.0;
            0.0
        };
        let target_bind = if matches!(self.locomotion, LocomotionState::Binding { .. }) {
            1.0
        } else {
            self.bind_progress = 0.0;
            0.0
        };
        let target_rest = if matches!(self.locomotion, LocomotionState::Resting { .. }) {
            1.0
        } else {
            0.0
        };
        if !matches!(self.locomotion, LocomotionState::Dead { .. }) {
            self.death_progress = 0.0;
        }
        let blend_k = (dt * 18.0).clamp(0.0, 1.0);
        self.run_blend += (target_run - self.run_blend) * blend_k;
        self.air_blend += (target_air - self.air_blend) * blend_k;
        self.wall_blend += (target_wall - self.wall_blend) * blend_k;
        self.dash_blend += (target_dash - self.dash_blend) * (dt * 24.0).clamp(0.0, 1.0);
        self.mantle_blend += (target_mantle - self.mantle_blend) * (dt * 26.0).clamp(0.0, 1.0);
        self.bind_blend += (target_bind - self.bind_blend) * (dt * 20.0).clamp(0.0, 1.0);
        self.rest_blend += (target_rest - self.rest_blend) * (dt * 12.0).clamp(0.0, 1.0);

        self.skid_timer = (self.skid_timer - dt).max(0.0);
        self.skid_dust_timer = (self.skid_dust_timer - dt).max(0.0);
        self.breath_time += dt * 2.5;
        if !matches!(self.action, ActionState::SlashStartup { .. }) {
            self.slash_anticipation = (self.slash_anticipation - dt * 22.0).max(0.0);
        }

        // Snappy Silksong critically-damped squash-stretch & lean springs (zeta ~0.92..0.96)
        let target_lean = if self.skid_timer > 0.0 {
            -self.vx.signum() * 0.22
        } else {
            match self.locomotion {
                LocomotionState::Dash { dir, .. } => dir as f32 * 0.28,
                LocomotionState::WallSlide { wall_dir } => -(wall_dir as f32) * 0.10,
                LocomotionState::LedgeMantle { wall_dir, .. } => wall_dir as f32 * 0.24,
                _ => (self.vx / tuning.run_max_speed).clamp(-1.0, 1.0) * 0.17,
            }
        };
        let squash_target = if self.slash_anticipation > 0.01 {
            -0.09 * self.slash_anticipation
        } else {
            0.0
        };
        self.squash_spring.step(squash_target, 380.0, 36.0, dt);
        self.lean_spring.step(target_lean, 280.0, 32.0, dt);
        self.scale_y = (1.0 + self.squash_spring.val).clamp(0.72, 1.32);
        self.scale_x = (1.0 - self.squash_spring.val * 0.85).clamp(0.74, 1.34);
        self.lean_angle = self.lean_spring.val.clamp(-0.34, 0.34);

        request_hitstop
    }

    pub fn trigger_hazard_respawn(&mut self) {
        self.aabb.x = self.safe_respawn_x;
        self.aabb.y = self.safe_respawn_y;
        self.vx = 0.0;
        self.vy = 0.0;
        self.locomotion = LocomotionState::Airborne;
        self.action = ActionState::Ready;
        self.wall_coyote_timer = 0.0;
        self.wall_coyote_dir = 0;
        self.wall_stick_timer = 0.0;
        self.wall_stick_dir = 0;
        self.air_dash_available = true;
        self.in_water = false;
        self.water_splash_cooldown = 0.0;
        self.water_wade_timer = 0.0;
        self.footstep_timer = 0.0;
        self.squash_spring.reset(0.24);
        self.lean_spring.reset(0.0);
        self.mantle_blend = 0.0;
        self.mantle_progress = 0.0;
        self.bind_blend = 0.0;
        self.bind_progress = 0.0;
        self.rest_blend = 0.0;
        self.death_progress = 0.0;
        self.skid_timer = 0.0;
        self.slash_anticipation = 0.0;
        self.invuln_timer = 1.0;
        self.hit_flash_timer = 0.25;
        self.scale_x = 0.75;
        self.scale_y = 1.3;
    }

    pub fn trigger_death(&mut self, events: &mut Vec<PlayerEvent>) {
        self.hp = 0;
        self.vx = 0.0;
        self.vy = 0.0;
        self.action = ActionState::Ready;
        self.locomotion = LocomotionState::Dead {
            timer: 0.0,
            duration: 1.0,
            respawn_requested: false,
        };
        self.death_progress = 0.0;
        self.invuln_timer = 2.0;
        self.mask_shake_timer = 0.55;
        self.damage_vignette_timer = 0.70;
        self.bind_blend = 0.0;
        self.bind_progress = 0.0;
        self.rest_blend = 0.0;
        events.push(PlayerEvent::DeathStarted {
            x: self.aabb.center_x(),
            y: self.aabb.center_y(),
        });
    }

    pub fn try_rest_at_bench(
        &mut self,
        room_id: &'static str,
        benches: &[crate::level::world_graph::BenchDef],
        input: &mut InputState,
        checkpoint: &mut crate::level::world_graph::CheckpointState,
        events: &mut Vec<PlayerEvent>,
    ) -> Option<crate::level::world_graph::BenchDef> {
        if !input.up_pressed
            || self.locomotion != LocomotionState::Grounded
            || self.action != ActionState::Ready
        {
            return None;
        }
        let bench = benches
            .iter()
            .copied()
            .find(|b| self.aabb.overlaps(&b.interact_rect()))?;

        input.up_pressed = false;
        self.locomotion = LocomotionState::Resting {
            bench_x: bench.x,
            bench_floor_y: bench.floor_y,
            seat_facing: bench.seat_facing,
        };
        self.vx = 0.0;
        self.vy = 0.0;
        self.facing = bench.seat_facing;
        self.hp = self.max_hp;
        self.bind_flash_timer = 0.42;
        self.damage_vignette_timer = 0.0;
        self.air_dash_available = true;
        checkpoint.set_bench(room_id, &bench);
        events.push(PlayerEvent::RestedAtBench {
            x: bench.x,
            y: bench.floor_y - 26.0,
        });
        Some(bench)
    }

    pub fn respawn_at_checkpoint(
        &mut self,
        cp: &crate::level::world_graph::CheckpointState,
        bench: Option<crate::level::world_graph::BenchDef>,
    ) {
        self.aabb.x = cp.spawn_x;
        self.aabb.y = cp.spawn_y;
        self.vx = 0.0;
        self.vy = 0.0;
        self.facing = cp.facing;
        self.hp = self.max_hp;
        self.invuln_timer = 0.0;
        self.hit_flash_timer = 0.0;
        self.damage_vignette_timer = 0.0;
        self.death_progress = 0.0;
        self.bind_blend = 0.0;
        self.bind_progress = 0.0;
        self.in_water = false;
        self.action = ActionState::Ready;
        self.safe_respawn_x = cp.spawn_x;
        self.safe_respawn_y = cp.spawn_y;
        self.initial_spawn_x = cp.spawn_x;
        self.initial_spawn_y = cp.spawn_y;
        self.air_dash_available = true;
        self.squash_spring.reset(0.0);
        self.lean_spring.reset(0.0);
        self.scale_x = 1.0;
        self.scale_y = 1.0;
        self.lean_angle = 0.0;
        if let Some(b) = bench {
            self.locomotion = LocomotionState::Resting {
                bench_x: b.x,
                bench_floor_y: b.floor_y,
                seat_facing: b.seat_facing,
            };
            self.rest_blend = 1.0;
        } else {
            self.locomotion = LocomotionState::Grounded;
            self.rest_blend = 0.0;
        }
    }

    pub fn try_interact_lore(
        &mut self,
        tablets: &[crate::level::world_graph::LoreTabletDef],
        input: &mut InputState,
    ) -> bool {
        if self.locomotion == LocomotionState::Inspecting {
            if input.up_pressed || input.jump_buffer_ticks > 0 || input.slash_buffer_ticks > 0 {
                input.up_pressed = false;
                input.consume_jump();
                input.consume_slash();
                self.active_lore = None;
                self.locomotion = LocomotionState::Grounded;
                return true;
            }
            return false;
        }
        if !input.up_pressed
            || self.locomotion != LocomotionState::Grounded
            || self.action != ActionState::Ready
        {
            return false;
        }
        let Some(tablet) = tablets
            .iter()
            .copied()
            .find(|t| self.aabb.overlaps(&t.interact_rect()))
        else {
            return false;
        };
        input.up_pressed = false;
        self.vx = 0.0;
        self.vy = 0.0;
        self.active_lore = Some(tablet);
        self.locomotion = LocomotionState::Inspecting;
        true
    }

    pub fn death_fade_alpha(&self) -> f32 {
        if !matches!(self.locomotion, LocomotionState::Dead { .. }) {
            return 0.0;
        }
        let t = ((self.death_progress - 0.42) / 0.56).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    /// Updates visual flash & slash fade timers even during hitstop (springs run strictly at 120Hz).
    pub fn update_visuals(&mut self, dt: f32, _tuning: &TuningParams) {
        self.hit_flash_timer = (self.hit_flash_timer - dt).max(0.0);
        self.slash_arc_timer = (self.slash_arc_timer - dt).max(0.0);
        self.mask_shake_timer = (self.mask_shake_timer - dt).max(0.0);
        self.bind_flash_timer = (self.bind_flash_timer - dt).max(0.0);
        self.damage_vignette_timer = (self.damage_vignette_timer - dt).max(0.0);
        self.currency_pulse_timer = (self.currency_pulse_timer - dt).max(0.0);
        self.respawn_fade_timer = (self.respawn_fade_timer - dt).max(0.0);
    }

    pub fn slash_arc_progress(&self) -> Option<f32> {
        if self.slash_arc_timer > 0.0 && self.slash_arc_duration > 0.0 {
            Some(1.0 - (self.slash_arc_timer / self.slash_arc_duration).clamp(0.0, 1.0))
        } else {
            None
        }
    }
}
