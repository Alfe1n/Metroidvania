pub mod synth;

use macroquad::audio::{load_sound_from_bytes, play_sound, PlaySoundParams, Sound};

pub struct AudioBank {
    unlocked: bool,
    attempted: bool,
    jump: Option<Sound>,
    land: Option<Sound>,
    dash: Option<Sound>,
    slash: Option<Sound>,
    hit: Option<Sound>,
    pogo: Option<Sound>,
    hurt: Option<Sound>,
    bind: Option<Sound>,
    splash: Option<Sound>,
}

impl AudioBank {
    pub fn new() -> Self {
        Self {
            unlocked: false,
            attempted: false,
            jump: None,
            land: None,
            dash: None,
            slash: None,
            hit: None,
            pogo: None,
            hurt: None,
            bind: None,
            splash: None,
        }
    }

    pub fn is_unlocked(&self) -> bool {
        self.unlocked
    }

    pub fn needs_unlock(&self) -> bool {
        !self.attempted
    }

    /// Lazy async init triggered after first user gesture (satisfies browser autoplay policy).
    pub async fn unlock_and_load(&mut self) {
        if self.attempted {
            return;
        }
        self.attempted = true;

        let jump_b = synth::gen_jump();
        let land_b = synth::gen_land();
        let dash_b = synth::gen_dash();
        let slash_b = synth::gen_slash();
        let hit_b = synth::gen_hit();
        let pogo_b = synth::gen_pogo();
        let hurt_b = synth::gen_hurt();
        let bind_b = synth::gen_bind();
        let splash_b = synth::gen_splash();

        self.jump = load_sound_from_bytes(&jump_b).await.ok();
        self.land = load_sound_from_bytes(&land_b).await.ok();
        self.dash = load_sound_from_bytes(&dash_b).await.ok();
        self.slash = load_sound_from_bytes(&slash_b).await.ok();
        self.hit = load_sound_from_bytes(&hit_b).await.ok();
        self.pogo = load_sound_from_bytes(&pogo_b).await.ok();
        self.hurt = load_sound_from_bytes(&hurt_b).await.ok();
        self.bind = load_sound_from_bytes(&bind_b).await.ok();
        self.splash = load_sound_from_bytes(&splash_b).await.ok();
        self.unlocked = self.jump.is_some() || self.slash.is_some();
    }

    fn play_opt(sound: &Option<Sound>, volume: f32) {
        if let Some(s) = sound {
            play_sound(
                s,
                PlaySoundParams {
                    looped: false,
                    volume,
                },
            );
        }
    }

    pub fn play_jump(&self) {
        Self::play_opt(&self.jump, 0.28);
    }

    pub fn play_land(&self) {
        Self::play_opt(&self.land, 0.20);
    }

    pub fn play_dash(&self) {
        Self::play_opt(&self.dash, 0.30);
    }

    pub fn play_slash(&self) {
        Self::play_opt(&self.slash, 0.30);
    }

    pub fn play_hit(&self) {
        Self::play_opt(&self.hit, 0.40);
    }

    pub fn play_pogo(&self) {
        Self::play_opt(&self.pogo, 0.42);
    }

    pub fn play_hurt(&self) {
        Self::play_opt(&self.hurt, 0.40);
    }

    pub fn play_bind(&self) {
        Self::play_opt(&self.bind, 0.36);
    }

    pub fn play_splash(&self) {
        Self::play_opt(&self.splash, 0.32);
    }
}
