//! What is told of the sound, made into levels that move smoothly.

use crate::settings::{Settings, Sides, Style};

/// The numbers of `Event::Spectrum`, kept until the next: `u16` as the kit
/// documents them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Heard {
    pub peak: Vec<u16>,
    pub rms: Vec<u16>,
    pub bands: Vec<u16>,
    pub wave: Vec<u16>,
}

/// The decibels a band of 0 stands for.
const LOWEST_DB: f32 = -90.0;
/// A sudden bass is so many decibels over what it was lately.
const BEAT_DB: f32 = 5.0;
/// Under this the bass is no beat, in decibels.
const BEAT_FLOOR_DB: f32 = -60.0;

/// The levels of a source, from 0 to 1, as they are drawn.
#[derive(Debug, Clone, Default)]
pub struct Levels {
    /// The bands, low to high. Both sides are the same when mixed.
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    /// The wave, from -1 to 1.
    pub wave: Vec<f32>,
    /// How loud each side is, and the loudest it lately was.
    pub loud: [f32; 2],
    pub peak: [f32; 2],
    /// The pulse of the bass, 0 to 1.
    pub pulse: f32,
    usual_bass: f32,
    beat: f32,
    since_beat: f32,
}

/// How much of the way to go in `seconds`, for a time constant.
fn part(seconds: f32, constant_ms: f32) -> f32 {
    1.0 - (-seconds * 1000.0 / constant_ms).exp()
}

/// Go from `now` towards `wanted`, and get there.
fn towards(now: &mut f32, wanted: f32, rise: f32, fall: f32) {
    *now += (wanted - *now) * if wanted > *now { rise } else { fall };
    if (*now - wanted).abs() < 0.0005 {
        *now = wanted;
    }
}

fn band_db(band: u16) -> f32 {
    LOWEST_DB * (1.0 - f32::from(band) / 65535.0)
}

/// The mean of the power of two levels in decibels.
fn mixed_db(left: f32, right: f32) -> f32 {
    let (high, low) = (left.max(right), left.min(right));
    high + 10.0 * ((1.0 + 10.0_f32.powf((low - high) / 10.0)) / 2.0).log10()
}

impl Levels {
    #[must_use]
    pub fn new(settings: &Settings) -> Self {
        let bands = if settings.style.shows_bands() {
            usize::from(bands(settings))
        } else {
            0
        };
        Self {
            left: vec![0.0; bands],
            right: vec![0.0; bands],
            wave: vec![0.0; usize::from(wave_points(settings))],
            usual_bass: LOWEST_DB,
            since_beat: 1.0,
            ..Self::default()
        }
    }

    /// Move on by `seconds` towards what was `heard`, silence when nothing
    /// was.
    pub fn advance(&mut self, settings: &Settings, heard: Option<&Heard>, seconds: f32) {
        let seconds = seconds.clamp(0.0, 1.0);
        let rise = part(seconds, f32::from(settings.rise_ms));
        let fall = part(seconds, f32::from(settings.fall_ms));
        let level = |db: f32| {
            if db <= LOWEST_DB {
                return 0.0;
            }
            ((db + settings.gain - settings.floor) / -settings.floor).clamp(0.0, 1.0)
        };
        let (peak, rms, bands, wave) = heard.map_or((&[][..], &[][..], &[][..], &[][..]), |h| {
            (&h.peak[..], &h.rms[..], &h.bands[..], &h.wave[..])
        });
        let half = bands.len() / 2;
        let (low, high) = bands.split_at(half);
        let count = self.left.len();
        for n in 0..count {
            let (left, right) = (band_db(at(low, n, count)), band_db(at(high, n, count)));
            let (left, right) = if settings.sides == Sides::Mixed {
                let both = level(mixed_db(left, right));
                (both, both)
            } else {
                (level(left), level(right))
            };
            towards(&mut self.left[n], left, rise, fall);
            towards(&mut self.right[n], right, rise, fall);
        }
        // A wave has no rise nor fall: it follows, as softly as the rise says.
        let gain = 10.0_f32.powf(settings.gain / 20.0);
        let count = self.wave.len();
        for (n, point) in self.wave.iter_mut().enumerate() {
            let heard = if wave.is_empty() {
                32768
            } else {
                at(wave, n, count)
            };
            let wanted = ((f32::from(heard) - 32768.0) / 32768.0 * gain).clamp(-1.0, 1.0);
            towards(point, wanted, rise, rise);
        }
        self.loudness(settings, (peak, rms), level, seconds, (rise, fall));
        self.bass(settings, (low, high), seconds);
    }

    fn loudness(
        &mut self,
        settings: &Settings,
        (peak, rms): (&[u16], &[u16]),
        level: impl Fn(f32) -> f32,
        seconds: f32,
        (rise, fall): (f32, f32),
    ) {
        if settings.style != Style::Meter {
            return;
        }
        let side = |of: &[u16], n: usize| {
            let sample = f32::from(of.get(n).or(of.first()).copied().unwrap_or(0)) / 65535.0;
            20.0 * sample.max(1e-6).log10()
        };
        let mut wanted = [0, 1].map(|n| (level(side(rms, n)), level(side(peak, n))));
        if settings.sides == Sides::Mixed {
            let both = level(mixed_db(side(rms, 0), side(rms, 1)));
            wanted = [(both, wanted[0].1.max(wanted[1].1)); 2];
        }
        for (n, (loud, top)) in wanted.into_iter().enumerate() {
            towards(&mut self.loud[n], loud, rise, fall);
            // The mark of the loudest comes down slowly.
            self.peak[n] = (self.peak[n] - seconds * 0.35).max(top).max(self.loud[n]);
        }
    }

    /// Whether the bass has just hit, and the pulse it leaves.
    fn bass(&mut self, settings: &Settings, (left, right): (&[u16], &[u16]), seconds: f32) {
        if settings.pulse <= 0.0 {
            return;
        }
        // The lowest quarter of the bands: a drum moves two of them at least.
        let low = left.len().div_ceil(4);
        let mut tops = [LOWEST_DB; 2];
        for &band in left.iter().take(low).chain(right.iter().take(low)) {
            let db = band_db(band);
            if db > tops[0] {
                tops = [db, tops[0]];
            } else if db > tops[1] {
                tops[1] = db;
            }
        }
        let bass = (tops[0] + tops[1]) / 2.0 + settings.gain;
        self.since_beat += seconds;
        let sudden = bass - self.usual_bass;
        if sudden > BEAT_DB && bass > BEAT_FLOOR_DB && self.since_beat > 0.18 {
            self.since_beat = 0.0;
            self.beat = (0.5 + (sudden - BEAT_DB) / 20.0).min(1.0);
        }
        self.usual_bass += (bass - self.usual_bass) * part(seconds, 350.0);
        self.beat *= 1.0 - part(seconds, 160.0);
        if self.beat < 0.002 {
            self.beat = 0.0;
        }
        towards(
            &mut self.pulse,
            self.beat,
            part(seconds, 18.0),
            part(seconds, 60.0),
        );
    }
}

/// The value `n` of `count`, when there are as many or not: a listener shared
/// by two sources gives one of them more or less than it draws.
fn at(values: &[u16], n: usize, count: usize) -> u16 {
    if values.len() == count {
        return values[n];
    }
    if values.is_empty() {
        return 0;
    }
    values[((n * 2 + 1) * values.len() / (count * 2)).min(values.len() - 1)]
}

/// How many bands of each side are drawn: no more than there is room for.
#[must_use]
pub fn bands(settings: &Settings) -> u16 {
    let (width, height) = (settings.width, settings.height);
    let halves = if settings.sides == Sides::Mixed { 1 } else { 2 };
    // A way for each side: they are not one after the other.
    let ways = settings.sides == Sides::Split;
    let room = match settings.style {
        Style::MirrorBars if ways => width / 5,
        Style::MirrorSideBars if ways => height / 8,
        Style::Bars | Style::MirrorBars | Style::Line | Style::Fill => width / halves / 5,
        Style::SideBars | Style::MirrorSideBars => height / halves / 8,
        Style::Circle | Style::Ring => width.min(height) * 3 / 2 / halves / 5,
        Style::Wave | Style::Meter => return if settings.pulse > 0.0 { 32 } else { 0 },
    };
    settings.finish.bands.min(room as u16).max(4)
}

/// How many points of the wave are drawn.
#[must_use]
pub fn wave_points(settings: &Settings) -> u16 {
    if settings.style == Style::Wave {
        (settings.width / 4).min(384) as u16
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn band(db: f32) -> u16 {
        ((db + 90.0) / 90.0 * 65535.0) as u16
    }

    fn settled(settings: &Settings, heard: &Heard) -> Levels {
        let mut levels = Levels::new(settings);
        for _ in 0..200 {
            levels.advance(settings, Some(heard), 1.0 / 60.0);
        }
        levels
    }

    #[test]
    fn floor_and_gain_place_the_levels() {
        let mut settings = Settings {
            floor: -60.0,
            ..Settings::default()
        };
        let count = usize::from(bands(&settings));
        let heard = Heard {
            bands: vec![band(-30.0); count * 2],
            ..Heard::default()
        };
        assert!((settled(&settings, &heard).left[0] - 0.5).abs() < 0.01);
        settings.gain = 15.0;
        assert!((settled(&settings, &heard).left[0] - 0.75).abs() < 0.01);
        settings.gain = -20.0;
        settings.floor = -45.0;
        assert_eq!(settled(&settings, &heard).left[0], 0.0);
        // No sound is nothing, whatever the gain.
        settings.gain = 40.0;
        settings.floor = -90.0;
        let silence = Heard {
            bands: vec![0; count * 2],
            ..Heard::default()
        };
        assert_eq!(settled(&settings, &silence).left[0], 0.0);
    }

    #[test]
    fn the_sides_are_mixed_by_power_or_kept_apart() {
        let mut settings = Settings {
            floor: -90.0,
            ..Settings::default()
        };
        let count = usize::from(bands(&settings));
        let sides = [vec![band(-30.0); count], vec![0; count]];
        let heard = Heard {
            bands: sides.concat(),
            ..Heard::default()
        };
        let one = settled(&settings, &heard);
        // One side alone is 3 dB under both.
        assert!((one.left[3] - 57.0 / 90.0).abs() < 0.01);
        assert_eq!(one.left, one.right);
        settings.sides = Sides::Split;
        let two = settled(&settings, &heard);
        assert!((two.left[3] - 60.0 / 90.0).abs() < 0.01);
        assert_eq!(two.right[3], 0.0);
    }

    #[test]
    fn rise_and_fall_take_the_time_set_whatever_the_rate() {
        for rate in [15.0_f32, 30.0, 60.0] {
            let settings = Settings {
                rise_ms: 80,
                fall_ms: 400,
                ..Settings::default()
            };
            let loud = Heard {
                bands: vec![65535; 96],
                ..Heard::default()
            };
            let mut levels = Levels::new(&settings);
            for _ in 0..(rate * 0.4) as u32 {
                levels.advance(&settings, Some(&loud), 1.0 / rate);
            }
            assert!((levels.left[0] - (1.0 - (-5.0_f32).exp())).abs() < 0.01);
            for _ in 0..(rate * 0.4) as u32 {
                levels.advance(&settings, None, 1.0 / rate);
            }
            assert!((levels.left[0] - 0.366).abs() < 0.01, "{}", levels.left[0]);
        }
    }

    #[test]
    fn a_kick_pulses_and_a_steady_bass_does_not() {
        let settings = Settings {
            pulse: 1.0,
            ..Settings::default()
        };
        let count = usize::from(bands(&settings));
        let hum = Heard {
            bands: vec![band(-40.0); count * 2],
            ..Heard::default()
        };
        let mut kick = hum.clone();
        for side in [0, count] {
            kick.bands[side + 2..side + 6].fill(band(-14.0));
        }
        let mut high = hum.clone();
        high.bands[count / 2..count].fill(band(-10.0));
        let mut levels = settled(&settings, &hum);
        assert_eq!(levels.pulse, 0.0, "a steady sound");
        levels.advance(&settings, Some(&high), 1.0 / 60.0);
        assert_eq!(levels.pulse, 0.0, "a high sound");
        let mut top = 0.0_f32;
        for _ in 0..6 {
            levels.advance(&settings, Some(&kick), 1.0 / 60.0);
            top = top.max(levels.pulse);
        }
        assert!(top > 0.5, "{top}");
        for _ in 0..90 {
            levels.advance(&settings, Some(&hum), 1.0 / 60.0);
        }
        assert_eq!(levels.pulse, 0.0);
    }

    #[test]
    fn a_listener_with_other_counts_still_fits() {
        let settings = Settings {
            sides: Sides::Split,
            ..Settings::default()
        };
        for count in [1, 7, 48, 128] {
            let heard = Heard {
                bands: vec![65535; count * 2],
                ..Heard::default()
            };
            let levels = settled(&settings, &heard);
            assert!(levels.left.iter().chain(&levels.right).all(|&l| l == 1.0));
        }
    }

    #[test]
    fn the_meter_reads_decibels_and_holds_its_peak() {
        let settings = Settings {
            style: Style::Meter,
            sides: Sides::Split,
            floor: -60.0,
            ..Settings::default()
        };
        let heard = Heard {
            rms: vec![6554, 655],
            peak: vec![32768, 6554],
            ..Heard::default()
        };
        let mut levels = settled(&settings, &heard);
        assert!((levels.loud[0] - 40.0 / 60.0).abs() < 0.01);
        assert!((levels.loud[1] - 20.0 / 60.0).abs() < 0.01);
        assert!((levels.peak[0] - 54.0 / 60.0).abs() < 0.01);
        levels.advance(&settings, None, 0.1);
        assert!(levels.peak[0] > 0.85);
    }
}
