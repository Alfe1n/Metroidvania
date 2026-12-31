use std::f32::consts::TAU;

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
    out.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());

    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let q = (clamped * 32767.0) as i16;
        out.extend_from_slice(&q.to_le_bytes());
    }
    out
}

fn lcg_noise(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    ((*seed >> 8) as f32 / (1u32 << 24) as f32) * 2.0 - 1.0
}

pub fn gen_jump() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.11) as usize;
    let mut phase = 0.0f32;
    let mut samples = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / n as f32;
        let freq = 220.0 + 380.0 * t.powf(0.7);
        phase += TAU * freq / SAMPLE_RATE as f32;
        let env = (1.0 - t).powf(1.5);
        samples.push(phase.sin() * env * 0.55);
    }
    encode_wav_mono_i16(&samples)
}

pub fn gen_land() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.075) as usize;
    let mut seed = 0x1234_5678u32;
    let mut lp = 0.0f32;
    let mut samples = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / n as f32;
        let noise = lcg_noise(&mut seed);
        lp += (noise - lp) * 0.18;
        let env = (1.0 - t).powf(2.4);
        samples.push(lp * env * 0.75);
    }
    encode_wav_mono_i16(&samples)
}

pub fn gen_dash() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.15) as usize;
    let mut seed = 0xDEAD_BEEFu32;
    let mut lp = 0.0f32;
    let mut phase = 0.0f32;
    let mut samples = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / n as f32;
        let noise = lcg_noise(&mut seed);
        let cutoff = 0.12 + 0.38 * (1.0 - t);
        lp += (noise - lp) * cutoff;
        let freq = 240.0 * (1.0 - t * 0.65);
        phase += TAU * freq / SAMPLE_RATE as f32;
        let env = (t * 8.0).min(1.0) * (1.0 - t).powf(1.4);
        samples.push((lp * 0.65 + phase.sin() * 0.25) * env);
    }
    encode_wav_mono_i16(&samples)
}

pub fn gen_slash() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.10) as usize;
    let mut seed = 0xCAFE_BABEu32;
    let mut hp_prev = 0.0f32;
    let mut phase = 0.0f32;
    let mut samples = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / n as f32;
        let noise = lcg_noise(&mut seed);
        let hp = noise - hp_prev;
        hp_prev = noise * 0.65;
        let freq = 900.0 - 550.0 * t;
        phase += TAU * freq / SAMPLE_RATE as f32;
        let env = (t * 14.0).min(1.0) * (1.0 - t).powf(1.6);
        samples.push((hp * 0.48 + phase.sin() * 0.25) * env);
    }
    encode_wav_mono_i16(&samples)
}

pub fn gen_hit() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.12) as usize;
    let mut seed = 0x9988_7766u32;
    let mut phase = 0.0f32;
    let mut samples = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / n as f32;
        let freq = 260.0 - 150.0 * t.powf(0.5);
        phase += TAU * freq / SAMPLE_RATE as f32;
        let thump = (phase.sin() * 1.6).clamp(-1.0, 1.0);
        let crack = lcg_noise(&mut seed) * (1.0 - t).powf(4.0);
        let env = (1.0 - t).powf(1.7);
        samples.push((thump * 0.6 + crack * 0.5) * env);
    }
    encode_wav_mono_i16(&samples)
}

pub fn gen_pogo() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.14) as usize;
    let mut phase1 = 0.0f32;
    let mut phase2 = 0.0f32;
    let mut samples = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / n as f32;
        let f1 = 760.0 + 380.0 * (1.0 - t);
        let f2 = f1 * 1.5;
        phase1 += TAU * f1 / SAMPLE_RATE as f32;
        phase2 += TAU * f2 / SAMPLE_RATE as f32;
        let env = (1.0 - t).powf(2.0);
        samples.push((phase1.sin() * 0.5 + phase2.sin() * 0.3) * env);
    }
    encode_wav_mono_i16(&samples)
}

pub fn gen_hurt() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.22) as usize;
    let mut seed = 0x55AA_55AAu32;
    let mut phase = 0.0f32;
    let mut samples = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / n as f32;
        let freq = 180.0 - 95.0 * t;
        phase += TAU * freq / SAMPLE_RATE as f32;
        let buzz = if phase.sin() >= 0.0 { 0.5 } else { -0.5 };
        let noise = lcg_noise(&mut seed) * 0.35;
        let env = (1.0 - t).powf(1.3);
        samples.push((buzz + noise) * env * 0.65);
    }
    encode_wav_mono_i16(&samples)
}

pub fn gen_bind() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.42) as usize;
    let mut p1 = 0.0f32;
    let mut p2 = 0.0f32;
    let mut p3 = 0.0f32;
    let mut samples = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / n as f32;
        let f1 = 440.0 + 180.0 * t.powf(0.8);
        let f2 = f1 * 1.5;
        let f3 = f1 * 2.0;
        p1 += TAU * f1 / SAMPLE_RATE as f32;
        p2 += TAU * f2 / SAMPLE_RATE as f32;
        p3 += TAU * f3 / SAMPLE_RATE as f32;
        let env = (t * 9.0).min(1.0) * (1.0 - t).powf(1.6);
        let shimmer = 0.8 + 0.2 * (t * 28.0).sin();
        samples.push((p1.sin() * 0.45 + p2.sin() * 0.30 + p3.sin() * 0.18) * env * shimmer * 0.72);
    }
    encode_wav_mono_i16(&samples)
}

pub fn gen_splash() -> Vec<u8> {
    let n = (SAMPLE_RATE as f32 * 0.20) as usize;
    let mut seed = 0x2468_ACE1u32;
    let mut lp = 0.0f32;
    let mut bubble = 0.0f32;
    let mut samples = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / n as f32;
        let noise = lcg_noise(&mut seed);
        let cutoff = 0.09 + 0.32 * (1.0 - t);
        lp += (noise - lp) * cutoff;
        let bf = 340.0 + 480.0 * t.powf(0.65);
        bubble += TAU * bf / SAMPLE_RATE as f32;
        let b_env = (t * 14.0).min(1.0) * (1.0 - t).powf(2.0);
        let n_env = (1.0 - t).powf(1.8);
        samples.push((lp * 0.55 * n_env + bubble.sin() * 0.24 * b_env).clamp(-1.0, 1.0));
    }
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
}
