//! Which sounds OpenRecord is asked to listen to.
//!
//! A plugin has 8 listeners. Sources that want the same share one, and one
//! nobody draws any more is given back.

use openrecord_plugin_kit::protocol::{Call, MAX_LISTENERS};
use openrecord_plugin_kit::sdk::Spectrum;

use crate::motion::{self, Heard};
use crate::settings::Settings;

/// What is heard counts for so long: past it, the sound is taken as gone.
const FRESH_US: u64 = 300_000;

/// What a source asks to hear.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    pub sound: String,
    pub bands: u16,
    pub wave: u16,
    pub rate: u8,
}

impl Wanted {
    #[must_use]
    pub fn of(settings: &Settings) -> Self {
        Self {
            sound: settings.sound.clone(),
            bands: motion::bands(settings),
            wave: motion::wave_points(settings),
            rate: settings.rate,
        }
    }

    fn call(&self, listener: usize) -> Call {
        Call::Listen {
            listener: listener as u32,
            sound: self.sound.clone(),
            bands: self.bands,
            wave: self.wave,
            per_second: self.rate,
        }
    }

    /// Whether what `other` hears can be drawn in place of this.
    fn can_use(&self, other: &Self) -> bool {
        self.sound == other.sound
            && (self.bands == 0 || other.bands > 0)
            && (self.wave == 0 || other.wave > 0)
    }
}

#[derive(Debug, Default)]
struct Listener {
    wanted: Option<Wanted>,
    heard: Heard,
    /// Whether something came that no picture was drawn with yet.
    new: bool,
    /// When a picture was first drawn with it, on the clock of the pictures.
    seen_us: Option<u64>,
}

/// The listeners of the plugin.
#[derive(Debug, Default)]
pub struct Listeners {
    all: [Listener; MAX_LISTENERS],
}

impl Listeners {
    /// Listen to what the sources being drawn want, and stop listening to the
    /// rest: what to ask OpenRecord for.
    pub fn settle<'a>(&mut self, wanted: impl Iterator<Item = &'a Wanted> + Clone) -> Vec<Call> {
        let mut calls = Vec::new();
        for (n, listener) in self.all.iter_mut().enumerate() {
            let kept = |own: &Wanted| wanted.clone().any(|one| one == own);
            if listener.wanted.as_ref().is_some_and(|own| !kept(own)) {
                *listener = Listener::default();
                calls.push(Call::StopListening { listener: n as u32 });
            }
        }
        for one in wanted {
            if self.all.iter().any(|own| own.wanted.as_ref() == Some(one)) {
                continue;
            }
            let Some(n) = self.all.iter().position(|own| own.wanted.is_none()) else {
                break;
            };
            self.all[n].wanted = Some(one.clone());
            calls.push(one.call(n));
        }
        calls
    }

    /// Keep what was just heard.
    pub fn hear(&mut self, spectrum: Spectrum) {
        let Some(listener) = self.all.get_mut(spectrum.listener as usize) else {
            return;
        };
        if listener.wanted.is_none() {
            return;
        }
        listener.heard = Heard {
            peak: spectrum.peak,
            rms: spectrum.rms,
            bands: spectrum.bands,
            wave: spectrum.wave,
        };
        listener.new = true;
    }

    /// What a source hears at `time_us`. Nothing when its sound is gone.
    #[must_use]
    pub fn heard(&mut self, wanted: &Wanted, time_us: u64) -> Option<&Heard> {
        let own = |one: &Listener| one.wanted.as_ref() == Some(wanted);
        // With more than 8 to listen to, one of the same sound will do.
        let close = |one: &Listener| one.wanted.as_ref().is_some_and(|own| wanted.can_use(own));
        let found = self.all.iter().position(own);
        let listener = &mut self.all[found.or_else(|| self.all.iter().position(close))?];
        if std::mem::take(&mut listener.new) {
            listener.seen_us = Some(time_us);
        }
        let fresh = time_us.saturating_sub(listener.seen_us?) < FRESH_US;
        fresh.then_some(&listener.heard)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wanted(sound: &str, bands: u16) -> Wanted {
        Wanted {
            sound: sound.into(),
            bands,
            wave: 0,
            rate: 60,
        }
    }

    fn spectrum(listener: u32, band: u16) -> Spectrum {
        Spectrum {
            listener,
            time_us: 1_000_000,
            peak: Vec::new(),
            rms: Vec::new(),
            bands: vec![band; 4],
            wave: Vec::new(),
        }
    }

    #[test]
    fn the_same_sound_is_listened_to_once_and_given_back() {
        let mut listeners = Listeners::default();
        let (mix, bus) = (wanted("", 48), wanted("bus:1", 48));
        let calls = listeners.settle([&mix, &bus, &mix].into_iter());
        assert_eq!(calls, [mix.call(0), bus.call(1)]);
        assert!(calls.iter().all(Call::is_well_formed));
        assert!(listeners.settle([&mix, &bus].into_iter()).is_empty());
        listeners.hear(spectrum(1, 7));
        assert_eq!(listeners.heard(&bus, 1_100_000).unwrap().bands, [7; 4]);
        assert!(listeners.heard(&mix, 1_100_000).is_none(), "not told yet");
        assert!(listeners.heard(&bus, 1_400_000).is_none(), "gone");
        let calls = listeners.settle([&bus].into_iter());
        assert_eq!(calls, [Call::StopListening { listener: 0 }]);
        // What was still on its way is left aside.
        listeners.hear(spectrum(0, 7));
        assert!(listeners.heard(&mix, 1_000_000).is_none());
    }

    #[test]
    fn past_eight_listeners_the_same_sound_is_shared() {
        let mut listeners = Listeners::default();
        let all: Vec<_> = (0..10).map(|n| wanted("", 40 + n)).collect();
        assert_eq!(listeners.settle(all.iter()).len(), MAX_LISTENERS);
        listeners.hear(spectrum(0, 9));
        assert_eq!(listeners.heard(&all[9], 1_000_000).unwrap().bands, [9; 4]);
        assert!(listeners.heard(&wanted("bus:1", 40), 1_000_000).is_none());
        // One that leaves makes room for one that waited.
        let calls = listeners.settle(all[1..].iter());
        assert_eq!(calls, [Call::StopListening { listener: 0 }, all[8].call(0)]);
    }
}
