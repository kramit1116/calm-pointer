//! The two soft notes of switching on (rising) and off (falling), made here: no sound files.

const RATE: u32 = 22_050;
const NOTE: f64 = 0.13;
const TAIL: f64 = 0.16;

/// A whole WAV file, 16-bit mono.
pub fn chime(on: bool) -> Vec<u8> {
    // A fourth apart: E5 and A5.
    let notes = if on { [659.26, 880.0] } else { [880.0, 659.26] };
    let length = ((2.0 * NOTE + TAIL) * f64::from(RATE)) as usize;
    let mut samples = vec![0.0f64; length];
    for (n, hz) in notes.into_iter().enumerate() {
        let start = (n as f64 * NOTE * f64::from(RATE)) as usize;
        for (i, sample) in samples.iter_mut().enumerate().skip(start) {
            let t = (i - start) as f64 / f64::from(RATE);
            // A soft strike: 12 ms to rise, then dying away.
            let shape = (t / 0.012).min(1.0) * (-t / 0.075).exp();
            let wave = std::f64::consts::TAU * hz * t;
            *sample += shape * 0.22 * (wave.sin() + 0.12 * (2.0 * wave).sin());
        }
    }
    // Ends at silence, so that nothing clicks.
    let fade = (0.02 * f64::from(RATE)) as usize;
    for (k, sample) in samples.iter_mut().rev().take(fade).enumerate() {
        *sample *= k as f64 / fade as f64;
    }

    let data = (length * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data as usize);
    wav.extend(b"RIFF");
    wav.extend((36 + data).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes()); // plain samples
    wav.extend(1u16.to_le_bytes()); // one channel
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 2).to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(data.to_le_bytes());
    for s in samples {
        wav.extend(((s.clamp(-1.0, 1.0) * 32_767.0) as i16).to_le_bytes());
    }
    wav
}

#[cfg(test)]
mod tests {
    use super::*;

    fn samples(wav: &[u8]) -> Vec<f64> {
        wav[44..].as_chunks::<2>().0.iter().map(|b| f64::from(i16::from_le_bytes(*b)) / 32_768.0).collect()
    }

    /// Times a second the wave crosses upwards, between two moments.
    fn pitch(s: &[f64], from: f64, to: f64) -> f64 {
        let part = &s[(from * f64::from(RATE)) as usize..(to * f64::from(RATE)) as usize];
        part.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f64 / (to - from)
    }

    #[test]
    fn on_rises_off_falls_and_neither_is_loud_or_clicks() {
        for on in [true, false] {
            let s = samples(&chime(on));
            let (first, second) = (pitch(&s, 0.02, 0.12), pitch(&s, 0.15, 0.25));
            assert_eq!(second > first, on, "{first} then {second}");
            let peak = s.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            assert!((0.08..0.4).contains(&peak), "peak {peak}");
            assert!(s[0].abs() < 0.001 && s[s.len() - 1].abs() < 0.001);
            assert!(s.windows(2).all(|w| (w[1] - w[0]).abs() < 0.12), "a jump in the wave");
        }
    }
}
