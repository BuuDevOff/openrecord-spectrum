//! What a picture costs while it runs: no memory asked for once it is made,
//! and nothing drawn once the sound is gone.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use or_spectrum::motion::{self, Heard};
use or_spectrum::picture::Picture;
use or_spectrum::settings::{Settings, Sides, PRESETS, STYLES};

mod sound;

thread_local! {
    static ASKED: Cell<usize> = const { Cell::new(0) };
}

struct Counting;

// SAFETY: everything is handed to the system's allocator; the count is a
// number of the thread that needs no memory itself.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ASKED.try_with(|asked| asked.set(asked.get() + 1));
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        System.dealloc(at, layout);
    }
    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let _ = ASKED.try_with(|asked| asked.set(asked.get() + 1));
        System.realloc(at, layout, size)
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// Every style with both sides shown in every way, with light and without.
fn every() -> impl Iterator<Item = Settings> {
    let sides = [Sides::Mixed, Sides::Split, Sides::Mirrored];
    let finishes = [PRESETS[1].3, PRESETS[5].3];
    STYLES.iter().flat_map(move |style| {
        sides.into_iter().flat_map(move |sides| {
            finishes.into_iter().map(move |finish| Settings {
                style: style.0,
                sides,
                finish,
                width: 640,
                height: 180,
                pulse: 1.0,
                ..Settings::default()
            })
        })
    })
}

fn frame_us(frame: u64) -> u64 {
    frame * 1_000_000 / 60
}

#[test]
fn no_frame_asks_for_memory() {
    for settings in every() {
        let count = usize::from(motion::bands(&settings)).max(32);
        let music: Vec<_> = (0..120)
            .map(|n| sound::music(n as f32 / 60.0, count))
            .collect();
        let mut picture = Picture::new(settings.clone());
        let before = ASKED.get();
        let drawn = music
            .iter()
            .zip(0..)
            .filter(|(heard, frame)| picture.draw(frame_us(*frame), Some(heard)).is_some());
        assert!(drawn.count() > 100, "{:?}", settings.style);
        assert_eq!(
            ASKED.get(),
            before,
            "{:?} {:?}",
            settings.style,
            settings.sides
        );
    }
}

#[test]
fn silence_is_drawn_until_it_settles_then_not_at_all() {
    for settings in every() {
        let about = format!("{:?} {:?}", settings.style, settings.sides);
        let count = usize::from(motion::bands(&settings)).max(32);
        let mut picture = Picture::new(settings);
        let first = picture.draw(0, None).expect("a first picture").to_vec();
        for frame in 1..60 {
            let heard = sound::music(frame as f32 / 60.0, count);
            picture.draw(frame_us(frame), Some(&heard));
        }
        // Silence that is told, then nothing told at all.
        let silence = Heard {
            peak: vec![0; 2],
            rms: vec![0; 2],
            bands: vec![0; count * 2],
            wave: vec![32768; 384],
        };
        let mut last = Vec::new();
        for frame in 60..360 {
            if let Some(rgba) = picture.draw(frame_us(frame), Some(&silence)) {
                last = rgba.to_vec();
            }
        }
        assert!(
            last == first,
            "{about}: nothing of the sound is left behind"
        );
        for frame in 360..600 {
            let heard = (frame < 480).then_some(&silence);
            assert!(picture.draw(frame_us(frame), heard).is_none(), "{about}");
        }
        let heard = sound::music(0.0, count);
        assert!(
            picture.draw(frame_us(600), Some(&heard)).is_some(),
            "{about}"
        );
    }
}

#[test]
fn what_is_drawn_over_what_was_is_what_a_new_picture_shows() {
    // Only the places that change are written: the rest has to be right too.
    for settings in every() {
        let settings = Settings {
            rise_ms: 5,
            fall_ms: 80,
            pulse: 0.0,
            ..settings
        };
        let count = usize::from(motion::bands(&settings)).max(32);
        let steady = sound::tone(400.0, -12.0, count);
        let mut used = Picture::new(settings.clone());
        let mut fresh = Picture::new(settings.clone());
        let (mut from_used, mut from_fresh) = (Vec::new(), Vec::new());
        for frame in 0..500 {
            let heard = if frame < 90 {
                sound::music(frame as f32 / 60.0, count)
            } else {
                steady.clone()
            };
            if let Some(rgba) = used.draw(frame_us(frame), Some(&heard)) {
                from_used = rgba.to_vec();
            }
            if let Some(rgba) = fresh.draw(frame_us(frame), Some(&steady)) {
                from_fresh = rgba.to_vec();
            }
        }
        assert!(
            from_used == from_fresh,
            "{:?} {:?}",
            settings.style,
            settings.sides
        );
    }
}

#[test]
fn a_picture_comes_no_more_often_than_asked() {
    for (rate, scene) in [(15, 60), (30, 60), (60, 60), (60, 144), (30, 50), (60, 30)] {
        let settings = Settings {
            rate,
            width: 640,
            height: 180,
            ..Settings::default()
        };
        let mut picture = Picture::new(settings);
        let drawn = (0..scene * 2).filter(|&frame| {
            let heard = sound::music(frame as f32 / scene as f32, 48);
            picture
                .draw(frame * 1_000_000 / scene, Some(&heard))
                .is_some()
        });
        let wanted = u64::from(rate).min(scene) as usize * 2;
        let drawn = drawn.count();
        assert!(
            drawn <= wanted + 2 && drawn * 10 >= wanted * 8,
            "{rate} of {scene}: {drawn}"
        );
    }
}

#[test]
fn a_tone_stands_where_it_should_and_a_sweep_goes_across() {
    let settings = Settings {
        finish: PRESETS[5].3,
        rise_ms: 5,
        fall_ms: 80,
        pulse: 0.0,
        ..Settings::default()
    };
    let (width, count) = (
        settings.width as usize,
        usize::from(motion::bands(&settings)),
    );
    let mut picture = Picture::new(settings);
    let mut last = 0;
    for frame in 0..180 {
        let heard = sound::sweep(frame as f32 / 60.0, 3.0, count);
        let Some(rgba) = picture.draw(frame_us(frame), Some(&heard)) else {
            continue;
        };
        // The column of the highest bar: the first one met from the top.
        let first = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .position(|p| p[3] > 127)
            .unwrap();
        let column = first % width;
        // A bar that falls may still be the highest for a while.
        assert!(column + width / 12 >= last, "{column} after {last}");
        last = last.max(column);
    }
    assert!(last > width * 9 / 10, "{last}");
}
