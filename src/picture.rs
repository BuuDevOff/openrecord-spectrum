//! The picture of a source, drawn again only when it changes.
//!
//! Its colors only depend on the place: they are written once, when the
//! settings change. A frame then only writes how much of each pixel shows.

use crate::glow::Glow;
use crate::motion::{Heard, Levels};
use crate::raster::{Area, Mask};
use crate::settings::{Finish, Settings};
use crate::shapes::Plan;

/// Everything a source needs to draw, taken once: no frame asks for more
/// memory.
#[derive(Debug, Clone)]
pub struct Picture {
    settings: Settings,
    plan: Plan,
    levels: Levels,
    /// The same, in the steps a picture shows.
    stepped: Levels,
    mask: Mask,
    glow: Option<Glow>,
    /// Red, green, blue and straight alpha.
    rgba: Vec<u8>,
    /// How opaque the colors themselves are, when one is not whole.
    opacity: Option<Vec<u8>>,
    light: Vec<f32>,
    points: Vec<(f32, f32)>,
    /// What is drawn, in quarters of a pixel, and what was drawn last.
    now: Vec<i32>,
    last: Vec<i32>,
    /// Where something shows.
    shown: Area,
    /// When the levels last moved, and when the next picture is due.
    moved_us: Option<u64>,
    due_us: u64,
}

impl Picture {
    #[must_use]
    pub fn new(settings: Settings) -> Self {
        let (width, height) = (settings.width as usize, settings.height as usize);
        let plan = Plan::new(&settings);
        let levels = Levels::new(&settings);
        let (rgba, opacity) = colors(&settings, &plan);
        let numbers = levels.left.len() * 2 + levels.wave.len() + 5;
        let strength = settings.finish.glow;
        Self {
            mask: Mask::new(width, height, 1.0),
            glow: (strength > 0.0).then(|| Glow::new(width, height, strength)),
            rgba,
            opacity,
            light: vec![0.0; width],
            points: Vec::with_capacity(width + 2048),
            now: Vec::with_capacity(numbers),
            last: Vec::with_capacity(numbers),
            shown: Area::EMPTY,
            moved_us: None,
            due_us: 0,
            plan,
            stepped: levels.clone(),
            levels,
            settings,
        }
    }

    #[must_use]
    pub const fn settings(&self) -> &Settings {
        &self.settings
    }

    #[must_use]
    pub const fn size(&self) -> (u32, u32) {
        (self.settings.width, self.settings.height)
    }

    /// The bytes this picture keeps in memory.
    #[must_use]
    pub fn memory(&self) -> usize {
        let small = self.glow.as_ref().map_or(0, |g| g.mask.cover.len() * 13);
        self.rgba.len() + self.mask.cover.len() + small + self.opacity.as_ref().map_or(0, Vec::len)
    }

    /// The picture at `time_us` with what was `heard`, or nothing when it is
    /// the one given last, or when it is too soon for another.
    pub fn draw(&mut self, time_us: u64, heard: Option<&Heard>) -> Option<&[u8]> {
        // A clock that asks a little early is not told to wait a whole frame.
        if self.moved_us.is_some() && time_us + 2_000 < self.due_us {
            return None;
        }
        let period = 1_000_000 / u64::from(self.settings.rate);
        self.due_us = (self.due_us + period).max(time_us + period / 2);
        let since = self.moved_us.map_or(0, |then| time_us.saturating_sub(then));
        self.moved_us = Some(time_us);
        self.levels
            .advance(&self.settings, heard, since as f32 / 1_000_000.0);
        self.measure();
        if self.now == self.last {
            return None;
        }
        std::mem::swap(&mut self.now, &mut self.last);
        self.step();
        self.paint();
        Some(&self.rgba)
    }

    /// What a picture shows, in numbers: two that are the same look the same.
    fn measure(&mut self) {
        let reach = self.plan.reach() * 4.0;
        let levels = &self.levels;
        self.now.clear();
        let drawn = levels.left.iter().chain(&levels.right).chain(&levels.wave);
        let more = levels.loud.iter().chain(&levels.peak);
        self.now.extend(
            drawn
                .chain(more)
                .map(|level| (level * reach).round() as i32),
        );
        self.now.push((levels.pulse * 128.0).round() as i32);
    }

    /// Take the levels back from the numbers: a picture is made of them and of
    /// nothing else, whatever came before.
    fn step(&mut self) {
        let reach = self.plan.reach() * 4.0;
        let levels = &mut self.stepped;
        let drawn = levels.left.iter_mut().chain(&mut levels.right);
        let more = levels.wave.iter_mut().chain(&mut levels.loud);
        let all = drawn.chain(more).chain(&mut levels.peak);
        for (level, &number) in all.zip(&self.last) {
            *level = number as f32 / reach;
        }
        levels.pulse = self.last.last().map_or(0.0, |&n| n as f32 / 128.0);
    }

    fn paint(&mut self) {
        let (width, height) = (self.mask.width, self.mask.height);
        self.mask.clear();
        self.plan
            .draw(&mut self.mask, &self.stepped, &mut self.points, false);
        let mut area = self.mask.drawn;
        if let Some(glow) = &mut self.glow {
            glow.mask.clear();
            self.plan
                .draw(&mut glow.mask, &self.stepped, &mut self.points, true);
            let beat = 1.0 + 0.8 * self.settings.pulse * self.stepped.pulse;
            glow.blur(self.settings.finish.glow.sqrt() * beat);
            area = area.grown(glow.reach, width, height);
        }
        // What was shown and is not any more has to go too.
        let both = area.and(self.shown);
        self.shown = area;
        if both.is_empty() {
            return;
        }
        for y in both.y0..both.y1 {
            let columns = both.x0..both.x1;
            let row = y * width;
            let cover = &self.mask.cover[row..][columns.clone()];
            let out = &mut self.rgba[row * 4..][both.x0 * 4..both.x1 * 4];
            if let Some(glow) = &mut self.glow {
                glow.light(y, both, &mut self.light);
                lit(out, cover, &self.light[columns.clone()]);
            } else {
                plain(out, cover);
            }
            if let Some(opacity) = &self.opacity {
                veil(out, &opacity[row..][columns]);
            }
        }
    }
}

/// Write `alpha` into the last byte of a pixel. As one number rather than
/// four bytes, the compiler does several pixels at a time.
fn set_alpha(pixel: &mut [u8; 4], alpha: u32) {
    *pixel = ((u32::from_le_bytes(*pixel) & 0x00ff_ffff) | (alpha << 24)).to_le_bytes();
}

fn plain(out: &mut [u8], cover: &[u8]) {
    for (pixel, &cover) in out.as_chunks_mut::<4>().0.iter_mut().zip(cover) {
        set_alpha(pixel, u32::from(cover));
    }
}

/// The shape over its light.
fn lit(out: &mut [u8], cover: &[u8], light: &[f32]) {
    // Added to a number under 256, it leaves the nearest whole one in the
    // lowest bits: several pixels at a time, which a cast is not.
    const WHOLE: f32 = 8_388_608.0;
    let pixels = out.as_chunks_mut::<4>().0.iter_mut();
    for ((pixel, &cover), &light) in pixels.zip(cover).zip(light) {
        let cover = f32::from(cover);
        let alpha = (cover + light * (1.0 - cover / 255.0)).clamp(0.0, 255.0);
        set_alpha(pixel, (alpha + WHOLE).to_bits() & 0xff);
    }
}

fn veil(out: &mut [u8], opacity: &[u8]) {
    for (pixel, &opacity) in out.as_chunks_mut::<4>().0.iter_mut().zip(opacity) {
        let alpha = u32::from(pixel[3]) * u32::from(opacity) + 127;
        set_alpha(pixel, alpha / 255);
    }
}

/// The colors of each pixel, with nothing shown yet, and how opaque they are
/// when it is not everywhere the same.
fn colors(settings: &Settings, plan: &Plan) -> (Vec<u8>, Option<Vec<u8>>) {
    let (width, height) = (settings.width as usize, settings.height as usize);
    let shades = gradient(&settings.finish);
    let mut rgba = Vec::with_capacity(width * height * 4);
    let whole = settings.finish.colors.iter().all(|color| color[3] == 255);
    let mut opacity = (!whole).then(|| Vec::with_capacity(width * height));
    for y in 0..height {
        for x in 0..width {
            let at = plan.shade(settings.finish.direction, x as f32 + 0.5, y as f32 + 0.5);
            let last = shades.len() - 1;
            let [red, green, blue, alpha] = shades[((at * last as f32).round() as usize).min(last)];
            rgba.extend([red, green, blue, 0]);
            if let Some(opacity) = &mut opacity {
                opacity.push(alpha);
            }
        }
    }
    (rgba, opacity)
}

/// The colors from the first to the last, blended in Oklab: two bright colors
/// have no dull one between them.
fn gradient(finish: &Finish) -> Vec<[u8; 4]> {
    let stops = finish
        .colors
        .map(|color| (oklab(color), f32::from(color[3])));
    (0..1024)
        .map(|n| {
            let at = n as f32 / 1023.0 * 2.0;
            let (from, to) = if at < 1.0 { (0, 1) } else { (1, 2) };
            let part = at - from as f32;
            let mix = |a: f32, b: f32| a + (b - a) * part;
            let (a, b) = (stops[from], stops[to]);
            let [red, green, blue] = srgb([0, 1, 2].map(|n| mix(a.0[n], b.0[n])));
            [red, green, blue, mix(a.1, b.1).round() as u8]
        })
        .collect()
}

/// Oklab, by Björn Ottosson.
fn oklab([red, green, blue, _]: [u8; 4]) -> [f32; 3] {
    let [r, g, b] = [red, green, blue].map(|part| {
        let part = f32::from(part) / 255.0;
        if part <= 0.040_45 {
            part / 12.92
        } else {
            ((part + 0.055) / 1.055).powf(2.4)
        }
    });
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

fn srgb([light, a, b]: [f32; 3]) -> [u8; 3] {
    let l = (light + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m = (light - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s = (light - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
    .map(|part| {
        let part = part.clamp(0.0, 1.0);
        let part = if part <= 0.003_130_8 {
            part * 12.92
        } else {
            1.055 * part.powf(1.0 / 2.4) - 0.055
        };
        (part * 255.0).round() as u8
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gradient_goes_through_the_three_colors() {
        let finish = crate::settings::OWN;
        let shades = gradient(&finish);
        for (at, color) in [(0, 0), (1023, 2)] {
            assert_eq!(shades[at], finish.colors[color]);
        }
        let middle = shades[511];
        let near = |n: usize| middle[n].abs_diff(finish.colors[1][n]) < 3;
        assert!((0..4).all(near), "{middle:?}");
    }
}
