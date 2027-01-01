use macroquad::prelude::*;

use super::timestep::ms_to_ticks;
use super::tuning::TuningParams;

pub const GP_CONNECTED: u32 = 1 << 0;
pub const GP_LEFT: u32 = 1 << 1;
pub const GP_RIGHT: u32 = 1 << 2;
pub const GP_UP: u32 = 1 << 3;
pub const GP_DOWN: u32 = 1 << 4;
pub const GP_JUMP: u32 = 1 << 5;
pub const GP_SLASH: u32 = 1 << 6;
pub const GP_DASH: u32 = 1 << 7;
pub const GP_RESET: u32 = 1 << 8;
pub const GP_DEBUG: u32 = 1 << 9;
pub const GP_BIND: u32 = 1 << 10;

#[cfg(target_arch = "wasm32")]
extern "C" {
    fn silk_gamepad_state() -> u32;
}

#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn silk_gamepad_crate_version() -> u32 {
    1
}

#[cfg(target_arch = "wasm32")]
fn read_gamepad_mask() -> u32 {
    unsafe { silk_gamepad_state() }
}

#[cfg(not(target_arch = "wasm32"))]
fn read_gamepad_mask() -> u32 {
    0
}

#[derive(Debug, Default, Clone, Copy)]
pub struct KeyboardSnapshot {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub jump_pressed: bool,
    pub jump_down: bool,
    pub slash_pressed: bool,
    pub dash_pressed: bool,
    pub bind_pressed: bool,
    pub debug_toggle_pressed: bool,
    pub reset_pressed: bool,
    pub extra_any_input: bool,
}

#[derive(Debug, Default, Clone)]
pub struct InputState {
    // Continuous held state
    pub move_x: i8,
    pub move_y: i8,
    pub jump_held: bool,
    pub jump_released_pending: bool,
    pub down_held: bool,
    pub up_held: bool,
    pub up_pressed: bool,
    prev_up_held: bool,

    // Edge-triggered UI actions (consumed once per frame)
    pub bind_pressed: bool,
    pub debug_toggle_pressed: bool,
    pub reset_pressed: bool,
    pub any_input_this_frame: bool,

    // Gamepad state
    pub gamepad_connected: bool,
    prev_gp_mask: u32,

    // Tick-based buffers (preserved during hitstop)
    pub jump_buffer_ticks: u32,
    pub dash_buffer_ticks: u32,
    pub slash_buffer_ticks: u32,
}

impl InputState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Capture Macroquad input state ONCE per render frame before the fixed-step loop.
    pub fn poll_frame(&mut self, tuning: &TuningParams) {
        let kb = KeyboardSnapshot {
            left: is_key_down(KeyCode::Left) || is_key_down(KeyCode::A),
            right: is_key_down(KeyCode::Right) || is_key_down(KeyCode::D),
            up: is_key_down(KeyCode::Up) || is_key_down(KeyCode::W),
            down: is_key_down(KeyCode::Down) || is_key_down(KeyCode::S),
            jump_pressed: is_key_pressed(KeyCode::Z)
                || is_key_pressed(KeyCode::Space)
                || is_key_pressed(KeyCode::K),
            jump_down: is_key_down(KeyCode::Z)
                || is_key_down(KeyCode::Space)
                || is_key_down(KeyCode::K),
            slash_pressed: is_key_pressed(KeyCode::X) || is_key_pressed(KeyCode::J),
            dash_pressed: is_key_pressed(KeyCode::C)
                || is_key_pressed(KeyCode::L)
                || is_key_pressed(KeyCode::LeftShift)
                || is_key_pressed(KeyCode::RightShift),
            bind_pressed: is_key_pressed(KeyCode::H) || is_key_pressed(KeyCode::V),
            debug_toggle_pressed: is_key_pressed(KeyCode::F1)
                || is_key_pressed(KeyCode::GraveAccent),
            reset_pressed: is_key_pressed(KeyCode::R),
            extra_any_input: is_mouse_button_pressed(MouseButton::Left)
                || is_mouse_button_pressed(MouseButton::Right)
                || get_last_key_pressed().is_some(),
        };

        let gp_mask = read_gamepad_mask();
        self.apply_inputs(kb, gp_mask, tuning);
    }

    pub fn apply_inputs(&mut self, kb: KeyboardSnapshot, gp_mask: u32, tuning: &TuningParams) {
        let gp_down = |bit: u32| (gp_mask & bit) != 0;
        let gp_pressed = |bit: u32| (gp_mask & bit) != 0 && (self.prev_gp_mask & bit) == 0;

        let left = kb.left || gp_down(GP_LEFT);
        let right = kb.right || gp_down(GP_RIGHT);
        let up = kb.up || gp_down(GP_UP);
        let down = kb.down || gp_down(GP_DOWN);

        self.move_x = (right as i8) - (left as i8);
        self.move_y = (down as i8) - (up as i8);
        self.up_held = up;
        self.up_pressed = up && !self.prev_up_held;
        self.prev_up_held = up;
        self.down_held = down;

        let jump_pressed = kb.jump_pressed || gp_pressed(GP_JUMP);
        let slash_pressed = kb.slash_pressed || gp_pressed(GP_SLASH);
        let dash_pressed = kb.dash_pressed || gp_pressed(GP_DASH);

        let prev_jump_held = self.jump_held;
        self.jump_held = kb.jump_down || gp_down(GP_JUMP);
        if prev_jump_held && !self.jump_held {
            self.jump_released_pending = true;
        }

        if jump_pressed {
            self.jump_buffer_ticks = ms_to_ticks(tuning.jump_buffer_ms);
        }
        if dash_pressed {
            self.dash_buffer_ticks = ms_to_ticks(tuning.dash_buffer_ms);
        }
        if slash_pressed {
            self.slash_buffer_ticks = ms_to_ticks(tuning.slash_buffer_ms);
        }

        self.bind_pressed = kb.bind_pressed || gp_pressed(GP_BIND);
        self.debug_toggle_pressed = kb.debug_toggle_pressed || gp_pressed(GP_DEBUG);
        self.reset_pressed = kb.reset_pressed || gp_pressed(GP_RESET);

        let gp_any_button = (gp_mask & !GP_CONNECTED) != 0;
        self.any_input_this_frame = left
            || right
            || up
            || down
            || jump_pressed
            || slash_pressed
            || dash_pressed
            || self.bind_pressed
            || self.debug_toggle_pressed
            || self.reset_pressed
            || kb.extra_any_input
            || gp_any_button;

        self.gamepad_connected = gp_down(GP_CONNECTED);
        self.prev_gp_mask = gp_mask;
    }

    pub fn consume_jump(&mut self) -> bool {
        if self.jump_buffer_ticks > 0 {
            self.jump_buffer_ticks = 0;
            true
        } else {
            false
        }
    }

    pub fn consume_dash(&mut self) -> bool {
        if self.dash_buffer_ticks > 0 {
            self.dash_buffer_ticks = 0;
            true
        } else {
            false
        }
    }

    pub fn consume_slash(&mut self) -> bool {
        if self.slash_buffer_ticks > 0 {
            self.slash_buffer_ticks = 0;
            true
        } else {
            false
        }
    }

    pub fn take_jump_released(&mut self) -> bool {
        let was = self.jump_released_pending;
        self.jump_released_pending = false;
        was
    }

    pub fn decay_buffers(&mut self) {
        self.jump_buffer_ticks = self.jump_buffer_ticks.saturating_sub(1);
        self.dash_buffer_ticks = self.dash_buffer_ticks.saturating_sub(1);
        self.slash_buffer_ticks = self.slash_buffer_ticks.saturating_sub(1);
    }

    pub fn clear_buffers(&mut self) {
        self.jump_buffer_ticks = 0;
        self.dash_buffer_ticks = 0;
        self.slash_buffer_ticks = 0;
        self.jump_released_pending = false;
        self.up_pressed = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gamepad_jump_press_latches_buffer_and_release_triggers_cut() {
        let tuning = TuningParams::default();
        let mut input = InputState::new();
        let kb = KeyboardSnapshot::default();

        // Press A on gamepad
        input.apply_inputs(kb, GP_CONNECTED | GP_JUMP, &tuning);
        assert!(input.gamepad_connected);
        assert!(input.jump_held);
        assert!(input.jump_buffer_ticks > 0);
        assert!(!input.jump_released_pending);

        // Consume buffer, hold A -> no duplicate buffer latch
        assert!(input.consume_jump());
        input.apply_inputs(kb, GP_CONNECTED | GP_JUMP, &tuning);
        assert_eq!(input.jump_buffer_ticks, 0);
        assert!(input.jump_held);

        // Release A -> triggers variable jump cut pending
        input.apply_inputs(kb, GP_CONNECTED, &tuning);
        assert!(!input.jump_held);
        assert!(input.take_jump_released());
    }

    #[test]
    fn gamepad_slash_and_dash_fire_once_per_press() {
        let tuning = TuningParams::default();
        let mut input = InputState::new();
        let kb = KeyboardSnapshot::default();

        input.apply_inputs(kb, GP_CONNECTED | GP_SLASH | GP_DASH, &tuning);
        assert!(input.consume_slash());
        assert!(input.consume_dash());
        assert!(input.any_input_this_frame);

        // Still held next frame -> must NOT re-trigger
        input.apply_inputs(kb, GP_CONNECTED | GP_SLASH | GP_DASH, &tuning);
        assert!(!input.consume_slash());
        assert!(!input.consume_dash());
    }

    #[test]
    fn gamepad_directions_populate_axes_and_connected_flag() {
        let tuning = TuningParams::default();
        let mut input = InputState::new();
        let kb = KeyboardSnapshot::default();

        input.apply_inputs(kb, GP_CONNECTED | GP_RIGHT | GP_UP, &tuning);
        assert!(input.gamepad_connected);
        assert_eq!(input.move_x, 1);
        assert_eq!(input.move_y, -1);
        assert!(input.up_held);
        assert!(!input.down_held);

        input.apply_inputs(kb, GP_CONNECTED | GP_LEFT | GP_DOWN, &tuning);
        assert_eq!(input.move_x, -1);
        assert_eq!(input.move_y, 1);
        assert!(!input.up_held);
        assert!(input.down_held);
    }
}
