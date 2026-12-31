use std::f32::consts::TAU;

use super::synth::{encode_wav_stereo_i16, SAMPLE_RATE};

const BPM: f32 = 80.0;
const BEATS_PER_BAR: usize = 4;
const BARS: usize = 8;
const BEAT_SEC: f32 = 60.0 / BPM; // 0.75s
const BAR_SEC: f32 = BEAT_SEC * BEATS_PER_BAR as f32; // 3.0s
const TOTAL_SEC: f32 = BAR_SEC * BARS as f32; // 24.0s

fn midi_to_hz(midi: f32) -> f32 {
    440.0 * 2.0f32.powf((midi - 69.0) / 12.0)
}

/// Generates a seamless 24.0-second stereo Silksong-style *Mossgrotto* orchestral cavern theme
/// in D Dorian / D minor (`Dm9 -> BbMaj7 -> Cadd9 -> Am7 -> Gm9 -> Dm7/F -> Em7b5 -> A7sus4`).
pub fn gen_mossgrotto_bgm() -> Vec<u8> {
    let total_frames = (SAMPLE_RATE as f32 * TOTAL_SEC).round() as usize;
    let bar_frames = (SAMPLE_RATE as f32 * BAR_SEC).round() as usize;
    let beat_frames = (SAMPLE_RATE as f32 * BEAT_SEC).round() as usize;
    let eighth_frames = beat_frames / 2;

    let mut left = vec![0.0f32; total_frames];
    let mut right = vec![0.0f32; total_frames];

    // 8-bar D Dorian / D minor progression (MIDI note numbers: 4 notes per bar for strings & harp)
    let chords: [[f32; 4]; BARS] = [
        [38.0, 50.0, 53.0, 64.0], // Dm9 (D2, D3, F3, E4)
        [34.0, 50.0, 53.0, 57.0], // BbMaj7 (Bb1, D3, F3, A3)
        [36.0, 52.0, 55.0, 62.0], // Cadd9 (C2, E3, G3, D4)
        [33.0, 48.0, 52.0, 55.0], // Am7 (A1, C3, E3, G3)
        [31.0, 50.0, 53.0, 57.0], // Gm9 (G1, D3, F3, A3)
        [41.0, 50.0, 52.0, 57.0], // Dm7/F (F2, D3, E3, A3)
        [40.0, 50.0, 55.0, 58.0], // Em7b5 (E2, D3, G3, Bb3)
        [33.0, 50.0, 52.0, 57.0], // A7sus4 -> resolves seamlessly to Dm9
    ];

    // 1. Warm bowed cello / chamber strings pad with gentle vibrato & wide stereo chorus
    for bar in 0..BARS {
        let chord = chords[bar];
        let start = bar * bar_frames;
        let overlap = (SAMPLE_RATE as f32 * 0.45) as usize;
        let len = bar_frames + overlap;

        for (v_idx, &midi) in chord.iter().enumerate() {
            let base_hz = midi_to_hz(midi);
            let detune_l = 1.0 - 0.0022 * (v_idx as f32 + 1.0);
            let detune_r = 1.0 + 0.0022 * (v_idx as f32 + 1.0);
            let gain = if v_idx == 0 { 0.14 } else { 0.072 };
            let mut ph_l = (bar as f32 * 1.13 + v_idx as f32 * 0.7) % TAU;
            let mut ph_r = (bar as f32 * 0.79 + v_idx as f32 * 1.3) % TAU;

            for k in 0..len {
                let idx = (start + k) % total_frames;
                let u = k as f32 / len as f32;
                let atk = (u * 5.2).min(1.0);
                let rel = ((1.0 - u) * 3.8).min(1.0);
                let env = (atk * rel).powf(0.9);
                let vib = 1.0 + 0.0032 * (TAU * 4.4 * (k as f32 / SAMPLE_RATE as f32)).sin();

                ph_l += TAU * base_hz * detune_l * vib / SAMPLE_RATE as f32;
                ph_r += TAU * base_hz * detune_r * vib / SAMPLE_RATE as f32;

                // Soft bowed harmonic blend (fundamental + gentle 2nd & 3rd)
                let sl = (ph_l.sin() + (ph_l * 2.0).sin() * 0.28 + (ph_l * 3.0).sin() * 0.09) * gain * env;
                let sr = (ph_r.sin() + (ph_r * 2.0).sin() * 0.28 + (ph_r * 3.0).sin() * 0.09) * gain * env;
                left[idx] += sl;
                right[idx] += sr;
            }
        }
    }

    // 2. Silken acoustic harp arpeggios (gentle L/R stereo spread on 8th notes)
    let arp_pattern: [usize; 8] = [0, 1, 2, 3, 2, 1, 3, 2];
    for bar in 0..BARS {
        let chord = chords[bar];
        for (step, &chord_idx) in arp_pattern.iter().enumerate() {
            let midi = chord[chord_idx] + 12.0; // shimmer one octave above pad
            let freq = midi_to_hz(midi);
            let start = bar * bar_frames + step * eighth_frames;
            let dur = (SAMPLE_RATE as f32 * 1.15) as usize;
            let pan = if step % 2 == 0 { 0.30 } else { 0.70 };
            let gl = (1.0 - pan * 0.65) * 0.095;
            let gr = (0.35 + pan * 0.65) * 0.095;
            let mut ph = 0.0f32;

            for k in 0..dur {
                let idx = (start + k) % total_frames;
                let t = k as f32 / SAMPLE_RATE as f32;
                ph += TAU * freq / SAMPLE_RATE as f32;
                let env = (t * 90.0).min(1.0) * (-t * 3.1).exp();
                let tone = ph.sin()
                    + (ph * 2.0).sin() * 0.36 * (-t * 5.2).exp()
                    + (ph * 3.0).sin() * 0.14 * (-t * 8.0).exp();
                left[idx] += tone * env * gl;
                right[idx] += tone * env * gr;
            }
        }
    }

    // 3. Haunting solo violin / cavern flute melody in D Dorian (start_beat, dur_beats, midi)
    let melody: &[(f32, f32, f32)] = &[
        (0.0, 2.0, 74.0),  // D5
        (2.0, 1.0, 76.0),  // E5
        (3.0, 1.0, 77.0),  // F5
        (4.0, 2.5, 76.0),  // E5
        (6.5, 1.5, 74.0),  // D5
        (8.0, 2.0, 72.0),  // C5
        (10.0, 1.0, 74.0), // D5
        (11.0, 1.0, 76.0), // E5
        (12.0, 3.0, 69.0), // A4
        // breath rest on beat 15
        (16.0, 1.5, 74.0), // D5
        (17.5, 0.5, 77.0), // F5
        (18.0, 2.0, 79.0), // G5
        (20.0, 1.5, 77.0), // F5
        (21.5, 0.5, 76.0), // E5
        (22.0, 2.0, 74.0), // D5
        (24.0, 2.0, 72.0), // C5
        (26.0, 2.0, 70.0), // Bb4
        (28.0, 3.0, 69.0), // A4
    ];

    for &(start_b, dur_b, midi) in melody {
        let start = (start_b * BEAT_SEC * SAMPLE_RATE as f32) as usize;
        let len = (dur_b * BEAT_SEC * SAMPLE_RATE as f32) as usize;
        let freq = midi_to_hz(midi);
        let mut ph = 0.0f32;
        for k in 0..len {
            let idx = (start + k) % total_frames;
            let t = k as f32 / SAMPLE_RATE as f32;
            let u = k as f32 / len as f32;
            let atk = (t * 8.5).min(1.0);
            let rel = ((1.0 - u) * 5.2).min(1.0);
            let swell = 0.86 + 0.14 * (u * std::f32::consts::PI).sin();
            let vib_amp = (t * 2.2).min(1.0) * 0.0045;
            let vib = 1.0 + vib_amp * (TAU * 5.2 * t).sin();
            ph += TAU * freq * vib / SAMPLE_RATE as f32;
            let voice = (ph.sin() * 0.72
                + (ph * 2.0).sin() * 0.20
                + (ph * 3.0).sin() * 0.08)
                * atk
                * rel
                * swell
                * 0.115;
            left[idx] += voice * 0.96;
            right[idx] += voice * 1.04;
        }
    }

    // 4. Delicate crystalline Bell-Lantern celesta accents on bar downbeats
    let celesta_notes: &[(f32, f32)] = &[
        (0.0, 86.0),  // D6
        (4.0, 81.0),  // A5
        (8.0, 84.0),  // C6
        (16.0, 82.0), // Bb5
        (20.0, 86.0), // D6
        (28.0, 81.0), // A5
    ];
    for &(start_b, midi) in celesta_notes {
        let start = (start_b * BEAT_SEC * SAMPLE_RATE as f32) as usize;
        let len = (SAMPLE_RATE as f32 * 1.65) as usize;
        let freq = midi_to_hz(midi);
        let mut p1 = 0.0f32;
        let mut p2 = 0.0f32;
        for k in 0..len {
            let idx = (start + k) % total_frames;
            let t = k as f32 / SAMPLE_RATE as f32;
            p1 += TAU * freq / SAMPLE_RATE as f32;
            p2 += TAU * (freq * 2.0) / SAMPLE_RATE as f32;
            let env = (t * 110.0).min(1.0) * (-t * 2.6).exp();
            let s = (p1.sin() * 0.8 + p2.sin() * 0.25) * env * 0.068;
            left[idx] += s * 0.72;
            right[idx] += s * 0.94;
        }
    }

    // 5. Wrap-around stereo cathedral reverb (zero seam at loop point!)
    let dry_l = left.clone();
    let dry_r = right.clone();
    let taps_l: [(usize, f32); 4] = [
        ((SAMPLE_RATE as f32 * 0.143) as usize, 0.26),
        ((SAMPLE_RATE as f32 * 0.291) as usize, 0.19),
        ((SAMPLE_RATE as f32 * 0.467) as usize, 0.13),
        ((SAMPLE_RATE as f32 * 0.683) as usize, 0.09),
    ];
    let taps_r: [(usize, f32); 4] = [
        ((SAMPLE_RATE as f32 * 0.179) as usize, 0.26),
        ((SAMPLE_RATE as f32 * 0.337) as usize, 0.19),
        ((SAMPLE_RATE as f32 * 0.521) as usize, 0.13),
        ((SAMPLE_RATE as f32 * 0.733) as usize, 0.09),
    ];
    let mut lp_l = 0.0f32;
    let mut lp_r = 0.0f32;
    for i in 0..total_frames {
        let mut wl = 0.0f32;
        let mut wr = 0.0f32;
        for &(d, g) in &taps_l {
            let j = (i + total_frames - d) % total_frames;
            wl += dry_r[j] * g;
        }
        for &(d, g) in &taps_r {
            let j = (i + total_frames - d) % total_frames;
            wr += dry_l[j] * g;
        }
        lp_l += (wl - lp_l) * 0.22;
        lp_r += (wr - lp_r) * 0.22;
        // Soft-knee limiter keeps orchestral peaks warm and unclipped
        left[i] = ((dry_l[i] + lp_l) * 1.15).tanh();
        right[i] = ((dry_r[i] + lp_r) * 1.15).tanh();
    }

    encode_wav_stereo_i16(&left, &right)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mossgrotto_bgm_is_valid_stereo_seamless_loop() {
        let wav = gen_mossgrotto_bgm();
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(u16::from_le_bytes([wav[22], wav[23]]), 2, "BGM must be stereo");

        let expected_frames = (SAMPLE_RATE as f32 * TOTAL_SEC).round() as usize;
        assert_eq!(wav.len(), 44 + expected_frames * 4);

        let mut sum_sq = 0.0f64;
        let mut count = 0usize;
        for chunk in wav[44..].chunks_exact(2) {
            let s = i16::from_le_bytes([chunk[0], chunk[1]]) as f64 / 32767.0;
            sum_sq += s * s;
            count += 1;
        }
        let rms = (sum_sq / count as f64).sqrt();
        assert!(
            (0.03..=0.45).contains(&rms),
            "expected healthy orchestral RMS in 0.03..=0.45, got {rms:.4}"
        );

        let first_l = i16::from_le_bytes([wav[44], wav[45]]) as f32 / 32767.0;
        let last_off = wav.len() - 4;
        let last_l = i16::from_le_bytes([wav[last_off], wav[last_off + 1]]) as f32 / 32767.0;
        assert!(
            (last_l - first_l).abs() < 0.08,
            "BGM loop seam click detected: first={first_l:.4}, last={last_l:.4}"
        );
    }
}
