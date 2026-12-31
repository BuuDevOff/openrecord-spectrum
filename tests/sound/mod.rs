//! Made-up sounds, told the way OpenRecord tells them.
#![allow(dead_code, reason = "each test and example uses its own part")]

use or_spectrum::motion::Heard;

/// A level in decibels as a band is written.
pub fn band(db: f32) -> u16 {
    ((db + 90.0) / 90.0 * 65535.0).clamp(0.0, 65535.0) as u16
}

/// The frequency of the band `n` of `count`, from 20 Hz to 20 kHz.
fn hertz(n: usize, count: usize) -> f32 {
    20.0 * 1000.0_f32.powf((n as f32 + 0.5) / count as f32)
}

/// One tone and nothing else, `loud` dB.
pub fn tone(at: f32, loud: f32, count: usize) -> Heard {
    let bands = (0..count * 2).map(|n| {
        let octaves = (hertz(n % count, count) / at).log2();
        band(loud - octaves * octaves * 180.0)
    });
    let sample = 32767.0 * 10.0_f32.powf(loud / 20.0);
    Heard {
        peak: vec![(sample * 2.0) as u16; 2],
        rms: vec![(sample * 1.414) as u16; 2],
        bands: bands.collect(),
        wave: wave(|t| (t * at * std::f32::consts::TAU).sin() * sample / 32767.0),
    }
}

/// A tone that goes from low to high in `long` seconds.
pub fn sweep(seconds: f32, long: f32, count: usize) -> Heard {
    tone(
        30.0 * 500.0_f32.powf((seconds / long).clamp(0.0, 1.0)),
        -12.0,
        count,
    )
}

/// 384 points over 20 milliseconds.
fn wave(of: impl Fn(f32) -> f32) -> Vec<u16> {
    (0..384)
        .map(|n| (32768.0 + of(n as f32 / 384.0 * 0.02) * 32767.0) as u16)
        .collect()
}

/// Something like music at 120 beats a minute: a drum, a bass, chords on
/// both sides, a melody and cymbals.
pub fn music(seconds: f32, count: usize) -> Heard {
    let beat = (seconds * 2.0).fract() / 2.0;
    let half = (seconds * 4.0).fract() / 4.0;
    let bar = (seconds / 2.0) as usize % 4;
    let kick = -13.0 - beat * 110.0;
    let snare = if (seconds * 2.0) as usize % 2 == 1 {
        -24.0 - beat * 120.0
    } else {
        -90.0
    };
    let hat = -34.0 - half * 160.0;
    let root = [55.0, 43.65, 65.41, 49.0][bar];
    let melody = root * [8.0, 9.0, 12.0, 10.0, 16.0, 12.0, 9.0, 8.0][(seconds * 4.0) as usize % 8];
    let power = |db: f32| 10.0_f32.powf(db / 10.0);
    let hill = |f: f32, at: f32, db: f32, sharp: f32| power(db - (f / at).log2().powi(2) * sharp);
    let bands = (0..count * 2).map(|n| {
        let (side, n) = (n / count, n % count);
        let f = hertz(n, count);
        let mut sum = power(-64.0 - (f / 200.0).log2().max(0.0) * 2.0);
        sum += hill(f, 52.0, kick, 26.0) + hill(f, 3000.0, kick - 26.0, 4.0);
        sum += hill(f, 190.0, snare, 30.0) + hill(f, 2400.0, snare - 2.0, 5.0);
        sum += hill(f, 9500.0, hat, 7.0);
        for harmonic in 1..=6 {
            let at = root * harmonic as f32;
            sum += hill(f, at, -20.0 - 5.0 * harmonic as f32, 150.0);
        }
        for (voice, ratio) in [4.0, 5.0, 6.0, 7.5].into_iter().enumerate() {
            // The chords lean to a side, one voice after the other.
            let lean = if (voice + side) % 2 == 0 { 0.0 } else { -9.0 };
            for harmonic in 1..=4 {
                let at = root * ratio * harmonic as f32;
                sum += hill(f, at, -25.0 + lean - 6.0 * harmonic as f32, 200.0);
            }
        }
        for harmonic in 1..=5 {
            let trill = 1.5 * (seconds * 34.0).sin();
            let at = melody * harmonic as f32;
            sum += hill(f, at, -22.0 + trill - 6.0 * harmonic as f32, 260.0);
        }
        // Real sounds are never this even.
        let rough = ((n * 7919 + side * 31) as f32 + (seconds * 23.0).floor() * 13.7).sin() * 2.2;
        band(10.0 * sum.log10() + rough)
    });
    let turn = |hz: f32, t: f32| (std::f32::consts::TAU * hz * (t + seconds)).sin();
    let loud = 0.35 + 0.4 * (-beat * 14.0).exp();
    Heard {
        peak: vec![
            (loud * 1.15 * 65535.0) as u16,
            (loud * 1.02 * 65535.0) as u16,
        ],
        rms: vec![
            (loud * 0.42 * 65535.0) as u16,
            (loud * 0.34 * 65535.0) as u16,
        ],
        bands: bands.collect(),
        wave: wave(|t| {
            let low = turn(root * 2.0, t) * 0.62 + turn(52.0, t) * 0.4 * (-beat * 10.0).exp();
            let high = turn(melody, t) * 0.3 + turn(melody * 3.0, t) * 0.06;
            (low + high) * 0.8
        }),
    }
}
