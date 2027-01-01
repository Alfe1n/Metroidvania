pub const FLAG_GATE_MOSSGROTTO_SHORTCUT: u8 = 0;
pub const FLAG_LEVER_MOSSGROTTO_SHORTCUT: u8 = 1;
pub const FLAG_WALL_MOSSGROTTO_SECRET: u8 = 2;
pub const FLAG_WALL_SUNLIT_CACHE: u8 = 3;

pub const FLAG_PROP_R1_URN: u8 = 10;
pub const FLAG_PROP_R1_CRYSTAL: u8 = 11;
pub const FLAG_PROP_R1_RELIQUARY: u8 = 12;
pub const FLAG_PROP_R2_CRYSTAL: u8 = 13;
pub const FLAG_PROP_R2_URN: u8 = 14;
pub const FLAG_PROP_R2_RELIQUARY: u8 = 15;
pub const FLAG_PROP_R3_URN: u8 = 16;
pub const FLAG_PROP_R3_RELIQUARY: u8 = 17;

/// Zero-allocation persistent world state surviving room transitions and Bench respawns.
#[derive(Debug, Clone, Default)]
pub struct WorldProgress {
    flags: u64,
    pub rosaries: u32,
}

impl WorldProgress {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_set(&self, flag: u8) -> bool {
        if flag >= 64 {
            return false;
        }
        (self.flags & (1u64 << flag)) != 0
    }

    pub fn set(&mut self, flag: u8) {
        if flag < 64 {
            self.flags |= 1u64 << flag;
        }
    }

    pub fn add_rosaries(&mut self, amount: u32) {
        self.rosaries = self.rosaries.saturating_add(amount);
    }

    pub fn reset(&mut self) {
        self.flags = 0;
        self.rosaries = 0;
    }
}
