pub const FIXED_DT: f32 = 1.0 / 120.0;
pub const MAX_FRAME_DT: f32 = 0.05;

#[derive(Debug, Clone)]
pub struct SimClock {
    pub accumulator: f32,
    pub hitstop_ticks: u32,
    pub total_ticks: u64,
}

impl Default for SimClock {
    fn default() -> Self {
        Self::new()
    }
}

impl SimClock {
    pub fn new() -> Self {
        Self {
            accumulator: 0.0,
            hitstop_ticks: 0,
            total_ticks: 0,
        }
    }

    pub fn push_frame_dt(&mut self, raw_dt: f32) {
        let clamped = raw_dt.clamp(0.0, MAX_FRAME_DT);
        self.accumulator += clamped;
    }

    pub fn pop_step(&mut self) -> bool {
        if self.accumulator >= FIXED_DT {
            self.accumulator -= FIXED_DT;
            self.total_ticks += 1;
            true
        } else {
            false
        }
    }

    pub fn trigger_hitstop(&mut self, ms: f32) {
        let ticks = ms_to_ticks(ms);
        self.hitstop_ticks = self.hitstop_ticks.max(ticks);
    }

    pub fn in_hitstop(&self) -> bool {
        self.hitstop_ticks > 0
    }

    pub fn consume_hitstop_tick(&mut self) -> bool {
        if self.hitstop_ticks > 0 {
            self.hitstop_ticks -= 1;
            true
        } else {
            false
        }
    }

    pub fn reset(&mut self) {
        self.accumulator = 0.0;
        self.hitstop_ticks = 0;
    }
}

pub fn ms_to_ticks(ms: f32) -> u32 {
    if ms <= 0.0 {
        0
    } else {
        ((ms / 1000.0) / FIXED_DT).round().max(1.0) as u32
    }
}
