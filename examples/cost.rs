//! How long a picture takes to draw and how much memory it keeps:
//! `cargo run --release --example cost`.

use std::time::Instant;

use or_spectrum::motion;
use or_spectrum::picture::Picture;
use or_spectrum::settings::{Settings, Sides, OWN, PRESETS, STYLES};

#[path = "../tests/sound/mod.rs"]
mod sound;

fn main() {
    println!("size, look, style: 5th of 100 ms, median ms, 99th of 100 ms, MB kept");
    let looks = [
        ("no glow", PRESETS[5].3),
        ("first look", OWN),
        ("neon", PRESETS[1].3),
    ];
    for (width, height) in [(1280, 360), (1920, 1080)] {
        for (name, finish) in looks {
            for style in STYLES {
                let settings = Settings {
                    style: style.0,
                    sides: Sides::Mirrored,
                    finish,
                    width,
                    height,
                    ..Settings::default()
                };
                let count = usize::from(motion::bands(&settings)).max(32);
                let mut picture = Picture::new(settings);
                let mut took: Vec<f64> = (0..600)
                    .map(|n| {
                        let heard = sound::music(n as f32 / 60.0, count);
                        let start = Instant::now();
                        picture.draw(n * 1_000_000 / 60, Some(&heard));
                        start.elapsed().as_secs_f64() * 1000.0
                    })
                    .collect();
                took.sort_by(f64::total_cmp);
                println!(
                    "{width}x{height}, {name}, {}: {:.2}, {:.2}, {:.2}, {:.1}",
                    style.1,
                    took[30],
                    took[300],
                    took[594],
                    picture.memory() as f64 / 1e6
                );
            }
        }
    }
}
