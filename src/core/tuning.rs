#[derive(Debug, Clone)]
pub struct TuningParams {
    #[allow(dead_code)]
    pub tile_size: f32,
    pub player_w: f32,
    pub player_h: f32,

    // Horizontal run
    pub run_max_speed: f32,
    pub ground_accel: f32,
    pub ground_decel: f32,
    pub air_accel: f32,
    pub air_decel: f32,

    // Vertical & Jump
    pub gravity_rise: f32,
    pub gravity_fall: f32,
    pub max_fall_speed: f32,
    pub jump_velocity: f32,
    pub jump_cut_mult: f32,
    pub coyote_ms: f32,
    pub jump_buffer_ms: f32,
    pub corner_correction_px: f32,

    // Wall mechanics
    pub wall_slide_speed: f32,
    pub wall_jump_vx: f32,
    pub wall_jump_vy: f32,
    pub wall_jump_lock_ms: f32,
    pub wall_coyote_ms: f32,
    pub wall_stick_ms: f32,

    // Dash
    pub dash_speed: f32,
    pub dash_duration_ms: f32,
    pub dash_cooldown_ms: f32,

    // Combat & Hitstop
    pub slash_startup_ms: f32,
    pub slash_active_ms: f32,
    pub slash_recovery_ms: f32,
    pub slash_cooldown_ms: f32,
    pub slash_buffer_ms: f32,
    pub dash_buffer_ms: f32,
    pub pogo_velocity: f32,
    pub hitstop_ms: f32,
    pub recoil_vx: f32,
}

impl Default for TuningParams {
    fn default() -> Self {
        Self {
            tile_size: 40.0,
            player_w: 24.0,
            player_h: 44.0,

            run_max_speed: 360.0,
            ground_accel: 3200.0,
            ground_decel: 3600.0,
            air_accel: 2400.0,
            air_decel: 950.0,

            gravity_rise: 1850.0,
            gravity_fall: 2600.0,
            max_fall_speed: 820.0,
            jump_velocity: -640.0,
            jump_cut_mult: 0.45,
            coyote_ms: 100.0,
            jump_buffer_ms: 115.0,
            corner_correction_px: 10.0,

            wall_slide_speed: 115.0,
            wall_jump_vx: 440.0,
            wall_jump_vy: -650.0,
            wall_jump_lock_ms: 140.0,
            wall_coyote_ms: 120.0,
            wall_stick_ms: 95.0,

            dash_speed: 780.0,
            dash_duration_ms: 145.0,
            dash_cooldown_ms: 260.0,

            slash_startup_ms: 20.0,
            slash_active_ms: 65.0,
            slash_recovery_ms: 85.0,
            slash_cooldown_ms: 170.0,
            slash_buffer_ms: 100.0,
            dash_buffer_ms: 100.0,
            pogo_velocity: -600.0,
            hitstop_ms: 50.0,
            recoil_vx: 220.0,
        }
    }
}

impl TuningParams {
    pub fn reset_defaults(&mut self) {
        *self = Self::default();
    }
}
