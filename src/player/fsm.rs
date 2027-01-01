#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LocomotionState {
    Grounded,
    Airborne,
    WallSlide { wall_dir: i8 }, // -1 left wall, +1 right wall
    LedgeMantle {
        wall_dir: i8,
        timer: f32,
        duration: f32,
        start_x: f32,
        start_y: f32,
        target_x: f32,
        target_y: f32,
    },
    Dash { dir: i8, timer: f32 },
    Binding { timer: f32, duration: f32 },
    Resting {
        bench_x: f32,
        bench_floor_y: f32,
        seat_facing: i8,
    },
    Inspecting,
    Dead {
        timer: f32,
        duration: f32,
        respawn_requested: bool,
    },
    HurtStun { timer: f32 },
}

impl LocomotionState {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Grounded => "Grounded",
            Self::Airborne => "Airborne",
            Self::WallSlide { .. } => "WallSlide",
            Self::LedgeMantle { .. } => "LedgeMantle",
            Self::Dash { .. } => "Dash",
            Self::Binding { .. } => "Binding",
            Self::Resting { .. } => "Resting",
            Self::Inspecting => "Inspecting",
            Self::Dead { .. } => "Dead",
            Self::HurtStun { .. } => "HurtStun",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlashDir {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ActionState {
    Ready,
    SlashStartup {
        dir: SlashDir,
        timer: f32,
    },
    SlashActive {
        dir: SlashDir,
        timer: f32,
        hit_ids: Vec<u32>,
    },
    SlashRecovery {
        dir: SlashDir,
        timer: f32,
    },
}

impl ActionState {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Ready => "Ready",
            Self::SlashStartup { .. } => "SlashStartup",
            Self::SlashActive { .. } => "SlashActive",
            Self::SlashRecovery { .. } => "SlashRecovery",
        }
    }

    pub fn is_facing_locked(&self) -> bool {
        matches!(self, Self::SlashStartup { .. } | Self::SlashActive { .. })
    }

    pub fn can_dash_cancel(&self) -> bool {
        match self {
            Self::Ready => true,
            Self::SlashRecovery { .. } => true,
            Self::SlashActive { hit_ids, .. } => !hit_ids.is_empty(),
            Self::SlashStartup { .. } => false,
        }
    }
}
