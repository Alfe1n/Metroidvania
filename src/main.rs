mod audio;
mod core;
mod debug;
mod enemy;
mod level;
mod physics;
mod player;
mod render;
mod ui;
mod vfx;

use macroquad::prelude::*;

use audio::AudioBank;
use core::input::InputState;
use core::timestep::{SimClock, FIXED_DT};
use core::tuning::TuningParams;
use debug::overlay::DebugOverlay;
use enemy::{EnemyKind, EnemyPool};
use level::interactables::{InteractEvent, RoomInteractables};
use level::progress::WorldProgress;
use level::transition::{SwapTarget, TransitionController};
use level::world_graph::{CheckpointState, WorldGraph};
use player::combat::slash_hitbox;
use player::fsm::{ActionState, LocomotionState, SlashDir};
use player::{Player, PlayerEvent};
use render::benches::{build_benches_pbr_mesh, draw_benches_overlays};
use render::bloom::BloomRenderer;
use render::camera::GameCamera;
use render::color_grading::{ColorGradeParams, ColorGradingRenderer};
use render::enemies::{build_enemies_pbr_mesh, draw_enemies_overlays};
use render::instancing::{FoliageWakeSim, InstancedEnvironment};
use render::interactables::{build_interactables_pbr_mesh, draw_interactables_overlays};
use render::parallax::ParallaxRenderer;
use render::pbr::PbrArenaRenderer;
use render::player::{
    build_silk_knight_mesh, compute_needle_pommel, draw_player_aura, PlayerVisualSnapshot,
};
use render::player_pbr::CharacterPbrRenderer;
use render::textures::GameTextures;
use render::volumetric::VolumetricRenderer;
use render::water::{WaterRenderer, WaterWaveSim, WAVE_COLS};
use render::world::{draw_arena_overlays, draw_transition_gates};
use ui::hud::{
    draw_damage_vignette, draw_lore_overlay, draw_silksong_hud, draw_transition_overlay, TitleCard,
    WorldMinimap,
};
use vfx::particles::ParticleSystem;
use vfx::slash::{draw_slash_arc, CombatLight};
use vfx::verlet::VerletCape;

fn window_conf() -> Conf {
    Conf {
        window_title: "Silk-WASM — Multi-Room Vertical Slice".to_owned(),
        window_width: 1280,
        window_height: 720,
        window_resizable: true,
        high_dpi: false,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut tuning = TuningParams::default();
    let textures = GameTextures::generate();
    let world = WorldGraph::new_vertical_slice();
    let mut room_idx: usize = 0;
    let init_room = world.room(room_idx);
    let init_spawn = init_room.spawn_point("default");
    let mut grid = init_room.grid.clone();
    let mut safe_points = init_room.safe_points.clone();
    let mut benches = init_room.benches.clone();
    let mut checkpoint = CheckpointState::initial(&world);
    let mut progress = WorldProgress::new();
    let mut interactables = RoomInteractables::new();
    interactables.spawn_room(init_room, &progress, &mut grid);
    let mut enemy_pool = EnemyPool::new();
    enemy_pool.spawn_room(&init_room.enemy_spawns);
    let mut gates = init_room.gates.clone();
    let mut world_w = grid.world_width();
    let mut world_h = grid.world_height();

    let scene_rt = render_target(1280, 720);
    scene_rt.texture.set_filter(FilterMode::Linear);
    let composite_rt = render_target(1280, 720);
    composite_rt.texture.set_filter(FilterMode::Linear);
    let mut instanced = InstancedEnvironment::new(&grid);
    let mut parallax = ParallaxRenderer::new(world_w, world_h, init_room.biome_grade_id);
    let mut pbr_arena = PbrArenaRenderer::new(&grid);
    let mut char_pbr = CharacterPbrRenderer::new();
    let mut enemy_pbr = CharacterPbrRenderer::new();
    let mut water = WaterRenderer::new(&grid, scene_rt.texture.raw_miniquad_id());
    let mut volumetric = VolumetricRenderer::new(&grid);
    let bloom = BloomRenderer::new(scene_rt.texture.raw_miniquad_id());
    let color_grading = ColorGradingRenderer::new(
        scene_rt.texture.raw_miniquad_id(),
        composite_rt.texture.raw_miniquad_id(),
    );
    let mut active_biome_grade = ColorGradeParams::for_region(init_room.biome_grade_id);

    let mut player = Player::new(init_spawn.x, init_spawn.y, &tuning);
    player.facing = init_spawn.facing;
    let mut camera = GameCamera::new(player.aabb.center_x(), player.aabb.center_y());
    camera.snap_to(player.aabb.center_x(), player.aabb.center_y(), world_w, world_h);

    let mut cape = VerletCape::new(
        vec2(player.aabb.center_x(), player.aabb.y + 15.0),
        8,
        5.8,
    );
    let mut particles = ParticleSystem::new();
    let mut clock = SimClock::new();
    let mut input = InputState::new();
    let mut debug = DebugOverlay::default();
    let mut audio = AudioBank::new();
    let mut minimap = WorldMinimap::new(&world);
    minimap.reveal_around(room_idx, player.aabb.center_x(), player.aabb.center_y(), grid.tile_size);
    let mut title_card = TitleCard::new(init_room.area_name);
    title_card.trigger();
    let mut transition = TransitionController::new();
    let mut pending_area_name: Option<&'static str> = None;

    let mut events = Vec::with_capacity(16);
    let mut enemy_events = Vec::with_capacity(16);
    let mut interact_events = Vec::with_capacity(16);
    let mut dash_ghost_timer = 0.0f32;
    let mut foliage_wake_timer = 0.0f32;
    let mut bind_thread_timer = 0.0f32;
    let mut bench_prompt_alpha = 0.0f32;
    let mut inspect_prompt_alpha = 0.0f32;
    let mut lore_overlay_alpha = 0.0f32;
    let mut time_sec = 0.0f32;
    let mut combat_light = CombatLight::default();
    let mut hit_screen_flash = 0.0f32;
    let mut foliage_wakes = FoliageWakeSim::default();
    let mut water_waves = WaterWaveSim::new(&grid);
    let mut wave_rgba = [128u8; WAVE_COLS * 4];

    loop {
        let frame_dt = get_frame_time();
        time_sec += frame_dt;

        // Capture input ONCE per render frame
        input.poll_frame(&tuning);

        if audio.needs_unlock() && input.any_input_this_frame {
            audio.unlock_and_load().await;
        }

        if input.debug_toggle_pressed {
            debug.toggle();
        }
        if is_key_pressed(KeyCode::F2) {
            camera.target_zoom = if camera.target_zoom > 1.5 { 1.0 } else { 2.3 };
        }
        if is_key_pressed(KeyCode::M) {
            debug.audio_mode = if debug.audio_mode == 0 { 1 } else { 0 };
        }

        if input.reset_pressed {
            room_idx = 0;
            let r0 = world.room(0);
            let sp = r0.spawn_point("default");
            grid = r0.grid.clone();
            safe_points = r0.safe_points.clone();
            benches = r0.benches.clone();
            checkpoint = CheckpointState::initial(&world);
            progress.reset();
            interactables.spawn_room(r0, &progress, &mut grid);
            enemy_pool.spawn_room(&r0.enemy_spawns);
            gates = r0.gates.clone();
            bench_prompt_alpha = 0.0;
            inspect_prompt_alpha = 0.0;
            lore_overlay_alpha = 0.0;
            world_w = grid.world_width();
            world_h = grid.world_height();
            pbr_arena.rebuild(&grid);
            parallax.rebuild(world_w, world_h, r0.biome_grade_id);
            instanced.rebuild(&grid);
            water.rebuild(&grid);
            volumetric.rebuild(&grid);
            water_waves = WaterWaveSim::new(&grid);
            particles.clear();
            player.reset_to(sp.x, sp.y);
            player.facing = sp.facing;
            cape.reset(
                vec2(player.aabb.center_x(), player.aabb.y + 15.0),
                player.facing,
            );
            camera.snap_to(player.aabb.center_x(), player.aabb.center_y(), world_w, world_h);
            clock.reset();
            input.clear_buffers();
            transition.reset();
            pending_area_name = None;
            minimap.reset();
            minimap.reveal_around(0, player.aabb.center_x(), player.aabb.center_y(), grid.tile_size);
            foliage_wakes.reset();
            active_biome_grade = ColorGradeParams::for_region(r0.biome_grade_id);
            title_card.reset_to(r0.area_name);
        }

        // Fixed 120Hz simulation loop
        clock.push_frame_dt(frame_dt);
        while clock.pop_step() {
            let (swap_req, entered_fade_in) = transition.step(FIXED_DT);
            if let Some(swap_target) = swap_req {
                let target_id = match swap_target {
                    SwapTarget::Gate { room_id, .. } => room_id,
                    SwapTarget::Checkpoint(cp) => cp.room_id,
                };
                if let Some(new_idx) = world.room_index(target_id) {
                    room_idx = new_idx;
                    let nr = world.room(room_idx);
                    grid = nr.grid.clone();
                    safe_points = nr.safe_points.clone();
                    benches = nr.benches.clone();
                    interactables.spawn_room(nr, &progress, &mut grid);
                    enemy_pool.spawn_room(&nr.enemy_spawns);
                    gates = nr.gates.clone();
                    world_w = grid.world_width();
                    world_h = grid.world_height();

                    // Explicit leak-free GPU instance/occlusion rebuild under full black fade
                    pbr_arena.rebuild(&grid);
                    parallax.rebuild(world_w, world_h, nr.biome_grade_id);
                    instanced.rebuild(&grid);
                    water.rebuild(&grid);
                    volumetric.rebuild(&grid);
                    water_waves = WaterWaveSim::new(&grid);
                    foliage_wakes.reset();
                    particles.clear();
                    combat_light = CombatLight::default();
                    hit_screen_flash = 0.0;
                    bench_prompt_alpha = 0.0;
                    inspect_prompt_alpha = 0.0;
                    lore_overlay_alpha = 0.0;
                    player.active_lore = None;

                    match swap_target {
                        SwapTarget::Gate { spawn_id, .. } => {
                            let sp = nr.spawn_point(spawn_id);
                            player.aabb.x = sp.x;
                            player.aabb.y = sp.y;
                            player.vx = 0.0;
                            player.vy = 0.0;
                            player.facing = sp.facing;
                            player.in_water = false;
                            player.safe_respawn_x = sp.x;
                            player.safe_respawn_y = sp.y;
                            player.initial_spawn_x = sp.x;
                            player.initial_spawn_y = sp.y;
                            player.action = ActionState::Ready;
                            player.locomotion = LocomotionState::Grounded;
                        }
                        SwapTarget::Checkpoint(cp) => {
                            let bench = cp.bench_id.and_then(|bid| nr.bench_by_id(bid));
                            player.respawn_at_checkpoint(&cp, bench);
                        }
                    }

                    cape.reset(
                        vec2(player.aabb.center_x() - player.facing as f32 * 4.0, player.aabb.y + 15.0),
                        player.facing,
                    );
                    camera.snap_to(player.aabb.center_x(), player.aabb.center_y(), world_w, world_h);
                    minimap.mark_visited(room_idx);
                    minimap.reveal_around(
                        room_idx,
                        player.aabb.center_x(),
                        player.aabb.center_y(),
                        grid.tile_size,
                    );
                    pending_area_name = Some(nr.area_name);
                }
            }
            if entered_fade_in {
                if let Some(area) = pending_area_name.take() {
                    title_card.show_if_new_area(area);
                }
            }

            if clock.consume_hitstop_tick() {
                continue;
            }

            if transition.is_active() {
                input.clear_buffers();
                input.up_held = false;
                input.down_held = false;
                input.bind_pressed = false;
                if let Some(wdir) = transition.auto_walk_dir() {
                    input.move_x = wdir;
                    player.facing = wdir;
                } else {
                    input.move_x = 0;
                    continue;
                }
            }

            events.clear();
            if !transition.is_active() {
                if !player.try_interact_lore(&interactables.tablets, &mut input)
                    && player
                        .try_rest_at_bench(
                            world.room(room_idx).id,
                            &benches,
                            &mut input,
                            &mut checkpoint,
                            &mut events,
                        )
                        .is_some()
                {
                    enemy_pool.reset_all();
                }
            }
            let prev_rosaries = player.rosaries;
            let hitstop = player.step_sim(
                FIXED_DT,
                &mut input,
                &grid,
                enemy_pool.as_mut_slice(),
                &safe_points,
                &tuning,
                &mut events,
            );
            if player.rosaries > prev_rosaries {
                progress.add_rosaries(player.rosaries - prev_rosaries);
                player.currency_pulse_timer = 0.28;
            }

            // World interactable slash checks (Lever, Breakable Wall, Destructible Props)
            let mut interact_hitstop = false;
            if let ActionState::SlashActive { dir, .. } = &player.action {
                let hb = slash_hitbox(&player.aabb, *dir);
                if interactables.handle_slash(
                    &hb,
                    player.slash_seq,
                    &mut grid,
                    &mut progress,
                    &mut interact_events,
                ) {
                    interact_hitstop = true;
                }
            }
            interactables.update_sim(
                FIXED_DT,
                &grid,
                &player.aabb,
                &mut progress,
                &mut interact_events,
            );
            player.rosaries = progress.rosaries;
            for ie in interact_events.drain(..) {
                match ie {
                    InteractEvent::LeverTriggered { x, y } => {
                        audio.play_lever_gate();
                        particles.spawn_hit_sparks(x, y, 10, Color::new(1.0, 0.88, 0.56, 1.0));
                        combat_light.trigger(x, y, [1.0, 0.86, 0.52], 6.0, 260.0, 0.24);
                    }
                    InteractEvent::GateOpened { x, y } => {
                        camera.add_shake(0.32, vec2(0.0, 1.0));
                        particles.spawn_dust(x, y + 36.0, 10, 90.0);
                    }
                    InteractEvent::WallCracked { x, y, .. } => {
                        audio.play_stone_crack();
                        camera.add_shake(0.24, vec2(player.facing as f32, 0.0));
                        particles.spawn_dust(x, y, 8, 120.0);
                        particles.spawn_chitin_burst(x, y, false, false);
                    }
                    InteractEvent::WallShattered { x, y } => {
                        audio.play_stone_shatter();
                        camera.add_shake(0.65, vec2(player.facing as f32, 0.0));
                        particles.spawn_dust(x, y, 16, 180.0);
                        particles.spawn_chitin_burst(x, y, false, true);
                        combat_light.trigger(x, y, [0.95, 0.90, 0.78], 7.5, 320.0, 0.28);
                    }
                    InteractEvent::PropShattered { x, y, kind } => {
                        audio.play_stone_crack();
                        let is_crystal = kind == level::world_graph::PropKind::MossCrystal;
                        particles.spawn_chitin_burst(x, y, is_crystal, false);
                        particles.spawn_dust(x, y, 6, 95.0);
                    }
                    InteractEvent::CurrencyPickedUp { .. } => {
                        audio.play_currency_pickup();
                        player.currency_pulse_timer = 0.28;
                    }
                }
            }

            enemy_events.clear();
            enemy_pool.update_sim(
                FIXED_DT,
                &grid,
                (player.aabb.center_x(), player.aabb.center_y()),
                &mut enemy_events,
            );
            for ee in enemy_events.drain(..) {
                match ee {
                    enemy::EnemyEvent::TelegraphAlert { x, y, .. } => {
                        audio.play_telegraph();
                        combat_light.trigger(x, y, [1.0, 0.56, 0.28], 4.2, 220.0, 0.20);
                    }
                    enemy::EnemyEvent::AttackStrike { x, y, kind, .. } => {
                        audio.play_slash();
                        if kind == EnemyKind::MossboundHusk {
                            particles.spawn_dust(x, y + 18.0, 6, 95.0);
                            camera.add_shake(0.16, vec2(0.0, 1.0));
                        }
                    }
                }
            }

            // Process gameplay events into audio, VFX, camera shake, combat lights, and cape impulses
            let mut kill_hit = false;
            for ev in events.drain(..) {
                match ev {
                    PlayerEvent::Jumped => {
                        audio.play_jump();
                        particles.spawn_dust(player.aabb.center_x(), player.aabb.bottom(), 6, 95.0);
                        cape.impulse(vec2(0.0, 260.0));
                    }
                    PlayerEvent::WallJumped { wall_dir } => {
                        audio.play_wall_jump();
                        let wx = if wall_dir > 0 {
                            player.aabb.right()
                        } else {
                            player.aabb.left()
                        };
                        particles.spawn_dust(wx, player.aabb.center_y(), 6, 80.0);
                        cape.impulse(vec2(-(wall_dir as f32) * 280.0, 200.0));
                    }
                    PlayerEvent::Landed { impact_vy } => {
                        audio.play_land();
                        let count = if impact_vy > 480.0 { 9 } else { 5 };
                        particles.spawn_dust(
                            player.aabb.center_x(),
                            player.aabb.bottom(),
                            count,
                            130.0,
                        );
                        cape.impulse(vec2(0.0, impact_vy * 0.45));
                    }
                    PlayerEvent::Skidded { x, y, dir } => {
                        particles.spawn_dust(x, y, 4, 75.0);
                        cape.impulse(vec2(dir as f32 * 240.0, -40.0));
                        foliage_wakes.push_wake(x, y, dir as f32, 16.0, 72.0);
                    }
                    PlayerEvent::Dashed { dir } => {
                        audio.play_dash();
                        camera.add_shake(0.22, vec2(dir as f32, 0.0));
                        particles.spawn_dust(player.aabb.center_x(), player.aabb.center_y(), 7, 90.0);
                        particles.spawn_dash_ghost(
                            player.aabb.x,
                            player.aabb.y,
                            player.aabb.w,
                            player.aabb.h,
                        );
                        cape.impulse(vec2(-(dir as f32) * 620.0, -40.0));
                        dash_ghost_timer = 0.032;
                    }
                    PlayerEvent::WallSlideTick { wall_dir } => {
                        let wx = if wall_dir > 0 {
                            player.aabb.right()
                        } else {
                            player.aabb.left()
                        };
                        particles.spawn_dust(wx, player.aabb.bottom() - 4.0, 1, 30.0);
                    }
                    PlayerEvent::Mantled { x, y, wall_dir } => {
                        audio.play_footstep();
                        particles.spawn_dust(x, y, 5, 72.0);
                        cape.impulse(vec2(-(wall_dir as f32) * 190.0, -170.0));
                        foliage_wakes.push_wake(x, y, wall_dir as f32, 16.0, 64.0);
                    }
                    PlayerEvent::Slashed { dir } => {
                        audio.play_slash();
                        let (ox, oy) = match dir {
                            SlashDir::Right => (44.0, 0.0),
                            SlashDir::Left => (-44.0, 0.0),
                            SlashDir::Up => (0.0, -44.0),
                            SlashDir::Down => (0.0, 44.0),
                        };
                        let px = player.aabb.center_x();
                        let py = player.aabb.center_y();
                        particles.spawn_slash_strands(px + ox * 0.7, py + oy * 0.7, dir);
                        let fdir = if dir == SlashDir::Left { -1.0 } else { 1.0 };
                        foliage_wakes.push_wake(px + ox, py + oy, fdir, 22.0, 92.0);
                        combat_light.trigger(px + ox, py + oy, [1.0, 0.94, 0.88], 4.6, 260.0, 0.14);
                    }
                    PlayerEvent::HitEnemy { x, y, dir, killed, kind } => {
                        if killed {
                            audio.play_kill();
                            kill_hit = true;
                        } else {
                            audio.play_hit();
                        }
                        let shake_vec = match dir {
                            SlashDir::Left => vec2(-1.0, 0.0),
                            SlashDir::Right => vec2(1.0, 0.0),
                            SlashDir::Up => vec2(0.0, -1.0),
                            SlashDir::Down => vec2(0.0, 1.0),
                        };
                        camera.add_shake(if killed { 0.72 } else { 0.46 }, shake_vec);
                        particles.spawn_white_hit_impact(x, y, dir, killed);
                        particles.spawn_chitin_burst(
                            x,
                            y,
                            kind == EnemyKind::SporeWasp,
                            killed || kind == EnemyKind::MossboundHusk,
                        );
                        combat_light.trigger(
                            x,
                            y,
                            [1.0, 0.99, 0.96],
                            if killed { 13.0 } else { 9.5 },
                            if killed { 440.0 } else { 360.0 },
                            if killed { 0.26 } else { 0.18 },
                        );
                        hit_screen_flash = hit_screen_flash.max(if killed { 0.15 } else { 0.08 });
                    }
                    PlayerEvent::Pogoed { x, y, is_spike } => {
                        audio.play_pogo(is_spike);
                        camera.add_shake(0.38, vec2(0.0, 1.0));
                        particles.spawn_pogo_white_hit(x, y, is_spike);
                        combat_light.trigger(
                            x,
                            y,
                            if is_spike {
                                [0.96, 0.98, 1.0]
                            } else {
                                [1.0, 0.90, 0.65]
                            },
                            8.5,
                            340.0,
                            0.17,
                        );
                        hit_screen_flash = hit_screen_flash.max(0.07);
                        cape.impulse(vec2(0.0, 380.0));
                    }
                    PlayerEvent::Hurt { x, y } => {
                        audio.play_hurt();
                        camera.add_shake(0.75, vec2(0.0, -1.0));
                        particles.spawn_hit_sparks(x, y, 14, Color::new(1.0, 0.25, 0.35, 1.0));
                        combat_light.trigger(x, y, [1.0, 0.22, 0.30], 6.5, 300.0, 0.22);
                        cape.reset(
                            vec2(player.aabb.center_x(), player.aabb.y + 15.0),
                            player.facing,
                        );
                    }
                    PlayerEvent::BindStarted { x, y } => {
                        audio.play_bind_channel();
                        particles.spawn_bind_threads(x, y);
                        bind_thread_timer = 0.06;
                        combat_light.trigger(x, y, [1.0, 0.96, 0.88], 4.8, 250.0, 0.26);
                    }
                    PlayerEvent::BindInterrupted { x, y } => {
                        particles.spawn_hit_sparks(x, y, 8, Color::new(1.0, 0.35, 0.40, 1.0));
                    }
                    PlayerEvent::BoundHeal { x, y } => {
                        audio.play_bind();
                        camera.add_shake(0.18, vec2(0.0, -1.0));
                        particles.spawn_hit_sparks(x, y, 16, Color::new(1.0, 0.98, 0.90, 1.0));
                        particles.spawn_ring(x, y, 14.0, Color::new(1.0, 0.96, 0.88, 0.95));
                        combat_light.trigger(x, y, [1.0, 0.98, 0.92], 9.0, 380.0, 0.32);
                    }
                    PlayerEvent::RestedAtBench { x, y } => {
                        audio.play_bench_rest();
                        particles.spawn_bench_rest_glow(x, y);
                        combat_light.trigger(x, y - 16.0, [1.0, 0.90, 0.68], 7.5, 340.0, 0.45);
                        cape.impulse(vec2(-(player.facing as f32) * 80.0, 60.0));
                    }
                    PlayerEvent::StoodUpFromBench => {
                        particles.spawn_dust(player.aabb.center_x(), player.aabb.bottom(), 4, 65.0);
                    }
                    PlayerEvent::DeathStarted { x, y } => {
                        audio.play_death();
                        camera.add_shake(0.95, vec2(0.0, -1.0));
                        particles.spawn_death_shatter(x, y);
                        combat_light.trigger(x, y, [1.0, 0.96, 0.92], 12.0, 440.0, 0.35);
                        hit_screen_flash = 0.22;
                    }
                    PlayerEvent::DeathRespawnReady => {
                        transition.trigger_checkpoint_respawn(checkpoint);
                    }
                    PlayerEvent::WaterSplash { x, y, entering, speed } => {
                        audio.play_water_splash(entering, speed);
                        let imp = if entering {
                            -(speed * 0.65).clamp(110.0, 310.0)
                        } else {
                            190.0
                        };
                        water_waves.splash(x, imp, 2);
                        let count = if entering { 11 } else { 7 };
                        particles.spawn_water_splash(x, y, count);
                    }
                    PlayerEvent::WaterWade { x, y } => {
                        audio.play_water_wade();
                        water_waves.splash(x, -65.0, 1);
                        particles.spawn_water_splash(x, y, 2);
                    }
                    PlayerEvent::Footstep { .. } => {
                        audio.play_footstep();
                    }
                }
            }

            if hitstop || interact_hitstop {
                clock.trigger_hitstop(if kill_hit {
                    tuning.hitstop_ms * 1.45
                } else if interact_hitstop && !hitstop {
                    tuning.hitstop_ms * 0.75
                } else {
                    tuning.hitstop_ms
                });
            }

            // Guardrail 1: VerletCape, FoliageWakeSim, and WaterWaveSim strictly at 120Hz fixed timestep
            let cape_anchor = vec2(
                player.aabb.center_x() - player.facing as f32 * 4.0,
                player.aabb.y + 15.0,
            );
            cape.step_fixed(
                FIXED_DT,
                cape_anchor,
                vec2(player.vx, player.vy),
                player.facing,
                player.aabb.bottom(),
                player.locomotion == LocomotionState::Grounded,
            );
            let snap_pommel = PlayerVisualSnapshot::from_player(&player);
            let pommel_pos = compute_needle_pommel(&snap_pommel);
            cape.step_needle_thread(FIXED_DT, pommel_pos, vec2(player.vx, player.vy), player.facing);
            foliage_wakes.step_fixed(FIXED_DT);
            water_waves.step_fixed(FIXED_DT);

            if matches!(player.locomotion, LocomotionState::Binding { .. }) {
                bind_thread_timer -= FIXED_DT;
                if bind_thread_timer <= 0.0 {
                    bind_thread_timer = 0.085;
                    particles.spawn_bind_threads(player.aabb.center_x(), player.aabb.center_y());
                }
            }

            if matches!(player.locomotion, LocomotionState::Dash { .. }) {
                particles.push_dash_ribbon(player.aabb.center_x(), player.aabb.center_y());
                foliage_wakes.push_wake(
                    player.aabb.center_x(),
                    player.aabb.bottom() - 8.0,
                    player.facing as f32,
                    24.0,
                    88.0,
                );
                dash_ghost_timer -= FIXED_DT;
                if dash_ghost_timer <= 0.0 {
                    dash_ghost_timer = 0.032;
                    particles.spawn_dash_ghost(
                        player.aabb.x,
                        player.aabb.y,
                        player.aabb.w,
                        player.aabb.h,
                    );
                }
            } else if player.vx.abs() > 80.0 {
                foliage_wake_timer -= FIXED_DT;
                if foliage_wake_timer <= 0.0 {
                    foliage_wake_timer = 0.09;
                    foliage_wakes.push_wake(
                        player.aabb.center_x(),
                        player.aabb.bottom() - 6.0,
                        player.vx.signum(),
                        13.0,
                        64.0,
                    );
                }
            }

            if !transition.is_active()
                && !matches!(player.locomotion, LocomotionState::Dead { .. })
            {
                transition.try_trigger(&player.aabb, &gates);
            }

            input.decay_buffers();
        }

        // Reveal fog-of-war minimap for active room
        minimap.reveal_around(room_idx, player.aabb.center_x(), player.aabb.center_y(), grid.tile_size);

        // Visual & VFX updates ALWAYS run (even during hitstop); springs/cloth/waves run at 120Hz above
        player.update_visuals(frame_dt, &tuning);
        title_card.update(frame_dt);
        enemy_pool.update_vfx_timers(frame_dt);
        combat_light.update(frame_dt, clock.in_hitstop());
        hit_screen_flash = (hit_screen_flash - frame_dt * 12.0).max(0.0);
        particles.update(if clock.in_hitstop() {
            frame_dt * 0.22
        } else {
            frame_dt
        });
        camera.update_follow(
            frame_dt,
            player.aabb.center_x(),
            player.aabb.center_y(),
            player.facing,
            world_w,
            world_h,
        );
        camera.update_shake(frame_dt);

        // Smoothly interpolate biome color grade and dynamic water proximity audio mix
        let cur_biome = world.room(room_idx).biome_grade_id;
        let target_biome_grade = ColorGradeParams::for_region(cur_biome);
        active_biome_grade = active_biome_grade.lerp(&target_biome_grade, (frame_dt * 2.2).clamp(0.0, 1.0));

        let p_col = (player.aabb.center_x() / grid.tile_size).floor() as isize;
        let p_row = (player.aabb.center_y() / grid.tile_size).floor() as isize;
        let mut nearest_water_d2 = f32::INFINITY;
        for dr in -4isize..=4 {
            for dc in -6isize..=6 {
                if grid.get(p_col + dc, p_row + dr) == physics::collision::TileKind::Water {
                    let d2 = (dc * dc + dr * dr) as f32;
                    if d2 < nearest_water_d2 {
                        nearest_water_d2 = d2;
                    }
                }
            }
        }
        let water_proximity = if nearest_water_d2.is_finite() {
            (1.0 - (nearest_water_d2.sqrt() / 7.2)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        audio.update_mix(frame_dt, water_proximity, player.in_water, cur_biome, debug.audio_mode);

        // --- RENDER ---
        let (rt_cam, _screen_cam, viewport, cam_rect) = camera.frame_cameras(scene_rt.clone());
        let rt_pass = Some(scene_rt.render_pass.raw_miniquad_id());
        let comp_pass = composite_rt.render_pass.raw_miniquad_id();
        let rt_mvp = rt_cam.matrix();
        let rt_vp = (0, 0, 1280, 720);

        // Pass 1: Render full world (except planar water) into offscreen 1280x720 RenderTarget
        set_camera(&rt_cam);
        clear_background(Color::new(0.015, 0.025, 0.030, 1.0));

        // Pack 5 dynamic PBR lights: Hero (slot 0) + 4 nearest Silken Bell-Lanterns (or active CombatLight in slot 4)
        let mut light_pos = [[0.0f32; 4]; 5];
        let mut light_col = [[0.0f32; 4]; 5];
        let hero_boost = if player.bind_flash_timer > 0.0 {
            2.7
        } else if matches!(player.action, ActionState::SlashActive { .. }) {
            1.85
        } else if matches!(player.locomotion, LocomotionState::Dash { .. }) {
            1.4
        } else {
            1.0
        };
        light_pos[0] = [player.aabb.center_x(), player.aabb.center_y() - 12.0, 82.0, 290.0];
        light_col[0] = [1.0, 0.88, 0.78, 2.3 * hero_boost];

        // Select 4 nearest warm light sources (Bell-Lanterns + Bench shrine lanterns) for dynamic PBR lighting
        let mut light_candidates: Vec<(f32, [f32; 4], [f32; 4])> = enemy_pool
            .as_slice()
            .iter()
            .filter(|e| e.kind == EnemyKind::PogoOrb)
            .map(|e| {
                let dx = e.aabb.center_x() - player.aabb.center_x();
                let dy = e.aabb.center_y() - player.aabb.center_y();
                let pulse = 1.0 + e.pulse_timer * 2.8 + (time_sec * 3.1 + e.bob_phase).sin() * 0.08;
                (
                    dx * dx + dy * dy,
                    [e.aabb.center_x(), e.aabb.center_y(), 74.0, 320.0],
                    [1.0, 0.68, 0.34, 3.6 * pulse],
                )
            })
            .collect();
        for b in &benches {
            let lx = b.x - b.seat_facing as f32 * 16.0;
            let ly = b.floor_y - 61.0;
            let dx = lx - player.aabb.center_x();
            let dy = ly - player.aabb.center_y();
            let active_boost = if checkpoint.bench_id == Some(b.id) { 1.35 } else { 1.0 };
            let pulse = 0.94 + 0.06 * (time_sec * 2.4).sin();
            light_candidates.push((
                dx * dx + dy * dy,
                [lx, ly, 70.0, 310.0],
                [1.0, 0.78, 0.44, 3.1 * active_boost * pulse],
            ));
        }
        light_candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (i, (_, pos, col)) in light_candidates.into_iter().take(4).enumerate() {
            let slot = i + 1;
            light_pos[slot] = pos;
            light_col[slot] = col;
        }
        // Active slash / white-hit / kill / pogo / bind combat flash overrides slot 4 for PBR + Volumetric scattering
        if let Some((c_pos, c_col)) = combat_light.active_light() {
            light_pos[4] = c_pos;
            light_col[4] = c_col;
        }

        parallax.draw_backdrop(rt_pass, rt_mvp, rt_vp, camera.pos.x, time_sec);
        instanced.draw_spores(rt_pass, rt_mvp, rt_vp, time_sec, world_w, world_h);
        pbr_arena.draw(
            rt_pass,
            rt_mvp,
            rt_vp,
            time_sec,
            debug.pbr_debug_mode,
            cur_biome,
            &light_pos,
            &light_col,
        );
        let nearby_bench_id = if player.locomotion == LocomotionState::Grounded
            && player.action == ActionState::Ready
            && !transition.is_active()
        {
            benches
                .iter()
                .find(|b| player.aabb.overlaps(&b.interact_rect()))
                .map(|b| b.id)
        } else {
            None
        };
        let prompt_target = if nearby_bench_id.is_some() { 1.0 } else { 0.0 };
        bench_prompt_alpha += (prompt_target - bench_prompt_alpha) * (frame_dt * 10.0).clamp(0.0, 1.0);

        let nearby_tablet_id = if player.locomotion == LocomotionState::Grounded
            && player.action == ActionState::Ready
            && !transition.is_active()
            && nearby_bench_id.is_none()
        {
            interactables.nearby_tablet(&player.aabb).map(|t| t.id)
        } else {
            None
        };
        let ip_target = if nearby_tablet_id.is_some() { 1.0 } else { 0.0 };
        inspect_prompt_alpha += (ip_target - inspect_prompt_alpha) * (frame_dt * 10.0).clamp(0.0, 1.0);
        let lo_target = if player.active_lore.is_some() { 1.0 } else { 0.0 };
        lore_overlay_alpha += (lo_target - lore_overlay_alpha) * (frame_dt * 9.0).clamp(0.0, 1.0);

        draw_arena_overlays(&grid, time_sec, &textures, debug.show_intgrid);
        draw_transition_gates(&gates, time_sec, &textures);
        draw_interactables_overlays(
            &interactables,
            nearby_tablet_id,
            inspect_prompt_alpha,
            time_sec,
            &textures,
        );
        draw_benches_overlays(
            &benches,
            checkpoint.bench_id,
            nearby_bench_id,
            matches!(player.locomotion, LocomotionState::Resting { .. }),
            bench_prompt_alpha,
            time_sec,
            &textures,
        );
        draw_enemies_overlays(enemy_pool.as_slice(), time_sec, &textures, debug.show_hitboxes);
        build_enemies_pbr_mesh(&mut enemy_pbr.mesh, enemy_pool.as_slice(), time_sec);
        build_benches_pbr_mesh(&mut enemy_pbr.mesh, &benches, checkpoint.bench_id, time_sec);
        build_interactables_pbr_mesh(&mut enemy_pbr.mesh, &interactables, time_sec);
        enemy_pbr.draw(
            rt_pass,
            rt_mvp,
            rt_vp,
            time_sec,
            debug.pbr_debug_mode,
            &light_pos,
            &light_col,
        );

        particles.draw_ghosts();
        instanced.draw_foliage(
            rt_pass,
            rt_mvp,
            rt_vp,
            time_sec,
            player.aabb.center_x(),
            player.aabb.bottom(),
            player.vx,
            matches!(player.locomotion, LocomotionState::Dash { .. }),
            foliage_wakes.pack_uniforms(),
        );

        let snap = PlayerVisualSnapshot::from_player(&player);
        draw_player_aura(&snap, &textures);
        build_silk_knight_mesh(&mut char_pbr.mesh, &snap, &cape);
        char_pbr.draw(
            rt_pass,
            rt_mvp,
            rt_vp,
            time_sec,
            debug.pbr_debug_mode,
            &light_pos,
            &light_col,
        );
        if debug.show_verlet {
            cape.draw_debug();
        }

        if let Some(progress) = player.slash_arc_progress() {
            draw_slash_arc(&player.aabb, player.last_slash_dir, progress, &textures);
        }

        particles.draw_particles();
        combat_light.draw_world_flare(&textures);

        if debug.show_hitboxes {
            draw_debug_hitboxes(&player);
        }
        unsafe {
            get_internal_gl().flush();
        }

        // Pass 2: Composite world + Water (with live 1D spring waves) + Volumetric + Bloom into composite_rt
        color_grading.copy_to_composite(comp_pass);
        water_waves.encode_rgba8(&mut wave_rgba);
        water.upload_waves(&wave_rgba);
        water.draw(
            Some(comp_pass),
            rt_mvp,
            rt_vp,
            cam_rect,
            time_sec,
            if debug.enable_reflections { 1.0 } else { 0.0 },
            world_w,
            player.aabb.center_x(),
            player.aabb.center_y(),
            player.in_water,
            player.vx,
        );
        parallax.draw_foreground(Some(comp_pass), rt_mvp, rt_vp, camera.pos.x, time_sec);
        if debug.enable_volumetric {
            volumetric.apply(
                Some(comp_pass),
                rt_vp,
                cam_rect,
                time_sec,
                debug.volumetric_intensity,
                &light_pos,
                &light_col,
            );
        }
        if debug.enable_bloom {
            bloom.apply(Some(comp_pass), rt_vp, debug.bloom_intensity);
        }

        // Present color-graded composite_rt to letterboxed screen viewport
        set_default_camera();
        clear_background(Color::new(0.012, 0.018, 0.022, 1.0));
        let (grade_params, grade_on) =
            ColorGradeParams::for_preset(debug.grade_preset, &active_biome_grade);
        let grade_strength = if grade_on { debug.grade_intensity } else { 0.0 };
        color_grading.present(viewport, &grade_params, grade_strength, time_sec);

        // Pass 3: Screen-space Post, HUD, Minimap, Title Card & Debug Overlay
        set_default_camera();
        if hit_screen_flash > 0.002 {
            draw_rectangle(
                viewport.0 as f32,
                viewport.1 as f32,
                viewport.2 as f32,
                viewport.3 as f32,
                Color::new(1.0, 0.99, 0.97, hit_screen_flash),
            );
        }
        draw_texture_ex(
            &textures.vignette,
            0.0,
            0.0,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(screen_width(), screen_height())),
                ..Default::default()
            },
        );
        draw_damage_vignette(player.damage_vignette_timer);

        if player.respawn_fade_timer > 0.0 {
            let a = (player.respawn_fade_timer / 0.55).clamp(0.0, 1.0);
            draw_rectangle(
                0.0,
                0.0,
                screen_width(),
                screen_height(),
                Color::new(0.02, 0.03, 0.04, a),
            );
        }

        draw_silksong_hud(&player, time_sec, &textures);
        let mut mm_y = 14.0;
        if !audio.is_unlocked() {
            mm_y += 32.0;
        }
        if input.gamepad_connected {
            mm_y += 30.0;
        }
        minimap.draw(&world, room_idx, &grid, &player, enemy_pool.as_slice(), time_sec, mm_y);
        title_card.draw();
        draw_lore_overlay(player.active_lore.as_ref(), lore_overlay_alpha);
        draw_transition_overlay(
            transition.fade_alpha().max(player.death_fade_alpha()),
            transition.show_loading_icon(),
            time_sec,
        );
        debug.draw_and_update(
            &mut tuning,
            &player,
            get_fps(),
            clock.hitstop_ticks,
            audio.is_unlocked(),
            input.gamepad_connected,
            (
                instanced.foliage_count,
                instanced.spore_count,
                pbr_arena.tile_count,
                water.water_count,
            ),
        );

        next_frame().await;
    }
}

fn draw_debug_hitboxes(player: &Player) {
    draw_rectangle_lines(
        player.aabb.x,
        player.aabb.y,
        player.aabb.w,
        player.aabb.h,
        1.8,
        SKYBLUE,
    );
    if let ActionState::SlashActive { dir, .. } = &player.action {
        let hb = slash_hitbox(&player.aabb, *dir);
        draw_rectangle(hb.x, hb.y, hb.w, hb.h, Color::new(1.0, 0.2, 0.3, 0.25));
        draw_rectangle_lines(hb.x, hb.y, hb.w, hb.h, 1.8, RED);
    }
}
