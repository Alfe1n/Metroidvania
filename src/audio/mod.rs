pub mod music;
pub mod synth;

use macroquad::audio::{load_sound_from_bytes, play_sound, set_sound_volume, PlaySoundParams, Sound};

pub struct AudioBank {
    unlocked: bool,
    attempted: bool,
    sfx_enabled: bool,
    bgm_started: bool,
    bgm_vol: f32,
    amb_vol: f32,
    sfx_counter: usize,

    bgm: Option<Sound>,
    ambience: Option<Sound>,
    jump: Option<Sound>,
    wall_jump: Option<Sound>,
    land: Option<Sound>,
    dash: Option<Sound>,
    slash: [Option<Sound>; 2],
    hit: Option<Sound>,
    kill: Option<Sound>,
    pogo_bell: Option<Sound>,
    pogo_spike: Option<Sound>,
    hurt: Option<Sound>,
    bind: Option<Sound>,
    bind_channel: Option<Sound>,
    bench_rest: Option<Sound>,
    death: Option<Sound>,
    telegraph: Option<Sound>,
    lever_gate: Option<Sound>,
    stone_crack: Option<Sound>,
    stone_shatter: Option<Sound>,
    pickup: Option<Sound>,
    water_plunge: Option<Sound>,
    water_exit: Option<Sound>,
    water_wade: [Option<Sound>; 2],
    footstep: [Option<Sound>; 2],
}

impl AudioBank {
    pub fn new() -> Self {
        Self {
            unlocked: false,
            attempted: false,
            sfx_enabled: true,
            bgm_started: false,
            bgm_vol: 0.24,
            amb_vol: 0.16,
            sfx_counter: 0,
            bgm: None,
            ambience: None,
            jump: None,
            wall_jump: None,
            land: None,
            dash: None,
            slash: [None, None],
            hit: None,
            kill: None,
            pogo_bell: None,
            pogo_spike: None,
            hurt: None,
            bind: None,
            bind_channel: None,
            bench_rest: None,
            death: None,
            telegraph: None,
            lever_gate: None,
            stone_crack: None,
            stone_shatter: None,
            pickup: None,
            water_plunge: None,
            water_exit: None,
            water_wade: [None, None],
            footstep: [None, None],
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
        let wall_jump_b = synth::gen_wall_jump();
        let land_b = synth::gen_land();
        let dash_b = synth::gen_dash();
        let slash0_b = synth::gen_slash_variant(0);
        let slash1_b = synth::gen_slash_variant(1);
        let hit_b = synth::gen_hit();
        let kill_b = synth::gen_kill();
        let pogo_bell_b = synth::gen_pogo_bell();
        let pogo_spike_b = synth::gen_pogo_spike();
        let hurt_b = synth::gen_hurt();
        let bind_b = synth::gen_bind();
        let bind_ch_b = synth::gen_bind_channel();
        let bench_b = synth::gen_bench_rest();
        let death_b = synth::gen_player_death();
        let tele_b = synth::gen_enemy_telegraph();
        let lever_b = synth::gen_lever_gate();
        let crack_b = synth::gen_stone_crack();
        let shatter_b = synth::gen_stone_shatter();
        let pickup_b = synth::gen_currency_pickup();
        let w_plunge_b = synth::gen_water_plunge();
        let w_exit_b = synth::gen_water_exit();
        let w_wade0_b = synth::gen_water_wade(0);
        let w_wade1_b = synth::gen_water_wade(1);
        let step0_b = synth::gen_footstep(0);
        let step1_b = synth::gen_footstep(1);
        let amb_b = synth::gen_cavern_ambience();
        let bgm_b = music::gen_mossgrotto_bgm();

        self.jump = load_sound_from_bytes(&jump_b).await.ok();
        self.wall_jump = load_sound_from_bytes(&wall_jump_b).await.ok();
        self.land = load_sound_from_bytes(&land_b).await.ok();
        self.dash = load_sound_from_bytes(&dash_b).await.ok();
        self.slash[0] = load_sound_from_bytes(&slash0_b).await.ok();
        self.slash[1] = load_sound_from_bytes(&slash1_b).await.ok();
        self.hit = load_sound_from_bytes(&hit_b).await.ok();
        self.kill = load_sound_from_bytes(&kill_b).await.ok();
        self.pogo_bell = load_sound_from_bytes(&pogo_bell_b).await.ok();
        self.pogo_spike = load_sound_from_bytes(&pogo_spike_b).await.ok();
        self.hurt = load_sound_from_bytes(&hurt_b).await.ok();
        self.bind = load_sound_from_bytes(&bind_b).await.ok();
        self.bind_channel = load_sound_from_bytes(&bind_ch_b).await.ok();
        self.bench_rest = load_sound_from_bytes(&bench_b).await.ok();
        self.death = load_sound_from_bytes(&death_b).await.ok();
        self.telegraph = load_sound_from_bytes(&tele_b).await.ok();
        self.lever_gate = load_sound_from_bytes(&lever_b).await.ok();
        self.stone_crack = load_sound_from_bytes(&crack_b).await.ok();
        self.stone_shatter = load_sound_from_bytes(&shatter_b).await.ok();
        self.pickup = load_sound_from_bytes(&pickup_b).await.ok();
        self.water_plunge = load_sound_from_bytes(&w_plunge_b).await.ok();
        self.water_exit = load_sound_from_bytes(&w_exit_b).await.ok();
        self.water_wade[0] = load_sound_from_bytes(&w_wade0_b).await.ok();
        self.water_wade[1] = load_sound_from_bytes(&w_wade1_b).await.ok();
        self.footstep[0] = load_sound_from_bytes(&step0_b).await.ok();
        self.footstep[1] = load_sound_from_bytes(&step1_b).await.ok();
        self.ambience = load_sound_from_bytes(&amb_b).await.ok();
        self.bgm = load_sound_from_bytes(&bgm_b).await.ok();

        self.unlocked = self.jump.is_some() || self.bgm.is_some() || self.ambience.is_some();

        if !self.bgm_started {
            self.bgm_started = true;
            if let Some(s) = &self.bgm {
                play_sound(
                    s,
                    PlaySoundParams {
                        looped: true,
                        volume: self.bgm_vol,
                    },
                );
            }
            if let Some(s) = &self.ambience {
                play_sound(
                    s,
                    PlaySoundParams {
                        looped: true,
                        volume: self.amb_vol,
                    },
                );
            }
        }
    }

    /// Smoothly updates looping stereo BGM and proximity-based cavern brook ambience across biomes.
    /// `audio_mode`: `0 = Music + Ambience`, `1 = Ambience Only`, `2 = SFX Only`, `3 = Muted`.
    pub fn update_mix(
        &mut self,
        dt: f32,
        water_proximity: f32,
        in_water: bool,
        biome_id: usize,
        audio_mode: u8,
    ) {
        self.sfx_enabled = audio_mode != 3;
        if !self.bgm_started {
            return;
        }
        let biome_bgm = match biome_id {
            3 => 0.27, // Sunlit Crossing — warm lifted presence
            4 => 0.20, // Bonebottom Outskirts — moody hushed atmosphere
            _ => 0.24, // Mossgrotto — balanced cavern strings
        };
        let target_bgm = if audio_mode == 0 {
            if in_water { biome_bgm * 0.72 } else { biome_bgm }
        } else {
            0.0
        };
        let target_amb = if audio_mode == 0 || audio_mode == 1 {
            let base = if biome_id == 4 { 0.16 } else { 0.13 };
            base + water_proximity.clamp(0.0, 1.0) * 0.25
        } else {
            0.0
        };
        let k = (dt * 1.8).clamp(0.0, 1.0);
        self.bgm_vol += (target_bgm - self.bgm_vol) * k;
        self.amb_vol += (target_amb - self.amb_vol) * k;

        if let Some(s) = &self.bgm {
            set_sound_volume(s, self.bgm_vol);
        }
        if let Some(s) = &self.ambience {
            set_sound_volume(s, self.amb_vol);
        }
    }

    fn play_opt(&self, sound: &Option<Sound>, volume: f32) {
        if !self.sfx_enabled {
            return;
        }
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

    fn next_variant(&mut self) -> usize {
        let idx = self.sfx_counter % 2;
        self.sfx_counter = self.sfx_counter.wrapping_add(1);
        idx
    }

    pub fn play_jump(&self) {
        self.play_opt(&self.jump, 0.26);
    }

    pub fn play_wall_jump(&self) {
        self.play_opt(&self.wall_jump, 0.28);
    }

    pub fn play_land(&self) {
        self.play_opt(&self.land, 0.22);
    }

    pub fn play_footstep(&mut self) {
        let idx = self.next_variant();
        self.play_opt(&self.footstep[idx], 0.14);
    }

    pub fn play_dash(&self) {
        self.play_opt(&self.dash, 0.28);
    }

    pub fn play_slash(&mut self) {
        let idx = self.next_variant();
        self.play_opt(&self.slash[idx], 0.30);
    }

    pub fn play_hit(&self) {
        self.play_opt(&self.hit, 0.38);
    }

    pub fn play_kill(&self) {
        self.play_opt(&self.kill, 0.44);
    }

    pub fn play_pogo(&self, is_spike: bool) {
        if is_spike {
            self.play_opt(&self.pogo_spike, 0.36);
        } else {
            self.play_opt(&self.pogo_bell, 0.40);
        }
    }

    pub fn play_hurt(&self) {
        self.play_opt(&self.hurt, 0.38);
    }

    pub fn play_bind(&self) {
        self.play_opt(&self.bind, 0.36);
    }

    pub fn play_bind_channel(&self) {
        self.play_opt(&self.bind_channel, 0.28);
    }

    pub fn play_bench_rest(&self) {
        self.play_opt(&self.bench_rest, 0.36);
    }

    pub fn play_death(&self) {
        self.play_opt(&self.death, 0.44);
    }

    pub fn play_telegraph(&self) {
        self.play_opt(&self.telegraph, 0.26);
    }

    pub fn play_lever_gate(&self) {
        self.play_opt(&self.lever_gate, 0.36);
    }

    pub fn play_stone_crack(&self) {
        self.play_opt(&self.stone_crack, 0.34);
    }

    pub fn play_stone_shatter(&self) {
        self.play_opt(&self.stone_shatter, 0.44);
    }

    pub fn play_currency_pickup(&self) {
        self.play_opt(&self.pickup, 0.24);
    }

    pub fn play_water_splash(&self, entering: bool, speed: f32) {
        if entering && speed > 210.0 {
            let vol = (0.24 + ((speed - 210.0) / 480.0).clamp(0.0, 1.0) * 0.22).clamp(0.24, 0.46);
            self.play_opt(&self.water_plunge, vol);
        } else {
            let vol = if entering { 0.24 } else { 0.22 };
            self.play_opt(&self.water_exit, vol);
        }
    }

    pub fn play_water_wade(&mut self) {
        let idx = self.next_variant();
        self.play_opt(&self.water_wade[idx], 0.20);
    }
}
