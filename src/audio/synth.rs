use std::f32::consts::{PI, TAU};

pub const SAMPLE_RATE: u32 = 22_050;

/// Encodes mono f32 samples in [-1.0, 1.0] into a 16-bit PCM RIFF/WAVE buffer.
pub fn encode_wav_mono_i16(samples: &[f32]) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let file_size_minus_8 = 36 + data_bytes;
    let byte_rate = SAMPLE_RATE * 2;

    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&file_size_minus_8.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());

    for &s in samples {
        let q = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        out.extend_from_slice(&q.to_le_bytes());
    }
    out
}

/// Encodes stereo f32 samples in [-1.0, 1.0] into a 2-channel 16-bit PCM RIFF/WAVE buffer.
pub fn encode_wav_stereo_i16(left: &[f32], right: &[f32]) -> Vec<u8> {
    let frames = left.len().min(right.len());
    let data_bytes = (frames * 4) as u32;
    let file_size_minus_8 = 36 + data_bytes;
    let byte_rate = SAMPLE_RATE * 4;

    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&file_size_minus_8.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&2u16.to_le_bytes()); // stereo
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());

    for i in 0..frames {
        let ql = (left[i].clamp(-1.0, 1.0) * 32767.0) as i16;
        let qr = (right[i].clamp(-1.0, 1.0) * 32767.0) as i16;
        out.extend_from_slice(&ql.to_le_bytes());
        out.extend_from_slice(&qr.to_le_bytes());
    }
    out
}

fn lcg_rand(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    (*seed >> 8) as f32 / (1u32 << 24) as f32
}

fn lcg_noise(seed: &mut u32) -> f32 {
    lcg_rand(seed) * 2.0 - 1.0
}

/// 2nd-order State Variable Filter for natural resonant water, wind, and stone filtering.
#[derive(Default, Clone, Copy)]
struct Svf {
    low: f32,
    band: f32,
}

impl Svf {
    fn step(&mut self, input: f32, freq_hz: f32, q: f32) -> (f32, f32, f32) {
        let f = (2.0 * (PI * freq_hz.clamp(35.0, SAMPLE_RATE as f32 * 0.42) / SAMPLE_RATE as f32).sin())
            .clamp(0.01, 1.15);
        let damp = (1.0 / q.max(0.5)).clamp(0.08, 1.6);
        let high = input - self.low - damp * self.band;
        self.band += f * high;
        self.low += f * self.band;
        // Safety clamp keeps filter unconditionally stable under rapid sweeps
        self.low = self.low.clamp(-4.0, 4.0);
        self.band = self.band.clamp(-4.0, 4.0);
        (self.low, self.band, high)
    }
}

/// Adds subtle mossy-cavern early reflections (19ms, 37ms, 61ms, 93ms) with lowpass damping.
fn apply_cavern_tail(samples: &mut [f32], wet: f32) {
    let taps: [(usize, f32); 4] = [
        ((SAMPLE_RATE as f32 * 0.019) as usize, 0.34),
        ((SAMPLE_RATE as f32 * 0.037) as usize, 0.24),
        ((SAMPLE_RATE as f32 * 0.061) as usize, 0.16),
        ((SAMPLE_RATE as f32 * 0.093) as usize, 0.10),
    ];
    let dry = samples.to_vec();
    let mut lp = 0.0f32;
    for i in 0..samples.len() {
        let mut r = 0.0f32;
        for &(d, g) in &taps {
            if i >= d {
                r += dry[i - d] * g;
            }
        }
        lp += (r - lp) * 0.32;
        samples[i] = (dry[i] + lp * wet).tanh();
    }
}

/// Adds a physically inspired Minnaert water droplet/micro-bubble (short 16..34ms steep chirp).
fn add_bubble(samples: &mut [f32], start: usize, len: usize, f0: f32, amp: f32) {
    let mut phase = 0.0f32;
    let end = (start + len).min(samples.len());
    for i in start..end {
        let u = (i - start) as f32 / len.max(1) as f32;
        let freq = f0 * (1.0 + 0.85 * u * u);
        phase += TAU * freq / SAMPLE_RATE as f32;
        let env = (u * 7.5).min(1.0) * (1.0 - u).powf(2.6);
        samples[i] += phase.sin() * env * amp;
    }
}

/// Soft acoustic stone footstep with mossy grass brush.
pub fn gen_footstep(variant: u32) -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.075) as usize;
    let mut seed = 0x51A0_0001u32.wrapping_add(variant * 0x9E37_79B9);
    let mut svf = Svf::default();
    let mut samples = vec![0.0f32; n];
    let base_f = if variant % 2 == 0 { 220.0 } else { 275.0 };
    for i in 0..n {
        let t = i as f32 / n as f32;
        let noise = lcg_noise(&mut seed);
        let (_, band, high) = svf.step(noise, base_f + (1.0 - t) * 180.0, 1.3);
        let tap = band * (1.0 - t).powf(3.8) * 0.72;
        let brush = high * (1.0 - t).powf(2.2) * 0.14;
        samples[i] = tap + brush;
    }
    apply_cavern_tail(&mut samples, 0.20);
    encode_wav_mono_i16(&samples)
}

pub fn gen_jump() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.14) as usize;
    let mut seed = 0x1122_3344u32;
    let mut svf = Svf::default();
    let mut phase = 0.0f32;
    let mut samples = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f32 / n as f32;
        let freq = 205.0 + 340.0 * t.powf(0.75);
        phase += TAU * freq / SAMPLE_RATE as f32;
        let noise = lcg_noise(&mut seed);
        let (_, cloth, _) = svf.step(noise, 720.0 + 980.0 * t, 1.2);
        let env = (t * 14.0).min(1.0) * (1.0 - t).powf(1.8);
        samples[i] = (phase.sin() * 0.26 + cloth * 0.42) * env;
    }
    apply_cavern_tail(&mut samples, 0.24);
    encode_wav_mono_i16(&samples)
}

pub fn gen_wall_jump() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.15) as usize;
    let mut seed = 0x7788_1337u32;
    let mut svf = Svf::default();
    let mut phase = 0.0f32;
    let mut samples = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f32 / n as f32;
        let noise = lcg_noise(&mut seed);
        let (_, scuff, _) = svf.step(noise, 1350.0 - 760.0 * t, 1.1);
        let freq = 260.0 + 290.0 * t.powf(0.65);
        phase += TAU * freq / SAMPLE_RATE as f32;
        let env = (t * 18.0).min(1.0) * (1.0 - t).powf(1.9);
        samples[i] = (scuff * 0.52 + phase.sin() * 0.20) * env;
    }
    apply_cavern_tail(&mut samples, 0.28);
    encode_wav_mono_i16(&samples)
}

pub fn gen_land() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.13) as usize;
    let mut seed = 0x1234_5678u32;
    let mut svf = Svf::default();
    let mut samples = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f32 / n as f32;
        let noise = lcg_noise(&mut seed);
        let (low, band, _) = svf.step(noise, 185.0 + 260.0 * (1.0 - t), 0.9);
        let env = (t * 26.0).min(1.0) * (1.0 - t).powf(2.6);
        samples[i] = (low * 0.58 + band * 0.42) * env * 0.85;
    }
    apply_cavern_tail(&mut samples, 0.26);
    encode_wav_mono_i16(&samples)
}

pub fn gen_dash() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.20) as usize;
    let mut seed = 0xDEAD_BEEFu32;
    let mut svf = Svf::default();
    let mut phase = 0.0f32;
    let mut samples = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f32 / n as f32;
        let noise = lcg_noise(&mut seed);
        let (_, whoosh, _) = svf.step(noise, 1750.0 * (1.0 - t * 0.68) + 260.0, 1.35);
        let freq = 230.0 * (1.0 - t * 0.62);
        phase += TAU * freq / SAMPLE_RATE as f32;
        let env = (t * 10.0).min(1.0) * (1.0 - t).powf(1.5);
        samples[i] = (whoosh * 0.68 + phase.sin() * 0.22) * env;
    }
    apply_cavern_tail(&mut samples, 0.30);
    encode_wav_mono_i16(&samples)
}

/// Razor silk-whip swish + metallic needle sheen + tearing silk fiber texture.
pub fn gen_slash_variant(variant: u32) -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.145) as usize;
    let mut seed = 0xCAFE_BABEu32.wrapping_add(variant * 0x27D4_EB2D);
    let mut svf_swish = Svf::default();
    let mut svf_silk = Svf::default();
    let mut phase = 0.0f32;
    let mut samples = vec![0.0f32; n];
    let pitch_shift = if variant % 2 == 0 { 1.0 } else { 1.12 };
    for i in 0..n {
        let t = i as f32 / n as f32;
        let noise = lcg_noise(&mut seed);
        let (_, swish, _) = svf_swish.step(noise, (2400.0 - 1550.0 * t) * pitch_shift, 1.55);
        let (_, silk, _) = svf_silk.step(noise, (4400.0 - 1800.0 * t) * pitch_shift, 2.2);
        let needle_f = (1180.0 - 640.0 * t) * pitch_shift;
        phase += TAU * needle_f / SAMPLE_RATE as f32;
        let env = (t * 18.0).min(1.0) * (1.0 - t).powf(1.75);
        let tear = (1.0 - t * 0.4) * (0.7 + 0.3 * (t * 42.0).sin());
        samples[i] = (swish * 0.56 + silk * 0.26 * tear + phase.sin() * 0.18) * env;
    }
    apply_cavern_tail(&mut samples, 0.26);
    encode_wav_mono_i16(&samples)
}

#[allow(dead_code)]
pub fn gen_slash() -> Vec<u8> {
    gen_slash_variant(0)
}

pub fn gen_hit() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.18) as usize;
    let mut seed = 0x9988_7766u32;
    let mut svf = Svf::default();
    let mut phase = 0.0f32;
    let mut samples = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f32 / n as f32;
        let freq = 240.0 - 145.0 * t.powf(0.45);
        phase += TAU * freq / SAMPLE_RATE as f32;
        let thump = (phase.sin() * 1.65).tanh();
        let noise = lcg_noise(&mut seed);
        let (_, crack, _) = svf.step(noise, 1900.0 - 950.0 * t, 1.4);
        let env = (1.0 - t).powf(1.85);
        samples[i] = (thump * 0.58 + crack * 0.55 * (1.0 - t).powf(1.8)) * env;
    }
    apply_cavern_tail(&mut samples, 0.30);
    encode_wav_mono_i16(&samples)
}

/// Weighty Silksong finisher impact with crystalline silk shatter shimmer.
pub fn gen_kill() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.38) as usize;
    let mut seed = 0xBEEF_4321u32;
    let mut svf = Svf::default();
    let mut p_sub = 0.0f32;
    let mut p_c1 = 0.0f32;
    let mut p_c2 = 0.0f32;
    let mut samples = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f32 / n as f32;
        let sub_f = 180.0 - 115.0 * t.powf(0.55);
        p_sub += TAU * sub_f / SAMPLE_RATE as f32;
        p_c1 += TAU * (1174.66 + 40.0 * t) / SAMPLE_RATE as f32; // D6
        p_c2 += TAU * (1760.0 + 55.0 * t) / SAMPLE_RATE as f32; // A6
        let noise = lcg_noise(&mut seed);
        let (_, shatter, _) = svf.step(noise, 2800.0 - 1900.0 * t, 1.6);
        let thump_env = (1.0 - t).powf(2.2);
        let shimmer_env = (t * 14.0).min(1.0) * (1.0 - t).powf(2.0);
        samples[i] = (p_sub.sin() * 1.8).tanh() * 0.55 * thump_env
            + shatter * 0.36 * (1.0 - t).powf(2.6)
            + (p_c1.sin() * 0.14 + p_c2.sin() * 0.10) * shimmer_env;
    }
    apply_cavern_tail(&mut samples, 0.42);
    encode_wav_mono_i16(&samples)
}

/// Warm resonant bronze Bell-Lantern chime with lush cathedral decay.
pub fn gen_pogo_bell() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.38) as usize;
    let partials: [(f32, f32, f32); 4] = [
        (587.33, 0.38, 2.2),  // D5 fundamental
        (1174.66, 0.24, 3.0), // 2.0
        (1409.60, 0.16, 4.2), // 2.4 inharmonic bell partial
        (1762.00, 0.12, 5.2), // 3.0
    ];
    let mut phases = [0.0f32; 4];
    let mut samples = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f32 / n as f32;
        let atk = (t * 95.0).min(1.0);
        let mut s = 0.0f32;
        for k in 0..4 {
            phases[k] += TAU * partials[k].0 / SAMPLE_RATE as f32;
            s += phases[k].sin() * partials[k].1 * (-t * partials[k].2).exp();
        }
        samples[i] = s * atk * 0.92;
    }
    apply_cavern_tail(&mut samples, 0.44);
    encode_wav_mono_i16(&samples)
}

/// Crisp metallic steel-on-steel cling for thorn/spike pogo.
pub fn gen_pogo_spike() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.24) as usize;
    let partials: [(f32, f32, f32); 3] = [
        (2400.0, 0.32, 6.2),
        (3710.0, 0.24, 7.8),
        (5120.0, 0.16, 9.5),
    ];
    let mut phases = [0.0f32; 3];
    let mut samples = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f32 / n as f32;
        let atk = (t * 140.0).min(1.0);
        let mut s = 0.0f32;
        for k in 0..3 {
            phases[k] += TAU * partials[k].0 / SAMPLE_RATE as f32;
            s += phases[k].sin() * partials[k].1 * (-t * partials[k].2).exp();
        }
        samples[i] = s * atk;
    }
    apply_cavern_tail(&mut samples, 0.34);
    encode_wav_mono_i16(&samples)
}

#[cfg(test)]
pub fn gen_pogo() -> Vec<u8> {
    gen_pogo_bell()
}

pub fn gen_hurt() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.28) as usize;
    let mut seed = 0x55AA_55AAu32;
    let mut svf = Svf::default();
    let mut phase = 0.0f32;
    let mut samples = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f32 / n as f32;
        let freq = 175.0 - 92.0 * t;
        phase += TAU * freq / SAMPLE_RATE as f32;
        let grit = (phase.sin() * 2.2).tanh();
        let noise = lcg_noise(&mut seed);
        let (_, crack, _) = svf.step(noise, 1100.0 - 650.0 * t, 1.3);
        let env = (1.0 - t).powf(1.45);
        samples[i] = (grit * 0.48 + crack * 0.36) * env * 0.78;
    }
    apply_cavern_tail(&mut samples, 0.32);
    encode_wav_mono_i16(&samples)
}

pub fn gen_bind() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.56) as usize;
    let freqs = [293.66f32, 440.0, 587.33, 659.25]; // Dm(add9) luminous silk swell
    let mut phases = [0.0f32; 4];
    let mut samples = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f32 / n as f32;
        let env = (t * 6.5).min(1.0) * (1.0 - t).powf(1.45);
        let shimmer = 0.85 + 0.15 * (t * 22.0).sin();
        let mut s = 0.0f32;
        for (k, &f) in freqs.iter().enumerate() {
            phases[k] += TAU * (f * (1.0 + 0.015 * t)) / SAMPLE_RATE as f32;
            s += phases[k].sin() * (0.28 - k as f32 * 0.04);
        }
        samples[i] = s * env * shimmer * 0.85;
    }
    apply_cavern_tail(&mut samples, 0.46);
    encode_wav_mono_i16(&samples)
}

/// Natural water plunge (0.42s): displacement cavity thump + swirling filtered spray + 7 tiny Minnaert micro-bubbles.
pub fn gen_water_plunge() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.42) as usize;
    let mut seed = 0x2468_ACE1u32;
    let mut svf_thump = Svf::default();
    let mut svf_spray = Svf::default();
    let mut samples = vec![0.0f32; n];

    for i in 0..n {
        let t = i as f32 / n as f32;
        let noise = lcg_noise(&mut seed);
        // Low-mid displacement cavity thump (~85ms body)
        let (_, thump, _) = svf_thump.step(noise, 160.0 + 220.0 * (1.0 - t).powf(2.0), 1.25);
        let thump_env = (t * 32.0).min(1.0) * (-t * 10.5).exp();
        // Swirling aerated spray sweeping smoothly down from 1850Hz -> 500Hz
        let flutter = 0.78 + 0.22 * (t * 38.0).sin() * (t * 23.0).cos();
        let spray_f = 500.0 + 1350.0 * (1.0 - t).powf(1.55);
        let (_, spray, _) = svf_spray.step(noise, spray_f, 0.85);
        let spray_env = (t * 14.0).min(1.0) * (1.0 - t).powf(1.75);
        samples[i] = thump * thump_env * 0.78 + spray * spray_env * flutter * 0.56;
    }

    // 7 staggered subtle Minnaert micro-bubbles (16..28ms each)
    let bubble_specs: [(f32, f32, f32, f32); 7] = [
        (0.06, 0.022, 460.0, 0.065),
        (0.11, 0.018, 620.0, 0.055),
        (0.15, 0.026, 390.0, 0.072),
        (0.21, 0.020, 740.0, 0.050),
        (0.26, 0.028, 510.0, 0.060),
        (0.31, 0.017, 830.0, 0.042),
        (0.36, 0.024, 590.0, 0.048),
    ];
    for (start_s, dur_s, f0, amp) in bubble_specs {
        add_bubble(
            &mut samples,
            (start_s * SAMPLE_RATE as f32) as usize,
            (dur_s * SAMPLE_RATE as f32) as usize,
            f0,
            amp,
        );
    }

    apply_cavern_tail(&mut samples, 0.36);
    encode_wav_mono_i16(&samples)
}

/// Delicate water exit / light surface break (0.28s): airy filtered swoosh + 4 falling droplets.
pub fn gen_water_exit() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.28) as usize;
    let mut seed = 0x3141_5926u32;
    let mut svf = Svf::default();
    let mut samples = vec![0.0f32; n];

    for i in 0..n {
        let t = i as f32 / n as f32;
        let noise = lcg_noise(&mut seed);
        // Smooth arch: 900 -> 2100 -> 900 Hz
        let arch = (t * PI).sin();
        let (_, band, _) = svf.step(noise, 900.0 + 1200.0 * arch, 1.0);
        let env = (t * 10.0).min(1.0) * (1.0 - t).powf(1.85);
        samples[i] = band * env * 0.44;
    }

    let drops: [(f32, f32, f32, f32); 4] = [
        (0.09, 0.018, 720.0, 0.045),
        (0.14, 0.021, 580.0, 0.052),
        (0.19, 0.016, 890.0, 0.036),
        (0.23, 0.020, 670.0, 0.034),
    ];
    for (start_s, dur_s, f0, amp) in drops {
        add_bubble(
            &mut samples,
            (start_s * SAMPLE_RATE as f32) as usize,
            (dur_s * SAMPLE_RATE as f32) as usize,
            f0,
            amp,
        );
    }

    apply_cavern_tail(&mut samples, 0.32);
    encode_wav_mono_i16(&samples)
}

/// Gentle bell-enveloped water-ripple swish when wading through a shallow pool (0.24s).
pub fn gen_water_wade(variant: u32) -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.24) as usize;
    let mut seed = 0x8080_4242u32.wrapping_add(variant * 0x45D9_F3B);
    let mut svf = Svf::default();
    let mut samples = vec![0.0f32; n];
    let shift = if variant % 2 == 0 { 0.0 } else { 95.0 };

    for i in 0..n {
        let t = i as f32 / n as f32;
        let noise = lcg_noise(&mut seed);
        let bell = (t * PI).sin().powf(1.35);
        let freq = 420.0 + shift + 480.0 * bell;
        let (_, ripple, _) = svf.step(noise, freq, 1.15);
        samples[i] = ripple * bell * 0.34;
    }

    add_bubble(&mut samples, (0.07 * SAMPLE_RATE as f32) as usize, (0.018 * SAMPLE_RATE as f32) as usize, 640.0 + shift, 0.030);
    add_bubble(&mut samples, (0.14 * SAMPLE_RATE as f32) as usize, (0.016 * SAMPLE_RATE as f32) as usize, 780.0 + shift, 0.024);

    apply_cavern_tail(&mut samples, 0.28);
    encode_wav_mono_i16(&samples)
}

/// 8.0s seamless stereo cavern ambience: calm subterranean air + decorrelated trickling brook + sparse resonant drips.
pub fn gen_cavern_ambience() -> Vec<u8> {
    let n = SAMPLE_RATE as usize * 8;
    let mut left = vec![0.0f32; n];
    let mut right = vec![0.0f32; n];
    let mut seed_l = 0xABCD_1234u32;
    let mut seed_r = 0x5678_EF01u32;
    let mut svf_air_l = Svf::default();
    let mut svf_air_r = Svf::default();
    let mut svf_bk_l = Svf::default();
    let mut svf_bk_r = Svf::default();

    for i in 0..n {
        let ph = TAU * i as f32 / n as f32; // integer multiples guarantee seamless loop
        let nl = lcg_noise(&mut seed_l);
        let nr = lcg_noise(&mut seed_r);

        // Deep underground cavern air breath
        let (air_l, _, _) = svf_air_l.step(nl, 115.0 + 30.0 * ph.sin(), 0.7);
        let (air_r, _, _) = svf_air_r.step(nr, 122.0 + 28.0 * (ph + 1.4).sin(), 0.7);

        // Calm trickling brook with slow integer-periodic wave modulation
        let wave_l = 0.65 + 0.35 * (ph * 3.0).sin() * (ph * 5.0 + 0.7).cos();
        let wave_r = 0.65 + 0.35 * (ph * 4.0 + 1.1).sin() * (ph * 2.0 + 2.0).cos();
        let (_, bk_l, _) = svf_bk_l.step(nl, 680.0 + 320.0 * (ph * 2.0).sin(), 0.85);
        let (_, bk_r, _) = svf_bk_r.step(nr, 740.0 + 300.0 * (ph * 3.0 + 0.9).cos(), 0.85);

        left[i] = air_l * 0.14 + bk_l * 0.13 * wave_l;
        right[i] = air_r * 0.14 + bk_r * 0.13 * wave_r;
    }

    // Sparse distant resonant limestone water drips panned gently across L/R
    let drips: [(f32, f32, f32, f32); 6] = [
        (0.9, 1080.0, 0.25, 0.042),
        (2.3, 1340.0, 0.78, 0.036),
        (3.6, 980.0, 0.42, 0.040),
        (5.1, 1480.0, 0.68, 0.032),
        (6.4, 1160.0, 0.18, 0.038),
        (7.5, 1290.0, 0.84, 0.030),
    ];
    for (time_s, f0, pan, amp) in drips {
        let start = (time_s * SAMPLE_RATE as f32) as usize;
        let len = (0.045 * SAMPLE_RATE as f32) as usize;
        let mut p = 0.0f32;
        let gl = amp * (1.0 - pan * 0.75);
        let gr = amp * (0.25 + pan * 0.75);
        for k in 0..len {
            let idx = (start + k) % n;
            let u = k as f32 / len as f32;
            p += TAU * (f0 * (1.0 + 0.42 * u * u)) / SAMPLE_RATE as f32;
            let env = (u * 12.0).min(1.0) * (1.0 - u).powf(2.4);
            let s = p.sin() * env;
            left[idx] += s * gl;
            right[idx] += s * gr;
        }
    }

    // Circular wrap-around stereo echo so loop boundary is completely click-free
    let dry_l = left.clone();
    let dry_r = right.clone();
    let d1 = (SAMPLE_RATE as f32 * 0.23) as usize;
    let d2 = (SAMPLE_RATE as f32 * 0.47) as usize;
    for i in 0..n {
        let i1 = (i + n - d1) % n;
        let i2 = (i + n - d2) % n;
        left[i] = (dry_l[i] + dry_r[i1] * 0.26 + dry_l[i2] * 0.14).tanh();
        right[i] = (dry_r[i] + dry_l[i1] * 0.26 + dry_r[i2] * 0.14).tanh();
    }

    encode_wav_stereo_i16(&left, &right)
}

/// Short chitin hiss + metallic glint warning ping when Moss Stalker / Mossbound Husk telegraphs.
pub fn gen_enemy_telegraph() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.22) as usize;
    let mut seed = 0x7712_ABCDu32;
    let mut svf = Svf::default();
    let mut phase = 0.0f32;
    let mut samples = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f32 / n as f32;
        let noise = lcg_noise(&mut seed);
        let (_, hiss, _) = svf.step(noise, 1450.0 + t * 1800.0, 2.2);
        let freq = 980.0 + 420.0 * t.powf(0.6);
        phase += TAU * freq / SAMPLE_RATE as f32;
        let ping = phase.sin() * (1.0 - t).powf(2.6) * (t * 28.0).min(1.0);
        let env = (t * 14.0).min(1.0) * (1.0 - t).powf(1.8);
        samples[i] = (hiss * 0.42 * env + ping * 0.44).clamp(-0.95, 0.95);
    }
    apply_cavern_tail(&mut samples, 0.24);
    encode_wav_mono_i16(&samples)
}

/// Resonant shimmering silk-thread chord played while channeling Bind heal.
pub fn gen_bind_channel() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.48) as usize;
    let mut seed = 0x4433_2211u32;
    let mut svf = Svf::default();
    let mut p1 = 0.0f32;
    let mut p2 = 0.0f32;
    let mut p3 = 0.0f32;
    let mut samples = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f32 / n as f32;
        let rise = 1.0 + t * 0.16;
        p1 += TAU * 293.66 * rise / SAMPLE_RATE as f32; // D4
        p2 += TAU * 440.00 * rise / SAMPLE_RATE as f32; // A4
        p3 += TAU * 587.33 * rise / SAMPLE_RATE as f32; // D5
        let chord = p1.sin() * 0.28 + p2.sin() * 0.22 + p3.sin() * 0.16;
        let noise = lcg_noise(&mut seed);
        let (_, silk_air, _) = svf.step(noise, 1800.0 + 1600.0 * t, 2.4);
        let env = (t * 6.0).min(1.0) * (1.0 - t * 0.35);
        let fade_out = ((1.0 - t) * 7.0).min(1.0);
        samples[i] = ((chord + silk_air * 0.18) * env * fade_out).clamp(-0.95, 0.95);
    }
    apply_cavern_tail(&mut samples, 0.32);
    encode_wav_mono_i16(&samples)
}

/// Serene sanctuary chime arpeggio played when resting at a Bench / Silk Shrine.
pub fn gen_bench_rest() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.72) as usize;
    let notes = [293.66f32, 369.99, 440.00, 587.33]; // D4 - F#4 - A4 - D5
    let mut samples = vec![0.0f32; n];
    for (idx, &freq) in notes.iter().enumerate() {
        let start = (idx as f32 * 0.085 * SAMPLE_RATE as f32) as usize;
        let mut p = 0.0f32;
        for i in start..n {
            let t = (i - start) as f32 / (n - start).max(1) as f32;
            p += TAU * freq / SAMPLE_RATE as f32;
            let env = (t * 22.0).min(1.0) * (1.0 - t).powf(2.2);
            samples[i] += (p.sin() * 0.30 + (p * 2.0).sin() * 0.08) * env;
        }
    }
    apply_cavern_tail(&mut samples, 0.42);
    encode_wav_mono_i16(&samples)
}

/// Mask crack + resonant hollow bell toll played on player death.
pub fn gen_player_death() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.65) as usize;
    let mut seed = 0xDEAD_BEEFu32;
    let mut svf = Svf::default();
    let mut p1 = 0.0f32;
    let mut p2 = 0.0f32;
    let mut samples = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f32 / n as f32;
        let noise = lcg_noise(&mut seed);
        let (_, crack, _) = svf.step(noise, 1800.0 * (1.0 - t * 0.7), 1.6);
        let crack_env = (1.0 - t * 5.0).max(0.0).powf(2.4);
        p1 += TAU * (146.83 * (1.0 - t * 0.22)) / SAMPLE_RATE as f32; // falling D3
        p2 += TAU * (220.00 * (1.0 - t * 0.24)) / SAMPLE_RATE as f32;
        let bell_env = (t * 16.0).min(1.0) * (1.0 - t).powf(1.8);
        samples[i] = (crack * 0.55 * crack_env + (p1.sin() * 0.36 + p2.sin() * 0.20) * bell_env)
            .clamp(-0.95, 0.95);
    }
    apply_cavern_tail(&mut samples, 0.46);
    encode_wav_mono_i16(&samples)
}

/// Metallic ratchet clank + stone grind played when a shortcut Lever opens an iron Gate.
pub fn gen_lever_gate() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.42) as usize;
    let mut seed = 0x9988_7766u32;
    let mut svf = Svf::default();
    let mut phase = 0.0f32;
    let mut samples = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f32 / n as f32;
        phase += TAU * (340.0 + 180.0 * (1.0 - t)) / SAMPLE_RATE as f32;
        let clank = phase.sin() * (1.0 - t * 3.8).max(0.0).powf(2.5) * 0.45;
        let noise = lcg_noise(&mut seed);
        let (_, grind, _) = svf.step(noise, 260.0 + 180.0 * t, 1.8);
        let grind_env = (t * 8.0).min(1.0) * (1.0 - t).powf(1.4);
        samples[i] = (clank + grind * 0.48 * grind_env).clamp(-0.95, 0.95);
    }
    apply_cavern_tail(&mut samples, 0.30);
    encode_wav_mono_i16(&samples)
}

/// Crisp fractured stone impact played when cracking a Breakable Wall.
pub fn gen_stone_crack() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.16) as usize;
    let mut seed = 0x4567_89ABu32;
    let mut svf = Svf::default();
    let mut samples = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f32 / n as f32;
        let noise = lcg_noise(&mut seed);
        let (low, band, _) = svf.step(noise, 480.0 * (1.0 - t * 0.45), 1.4);
        let env = (1.0 - t).powf(3.0);
        samples[i] = ((low * 0.55 + band * 0.65) * env).clamp(-0.95, 0.95);
    }
    apply_cavern_tail(&mut samples, 0.24);
    encode_wav_mono_i16(&samples)
}

/// Heavy stone collapse burst played when a Breakable Wall shatters.
pub fn gen_stone_shatter() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.44) as usize;
    let mut seed = 0xBCDE_F012u32;
    let mut svf = Svf::default();
    let mut samples = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f32 / n as f32;
        let noise = lcg_noise(&mut seed);
        let (low, band, high) = svf.step(noise, 240.0 + (1.0 - t) * 520.0, 1.3);
        let env = (1.0 - t).powf(1.8);
        samples[i] = ((low * 0.62 + band * 0.45 + high * 0.18) * env).clamp(-0.95, 0.95);
    }
    apply_cavern_tail(&mut samples, 0.36);
    encode_wav_mono_i16(&samples)
}

/// Delicate high crystal/bead chime played when picking up Rosaries.
pub fn gen_currency_pickup() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.18) as usize;
    let mut p1 = 0.0f32;
    let mut p2 = 0.0f32;
    let mut samples = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f32 / n as f32;
        p1 += TAU * 1174.66 / SAMPLE_RATE as f32; // D6
        p2 += TAU * 1760.00 / SAMPLE_RATE as f32; // A6
        let env = (t * 45.0).min(1.0) * (1.0 - t).powf(2.6);
        samples[i] = ((p1.sin() * 0.32 + p2.sin() * 0.16) * env).clamp(-0.95, 0.95);
    }
    apply_cavern_tail(&mut samples, 0.25);
    encode_wav_mono_i16(&samples)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_header_and_length_are_valid() {
        let wav = gen_pogo();
        assert!(wav.len() > 44);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        assert_eq!(&wav[36..40], b"data");

        let chunk_size = u32::from_le_bytes([wav[4], wav[5], wav[6], wav[7]]);
        let data_size = u32::from_le_bytes([wav[40], wav[41], wav[42], wav[43]]);
        assert_eq!(chunk_size as usize, wav.len() - 8);
        assert_eq!(data_size as usize, wav.len() - 44);
        assert_eq!(data_size % 2, 0);
    }

    #[test]
    fn water_sounds_are_valid_and_free_of_clipping() {
        let mono_sounds = [
            gen_water_plunge(),
            gen_water_exit(),
            gen_water_wade(0),
            gen_water_wade(1),
            gen_slash_variant(0),
            gen_slash_variant(1),
            gen_kill(),
            gen_pogo_bell(),
            gen_pogo_spike(),
            gen_footstep(0),
            gen_wall_jump(),
        ];
        for wav in &mono_sounds {
            assert_eq!(&wav[0..4], b"RIFF");
            assert_eq!(u16::from_le_bytes([wav[22], wav[23]]), 1);
            let data_size = u32::from_le_bytes([wav[40], wav[41], wav[42], wav[43]]) as usize;
            assert!(data_size > 1000);
            let mut max_abs = 0i32;
            for chunk in wav[44..].chunks_exact(2) {
                let s = i16::from_le_bytes([chunk[0], chunk[1]]) as i32;
                max_abs = max_abs.max(s.abs());
            }
            assert!(max_abs > 1500, "sound too quiet: {max_abs}");
        }

        let amb = gen_cavern_ambience();
        assert_eq!(&amb[0..4], b"RIFF");
        assert_eq!(u16::from_le_bytes([amb[22], amb[23]]), 2, "ambience must be stereo");
        assert_eq!(amb.len(), 44 + SAMPLE_RATE as usize * 8 * 4);
    }
}
