//! What the user can set on each source that shows the plugin.
//!
//! OpenRecord takes 16 settings at most, which is what there is here: the
//! size and the rate of the picture are one, and so are the rise and the
//! fall of the levels.

use std::collections::BTreeMap;

use openrecord_plugin_kit::protocol::settings::{Choice, Label, Setting};

/// The shape of the sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// Bars that stand on the bottom.
    Bars,
    /// Bars that start from the left, the low sounds at the bottom.
    SideBars,
    /// Bars that grow up and down from the middle.
    MirrorBars,
    /// Bars that grow to the left and to the right from the middle.
    MirrorSideBars,
    /// A line over the bands.
    Line,
    /// The same, filled.
    Fill,
    /// The wave of the sound.
    Wave,
    /// Bars around a circle.
    Circle,
    /// A line around a circle.
    Ring,
    /// How loud the sound is.
    Meter,
}

/// Every style, with its value and its name in English and in French.
pub const STYLES: [(Style, &str, &str, &str); 10] = [
    (Style::Bars, "bars", "Bars", "Barres"),
    (
        Style::SideBars,
        "side-bars",
        "Horizontal bars",
        "Barres horizontales",
    ),
    (
        Style::MirrorBars,
        "mirror-bars",
        "Mirrored bars",
        "Barres en miroir",
    ),
    (
        Style::MirrorSideBars,
        "mirror-side-bars",
        "Mirrored horizontal bars",
        "Barres horizontales en miroir",
    ),
    (Style::Line, "line", "Line", "Ligne"),
    (Style::Fill, "area", "Filled line", "Ligne remplie"),
    (Style::Wave, "wave", "Waveform", "Forme d'onde"),
    (
        Style::Circle,
        "circle",
        "Circle of bars",
        "Cercle de barres",
    ),
    (Style::Ring, "ring", "Circle line", "Cercle en ligne"),
    (Style::Meter, "meter", "Level meter", "Indicateur de niveau"),
];

impl Style {
    /// Whether its bars or its line are along the bands, low to high.
    #[must_use]
    pub const fn shows_bands(self) -> bool {
        !matches!(self, Self::Wave | Self::Meter)
    }

    #[must_use]
    pub const fn is_round(self) -> bool {
        matches!(self, Self::Circle | Self::Ring)
    }
}

/// What becomes of the left and of the right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sides {
    /// Both in one.
    Mixed,
    /// The left on the left and the right on the right, each low to high.
    Split,
    /// The same, with the low sounds of both in the middle.
    Mirrored,
}

/// Where the colors go from the first to the last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// From the low sounds to the high ones.
    Along,
    /// From quiet to loud.
    Level,
}

/// How the shapes are dressed: the user's own, or a preset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Finish {
    /// Bands of each side.
    pub bands: u16,
    /// 0 to 1: how much of its place a bar takes, the gap is the rest; for a
    /// line, how thick it is.
    pub thickness: f32,
    /// 0 to 1.
    pub roundness: f32,
    /// 0 to 1.
    pub glow: f32,
    pub colors: [[u8; 4]; 3],
    pub direction: Direction,
}

const fn rgb(hex: u32) -> [u8; 4] {
    let [_, red, green, blue] = hex.to_be_bytes();
    [red, green, blue, 255]
}

const fn finish(
    bands: u16,
    [thickness, roundness, glow]: [f32; 3],
    colors: [u32; 3],
    direction: Direction,
) -> Finish {
    Finish {
        bands,
        thickness,
        roundness,
        glow,
        colors: [rgb(colors[0]), rgb(colors[1]), rgb(colors[2])],
        direction,
    }
}

/// What the user starts from.
pub const OWN: Finish = finish(
    48,
    [0.6, 1.0, 0.35],
    [0x7c_3aed, 0xd9_46ef, 0x22_d3ee],
    Direction::Along,
);

/// The presets, with their value and their name in English and in French.
pub const PRESETS: [(&str, &str, &str, Finish); 8] = [
    (
        "violet",
        "Violet",
        "Violet",
        finish(
            64,
            [0.55, 1.0, 0.5],
            [0x6d_28d9, 0x8b_5cf6, 0xf0_abfc],
            Direction::Level,
        ),
    ),
    (
        "neon",
        "Neon",
        "Néon",
        finish(
            56,
            [0.4, 1.0, 1.0],
            [0xff_2d95, 0xa8_55f7, 0x00_e5ff],
            Direction::Along,
        ),
    ),
    (
        "sunset",
        "Sunset",
        "Coucher de soleil",
        finish(
            40,
            [0.72, 0.35, 0.35],
            [0xf4_3f5e, 0xfb_923c, 0xfd_e68a],
            Direction::Level,
        ),
    ),
    (
        "ocean",
        "Ocean",
        "Océan",
        finish(
            72,
            [0.6, 1.0, 0.3],
            [0x25_63eb, 0x06_b6d4, 0xa7_f3d0],
            Direction::Along,
        ),
    ),
    (
        "aurora",
        "Aurora",
        "Aurore boréale",
        finish(
            96,
            [0.5, 1.0, 0.7],
            [0x10_b981, 0x22_d3ee, 0x8b_5cf6],
            Direction::Along,
        ),
    ),
    (
        "white",
        "White",
        "Blanc",
        finish(
            48,
            [0.5, 1.0, 0.0],
            [0xff_ffff, 0xff_ffff, 0xff_ffff],
            Direction::Level,
        ),
    ),
    (
        "console",
        "Mixing desk",
        "Table de mixage",
        finish(
            32,
            [0.8, 0.0, 0.0],
            [0x22_c55e, 0xfa_cc15, 0xef_4444],
            Direction::Level,
        ),
    ),
    (
        "ember",
        "Ember",
        "Braise",
        finish(
            28,
            [0.86, 0.12, 0.6],
            [0xb9_1c1c, 0xf9_7316, 0xfe_f08a],
            Direction::Level,
        ),
    ),
];

/// The sizes offered, and the pictures per second of each.
pub const SIZES: [(u32, u32); 8] = [
    (1280, 360),
    (1920, 360),
    (640, 180),
    (1280, 720),
    (1920, 1080),
    (720, 720),
    (1080, 1080),
    (360, 1280),
];
pub const RATES: [u8; 3] = [60, 30, 15];

/// How long the levels take to rise and to fall, in milliseconds.
pub const RISES: [u16; 3] = [5, 25, 80];
pub const FALLS: [u16; 4] = [80, 180, 400, 900];

/// The settings of one source.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub style: Style,
    pub sides: Sides,
    /// What is listened to, as OpenRecord wrote it.
    pub sound: String,
    pub finish: Finish,
    pub width: u32,
    pub height: u32,
    pub rate: u8,
    pub rise_ms: u16,
    pub fall_ms: u16,
    /// Quieter than this is nothing, in dB.
    pub floor: f32,
    /// Added to the levels, in dB.
    pub gain: f32,
    /// How much the bass makes the picture pulse, 0 to 1.
    pub pulse: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            style: Style::Bars,
            sides: Sides::Mixed,
            sound: String::new(),
            finish: OWN,
            width: SIZES[0].0,
            height: SIZES[0].1,
            rate: RATES[0],
            rise_ms: RISES[1],
            fall_ms: FALLS[1],
            floor: -60.0,
            gain: 0.0,
            pulse: 0.25,
        }
    }
}

/// A color such as `#7c3aed` or `#7c3aedff`.
fn color(text: &str) -> Option<[u8; 4]> {
    let digits = text.strip_prefix('#').filter(|d| d.is_ascii())?;
    let part = |at: usize| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok();
    let alpha = match digits.len() {
        6 => 255,
        8 => part(6)?,
        _ => return None,
    };
    Some([part(0)?, part(2)?, part(4)?, alpha])
}

impl Settings {
    /// Read what OpenRecord hands over. What is missing or makes no sense is
    /// left at its first value.
    #[must_use]
    pub fn read(values: &BTreeMap<String, String>) -> Self {
        let mut read = Self::default();
        let value = |key: &str| values.get(key).map_or("", String::as_str);
        let number = |key: &str, first: f32, min: f32, max: f32| {
            let number = value(key).parse().ok().filter(|n: &f32| n.is_finite());
            number.unwrap_or(first).clamp(min, max)
        };
        if let Some(found) = STYLES.iter().find(|one| one.1 == value("style")) {
            read.style = found.0;
        }
        read.sides = match value("sides") {
            "split" => Sides::Split,
            "mirrored" => Sides::Mirrored,
            _ => Sides::Mixed,
        };
        value("sound").clone_into(&mut read.sound);
        read.finish = match PRESETS.iter().find(|one| one.0 == value("preset")) {
            Some(preset) => preset.3,
            None => Finish {
                bands: number("bands", f32::from(OWN.bands), 8.0, 128.0) as u16,
                thickness: number("thickness", 60.0, 5.0, 100.0) / 100.0,
                roundness: number("roundness", 100.0, 0.0, 100.0) / 100.0,
                glow: number("glow", 35.0, 0.0, 100.0) / 100.0,
                colors: [0, 1, 2].map(|n| color(value(COLOR_KEYS[n])).unwrap_or(OWN.colors[n])),
                direction: OWN.direction,
            },
        };
        for ((width, height), rate) in pictures() {
            if picture_value((width, height), rate) == value("picture") {
                (read.width, read.height, read.rate) = (width, height, rate);
            }
        }
        for (rise, fall) in motions() {
            if motion_value(rise, fall) == value("motion") {
                (read.rise_ms, read.fall_ms) = (rise, fall);
            }
        }
        read.floor = number("floor", -60.0, -90.0, -20.0);
        read.gain = number("gain", 0.0, -20.0, 40.0);
        read.pulse = number("pulse", 25.0, 0.0, 100.0) / 100.0;
        read
    }
}

const COLOR_KEYS: [&str; 3] = ["color-1", "color-2", "color-3"];

fn pictures() -> impl Iterator<Item = ((u32, u32), u8)> {
    SIZES
        .into_iter()
        .flat_map(|size| RATES.into_iter().map(move |rate| (size, rate)))
}

fn picture_value((width, height): (u32, u32), rate: u8) -> String {
    format!("{width}x{height}-{rate}")
}

fn motions() -> impl Iterator<Item = (u16, u16)> {
    RISES
        .into_iter()
        .flat_map(|rise| FALLS.into_iter().map(move |fall| (rise, fall)))
}

fn motion_value(rise: u16, fall: u16) -> String {
    format!("{rise}-{fall}")
}

/// A text in English and in French.
fn label(english: &str, french: &str) -> Label {
    Label::from([
        ("en".to_owned(), english.to_owned()),
        ("fr".to_owned(), french.to_owned()),
    ])
}

fn option(value: &str, english: &str, french: &str) -> Choice {
    Choice {
        value: value.to_owned(),
        label: label(english, french),
    }
}

fn choice(key: &str, label: Label, options: Vec<Choice>, default: &str) -> Setting {
    Setting::Choice {
        key: key.to_owned(),
        label,
        options,
        default: default.to_owned(),
    }
}

/// A number from `min` to `max`; `own` ones are left to the preset.
fn number(key: &str, label: Label, [min, max, step, default]: [f64; 4], own: bool) -> Setting {
    Setting::Number {
        key: key.to_owned(),
        label,
        min,
        max,
        step,
        default,
        only_when: own.then(own_only),
    }
}

/// Shown only while no preset is chosen.
fn own_only() -> (String, String) {
    ("preset".to_owned(), "own".to_owned())
}

/// What the plugin offers when it starts.
#[must_use]
pub fn offered() -> Vec<Setting> {
    let first = Settings::default();
    let mut presets = vec![option("own", "My own", "Le mien")];
    presets.extend(PRESETS.iter().map(|one| option(one.0, one.1, one.2)));
    let styles = STYLES.iter().map(|one| option(one.1, one.2, one.3));
    let sides = vec![
        option("mixed", "Mixed", "Mélangés"),
        option("split", "Split", "Séparés"),
        option(
            "mirrored",
            "Mirrored, low in the middle",
            "En miroir, graves au milieu",
        ),
    ];
    let pictures = pictures().map(|((width, height), rate)| {
        option(
            &picture_value((width, height), rate),
            &format!("{width} x {height}, {rate} per second"),
            &format!("{width} x {height}, {rate} par seconde"),
        )
    });
    let motions = motions().map(|(rise, fall)| {
        option(
            &motion_value(rise, fall),
            &format!("Rise {rise} ms, fall {fall} ms"),
            &format!("Montée {rise} ms, descente {fall} ms"),
        )
    });
    let colors = [
        label("First color", "Première couleur"),
        label("Second color", "Deuxième couleur"),
        label("Third color", "Troisième couleur"),
    ];
    let mut offered = vec![
        Setting::Sound {
            key: "sound".to_owned(),
            label: label("Sound", "Son"),
        },
        choice("style", label("Style", "Style"), styles.collect(), "bars"),
        choice("preset", label("Look", "Apparence"), presets, "own"),
    ];
    offered.extend(colors.into_iter().enumerate().map(|(n, label)| {
        let [red, green, blue, alpha] = OWN.colors[n];
        Setting::Color {
            key: COLOR_KEYS[n].to_owned(),
            label,
            default: format!("#{red:02x}{green:02x}{blue:02x}{alpha:02x}"),
            only_when: Some(own_only()),
        }
    }));
    let own = |key: &str, label, range| number(key, label, range, true);
    offered.extend([
        own("bands", label("Bands", "Bandes"), [8.0, 128.0, 1.0, 48.0]),
        own(
            "thickness",
            label(
                "Thickness, the gap is the rest (%)",
                "Épaisseur, l'écart est le reste (%)",
            ),
            [5.0, 100.0, 1.0, 60.0],
        ),
        own(
            "roundness",
            label("Roundness (%)", "Arrondi (%)"),
            [0.0, 100.0, 1.0, 100.0],
        ),
        own(
            "glow",
            label("Glow (%)", "Halo (%)"),
            [0.0, 100.0, 1.0, 35.0],
        ),
        choice(
            "sides",
            label("Left and right", "Gauche et droite"),
            sides,
            "mixed",
        ),
        choice(
            "motion",
            label("Smoothing", "Lissage"),
            motions.collect(),
            &motion_value(first.rise_ms, first.fall_ms),
        ),
        number(
            "floor",
            label("Floor (dB)", "Plancher (dB)"),
            [-90.0, -20.0, 1.0, -60.0],
            false,
        ),
        number(
            "gain",
            label("Gain (dB)", "Gain (dB)"),
            [-20.0, 40.0, 1.0, 0.0],
            false,
        ),
        number(
            "pulse",
            label("Pulse with the bass (%)", "Pulsation avec les basses (%)"),
            [0.0, 100.0, 1.0, 25.0],
            false,
        ),
        choice(
            "picture",
            label("Picture", "Image"),
            pictures.collect(),
            &picture_value((first.width, first.height), first.rate),
        ),
    ]);
    offered
}

#[cfg(test)]
mod tests {
    use openrecord_plugin_kit::protocol::settings::may_be_offered;

    use super::*;

    /// What OpenRecord hands over before the user changes anything.
    fn first_values() -> BTreeMap<String, String> {
        let first = |setting| match setting {
            Setting::Choice { key, default, .. } | Setting::Color { key, default, .. } => {
                (key, default)
            }
            Setting::Number { key, default, .. } => (key, default.to_string()),
            Setting::Sound { key, .. } => (key, String::new()),
            other => panic!("{other:?}"),
        };
        offered().into_iter().map(first).collect()
    }

    #[test]
    fn openrecord_takes_what_is_offered_and_its_first_values_are_the_default() {
        assert!(may_be_offered(&offered()));
        assert_eq!(Settings::read(&first_values()), Settings::default());
        assert_eq!(Settings::read(&BTreeMap::new()), Settings::default());
    }

    #[test]
    fn every_text_is_in_both_languages() {
        for setting in offered() {
            let text = format!("{setting:?}");
            assert_eq!(
                text.matches("\"en\"").count(),
                text.matches("\"fr\"").count()
            );
        }
    }

    #[test]
    fn every_option_changes_what_is_read() {
        for setting in offered() {
            let Setting::Choice { key, options, .. } = setting else {
                continue;
            };
            let read = options.iter().map(|option| {
                let mut values = first_values();
                values.insert(key.clone(), option.value.clone());
                Settings::read(&values)
            });
            let read: Vec<_> = read.collect();
            for (n, one) in read.iter().enumerate() {
                assert!(!read[..n].contains(one), "{key}: {one:?}");
            }
        }
    }

    #[test]
    fn a_preset_leaves_the_users_own_finish_aside() {
        let mut values = first_values();
        values.insert("preset".into(), "neon".into());
        values.insert("bands".into(), "9".into());
        assert_eq!(Settings::read(&values).finish, PRESETS[1].3);
        values.insert("preset".into(), "own".into());
        values.insert("color-2".into(), "#01020304".into());
        let own = Settings::read(&values).finish;
        assert_eq!((own.bands, own.colors[1]), (9, [1, 2, 3, 4]));
    }

    #[test]
    fn nonsense_is_held_within_bounds() {
        for text in ["NaN", "inf", "-1e30", "1e30", "", "x", "#é1", "#12345"] {
            let values = first_values().into_keys().map(|key| (key, text.to_owned()));
            let read = Settings::read(&values.collect());
            assert!((8..=128).contains(&read.finish.bands), "{text}");
            assert!((-90.0..=-20.0).contains(&read.floor), "{text}");
            assert!((0.0..=1.0).contains(&read.finish.glow), "{text}");
        }
    }
}
