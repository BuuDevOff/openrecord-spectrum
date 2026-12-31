//! Draws the pictures of the listing with the plugin itself, on made-up
//! sounds: `cargo run --example pictures`. With a folder, draws sheets of
//! every style there instead.

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use or_spectrum::motion;
use or_spectrum::picture::Picture;
use or_spectrum::settings::{Finish, Settings, Sides, Style, PRESETS, STYLES};

#[path = "../tests/sound/mod.rs"]
mod sound;

/// Near black, the background of the family.
const NIGHT: [u8; 3] = [0x0d, 0x0b, 0x14];

/// An opaque picture things are put on.
struct Sheet {
    width: usize,
    height: usize,
    rgb: Vec<u8>,
}

impl Sheet {
    fn new(width: usize, height: usize, color: [u8; 3]) -> Self {
        Self {
            width,
            height,
            rgb: color.repeat(width * height),
        }
    }

    fn fill(&mut self, (x, y): (usize, usize), (width, height): (usize, usize), color: [u8; 3]) {
        for row in y..y + height {
            for column in x..x + width {
                self.rgb[(row * self.width + column) * 3..][..3].copy_from_slice(&color);
            }
        }
    }

    fn put(&mut self, (x, y): (usize, usize), (width, height): (u32, u32), rgba: &[u8]) {
        for (n, pixel) in rgba.as_chunks::<4>().0.iter().enumerate() {
            let (column, row) = (x + n % width as usize, y + n / width as usize);
            if column >= self.width || row >= self.height {
                continue;
            }
            let under = &mut self.rgb[(row * self.width + column) * 3..][..3];
            let alpha = u32::from(pixel[3]);
            for (under, &over) in under.iter_mut().zip(pixel) {
                let sum = u32::from(over) * alpha + u32::from(*under) * (255 - alpha);
                *under = ((sum + 127) / 255) as u8;
            }
        }
        assert!(height > 0);
    }

    fn save(&self, path: &Path) {
        let file = BufWriter::new(File::create(path).unwrap());
        let mut encoder = png::Encoder::new(file, self.width as u32, self.height as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_compression(png::Compression::High);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&self.rgb)
            .unwrap();
        println!("{}", path.display());
    }
}

/// What a source with these settings shows after `seconds` of music.
fn shown(settings: &Settings, seconds: f32) -> Vec<u8> {
    let mut picture = Picture::new(settings.clone());
    let count = usize::from(motion::bands(settings)).max(32);
    let mut last = Vec::new();
    for frame in 0..=(seconds * 60.0) as u64 {
        let heard = sound::music(frame as f32 / 60.0, count);
        if let Some(rgba) = picture.draw(frame * 1_000_000 / 60, Some(&heard)) {
            last = rgba.to_vec();
        }
    }
    last
}

fn preset(value: &str) -> Finish {
    PRESETS.iter().find(|one| one.0 == value).unwrap().3
}

fn source(style: Style, sides: Sides, finish: Finish, (width, height): (u32, u32)) -> Settings {
    Settings {
        style,
        sides,
        finish,
        width,
        height,
        rate: 60,
        ..Settings::default()
    }
}

/// Every style, by every way to show both sides, in the finish `look`.
fn styles(look: Finish, seconds: f32) -> Sheet {
    let (w, h) = (600, 240);
    let mut sheet = Sheet::new(
        3 * (w + 10) + 10,
        STYLES.len() * (h + 10) + 10,
        [40, 38, 48],
    );
    for (row, style) in STYLES.iter().enumerate() {
        for (column, sides) in [Sides::Mixed, Sides::Split, Sides::Mirrored]
            .into_iter()
            .enumerate()
        {
            let at = (10 + column * (w + 10), 10 + row * (h + 10));
            sheet.fill(at, (w, h), NIGHT);
            let size = (w as u32, h as u32);
            sheet.put(
                at,
                size,
                &shown(&source(style.0, sides, look, size), seconds),
            );
        }
    }
    sheet
}

/// Every preset on four styles.
fn looks(seconds: f32) -> Sheet {
    let (w, h) = (470, 200);
    let shapes = [
        (Style::Bars, Sides::Mirrored),
        (Style::Fill, Sides::Mixed),
        (Style::Circle, Sides::Mirrored),
        (Style::Meter, Sides::Split),
    ];
    let mut sheet = Sheet::new(
        4 * (w + 10) + 10,
        PRESETS.len() * (h + 10) + 10,
        [40, 38, 48],
    );
    for (row, one) in PRESETS.iter().enumerate() {
        for (column, (style, sides)) in shapes.into_iter().enumerate() {
            let at = (10 + column * (w + 10), 10 + row * (h + 10));
            sheet.fill(at, (w, h), NIGHT);
            let size = (w as u32, h as u32);
            sheet.put(
                at,
                size,
                &shown(&source(style, sides, one.3, size), seconds),
            );
        }
    }
    sheet
}

/// One circle and four sources beside it, each of a size the plugin offers.
fn banner() -> Sheet {
    let mut sheet = Sheet::new(1600, 900, NIGHT);
    let circle = source(Style::Circle, Sides::Mirrored, preset("neon"), (720, 720));
    sheet.put((90, 90), (720, 720), &shown(&circle, 2.56));
    let beside = [
        (Style::MirrorBars, Sides::Mirrored, "violet"),
        (Style::Fill, Sides::Mixed, "aurora"),
        (Style::Wave, Sides::Mixed, "sunset"),
        (Style::Bars, Sides::Mirrored, "ember"),
    ];
    for (row, (style, sides, look)) in beside.into_iter().enumerate() {
        let one = source(style, sides, preset(look), (640, 180));
        sheet.put((880, 66 + row * 196), (640, 180), &shown(&one, 2.56));
    }
    sheet
}

/// The ten styles in the first look, two in a row.
fn listed_styles() -> Sheet {
    let mut sheet = Sheet::new(1400, 1060, NIGHT);
    for (n, style) in STYLES.iter().enumerate() {
        let sides = if style.0.is_round() {
            Sides::Mirrored
        } else {
            Sides::Mixed
        };
        let one = source(style.0, sides, Settings::default().finish, (640, 180));
        let at = (40 + n % 2 * 680, 30 + n / 2 * 204);
        sheet.put(at, (640, 180), &shown(&one, 2.56));
    }
    sheet
}

/// The eight presets on the same bars.
fn listed_looks() -> Sheet {
    let mut sheet = Sheet::new(1400, 856, NIGHT);
    for (n, one) in PRESETS.iter().enumerate() {
        let one = source(Style::Bars, Sides::Mirrored, one.3, (640, 180));
        let at = (40 + n % 2 * 680, 30 + n / 2 * 204);
        sheet.put(at, (640, 180), &shown(&one, 2.56));
    }
    sheet
}

fn logo(listing: &Path) {
    use resvg::{tiny_skia, usvg};

    let drawing = std::fs::read(listing.join("logo.svg")).unwrap();
    let drawing = usvg::Tree::from_data(&drawing, &usvg::Options::default()).unwrap();
    let mut picture = tiny_skia::Pixmap::new(512, 512).unwrap();
    resvg::render(
        &drawing,
        tiny_skia::Transform::identity(),
        &mut picture.as_mut(),
    );
    picture.save_png(listing.join("logo.png")).unwrap();
}

fn main() {
    let own = Settings::default().finish;
    if let Some(folder) = std::env::args().nth(1) {
        let folder = Path::new(&folder);
        styles(own, 2.56).save(&folder.join("styles.png"));
        styles(preset("neon"), 1.05).save(&folder.join("styles-neon.png"));
        looks(2.56).save(&folder.join("looks.png"));
        return;
    }
    let listing = Path::new(env!("CARGO_MANIFEST_DIR")).join("listing");
    banner().save(&listing.join("banner.png"));
    listed_styles().save(&listing.join("styles.png"));
    listed_looks().save(&listing.join("looks.png"));
    logo(&listing);
}
