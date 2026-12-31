//! Where each shape of a style goes, and the colors behind it.

use std::f32::consts::{PI, TAU};

use crate::glow;
use crate::motion::Levels;
use crate::raster::Mask;
use crate::settings::{Direction, Settings, Sides, Style};

/// How covered a segment of the meter that is off is.
const OFF: f32 = 0.13;
/// How covered the filled line is, at its base and at its highest.
const FILL: (f32, f32) = (0.10, 0.62);

/// What does not change while the settings stay.
#[derive(Debug, Clone)]
pub struct Plan {
    style: Style,
    sides: Sides,
    width: f32,
    height: f32,
    /// Left free on each side, for the light.
    room: f32,
    thickness: f32,
    roundness: f32,
    pulse: f32,
    /// How wide a line is, in pixels.
    stroke: f32,
    segments: usize,
}

type Point = (f32, f32);

impl Plan {
    #[must_use]
    pub fn new(settings: &Settings) -> Self {
        let finish = &settings.finish;
        let short = settings.width.min(settings.height) as f32;
        let long = settings.width.max(settings.height);
        let room = glow::room(
            settings.width as usize,
            settings.height as usize,
            finish.glow,
        );
        Self {
            style: settings.style,
            sides: settings.sides,
            width: settings.width as f32,
            height: settings.height as f32,
            room: room.max(2.0),
            thickness: finish.thickness,
            roundness: finish.roundness,
            pulse: settings.pulse,
            stroke: (short * 0.028 * finish.thickness).max(1.5),
            segments: usize::from(finish.bands).min(long as usize / 8),
        }
    }

    /// The longest a level is drawn, in pixels.
    #[must_use]
    pub fn reach(&self) -> f32 {
        match self.style {
            Style::Bars | Style::Line | Style::Fill | Style::MirrorBars | Style::Wave => {
                self.height
            }
            Style::SideBars | Style::MirrorSideBars => self.width,
            Style::Circle | Style::Ring => self.width.min(self.height) / 2.0,
            Style::Meter => self.width.max(self.height),
        }
    }

    /// Draw the levels into `mask`. The `light` is not given what is off.
    /// `points` is only memory to work in.
    pub fn draw(&self, mask: &mut Mask, levels: &Levels, points: &mut Vec<Point>, light: bool) {
        match self.style {
            Style::Bars | Style::SideBars | Style::MirrorBars | Style::MirrorSideBars => {
                self.bars(mask, levels);
            }
            Style::Line | Style::Fill => self.lines(mask, levels, points),
            Style::Wave => self.wave(mask, levels, points),
            Style::Circle => self.circle(mask, levels),
            Style::Ring => self.ring(mask, levels, points),
            Style::Meter => self.meter(mask, levels, light),
        }
    }

    /// A level with the pulse of the bass on it.
    fn lifted(&self, level: f32, levels: &Levels) -> f32 {
        (level * (1.0 + 0.3 * self.pulse * levels.pulse)).min(1.0)
    }

    /// The bands in the order they are drawn, from the left or around.
    fn band(&self, levels: &Levels, at: usize) -> f32 {
        let count = levels.left.len();
        let level = match self.sides {
            Sides::Mixed => levels.left[at],
            Sides::Split if at < count => levels.left[at],
            Sides::Mirrored if at < count => levels.left[count - 1 - at],
            Sides::Split | Sides::Mirrored => levels.right[at - count],
        };
        self.lifted(level, levels)
    }

    fn drawn_bands(&self, levels: &Levels) -> usize {
        levels.left.len() * if self.sides == Sides::Mixed { 1 } else { 2 }
    }

    fn bars(&self, mask: &mut Mask, levels: &Levels) {
        let upright = matches!(self.style, Style::Bars | Style::MirrorBars);
        let mirrored = matches!(self.style, Style::MirrorBars | Style::MirrorSideBars);
        let (across, tall) = if upright {
            (self.width, self.height)
        } else {
            (self.height, self.width)
        };
        // Bars that grow both ways give a way to each side, once split.
        let ways = mirrored && self.sides == Sides::Split;
        let count = if ways {
            levels.left.len()
        } else {
            self.drawn_bands(levels)
        };
        let mut pitch = (across - 2.0 * self.room) / count as f32;
        if pitch >= 12.0 {
            // Whole pixels keep every bar as sharp as the next.
            pitch = pitch.floor();
        }
        let mut thick = (pitch * self.thickness).max(1.0);
        if pitch >= 12.0 {
            thick = thick.round().max(1.0);
        }
        let start = ((across - pitch * count as f32 + pitch - thick) / 2.0).round();
        let full = tall - 2.0 * self.room;
        let rest = thick.min(full * 0.02).max(2.0);
        let radius = thick / 2.0 * self.roundness;
        for n in 0..count {
            // The low sounds are on the left, or at the bottom.
            let n_at = if upright { n } else { count - 1 - n };
            let side = start + pitch * n_at as f32;
            let (before, after) = if ways {
                let half = full / 2.0;
                let long = |level: f32| (self.lifted(level, levels) * half).max(rest / 2.0);
                let middle = tall / 2.0;
                (
                    middle - long(levels.left[n]),
                    middle + long(levels.right[n]),
                )
            } else {
                let long = (self.band(levels, n) * full).max(rest);
                if mirrored {
                    ((tall - long) / 2.0, (tall + long) / 2.0)
                } else if upright {
                    (tall - self.room - long, tall - self.room)
                } else {
                    (self.room, self.room + long)
                }
            };
            if upright {
                mask.bar((side, before), (side + thick, after), radius, 1.0);
            } else {
                mask.bar((before, side), (after, side + thick), radius, 1.0);
            }
        }
    }

    fn lines(&self, mask: &mut Mask, levels: &Levels, points: &mut Vec<Point>) {
        let count = self.drawn_bands(levels);
        let edge = self.room + self.stroke / 2.0;
        let base = self.height - edge;
        let full = self.height - 2.0 * edge;
        let wide = self.width - 2.0 * edge;
        // Split sides are two lines; mirrored ones meet in the middle.
        let pieces = if self.sides == Sides::Split { 2 } else { 1 };
        let gap = if pieces == 2 { self.stroke * 2.0 } else { 0.0 };
        let each = count / pieces;
        let long = (wide - gap) / pieces as f32;
        for piece in 0..pieces {
            let from = edge + (long + gap) * piece as f32;
            // Each line starts and ends on the base.
            let step = long / (each + 1) as f32;
            let level = |n: isize| {
                usize::try_from(n - 1)
                    .ok()
                    .filter(|&n| n < each)
                    .map_or(0.0, |n| self.band(levels, piece * each + n))
            };
            points.clear();
            let parts = (step / 3.0).ceil().max(1.0) as usize;
            for n in 0..=each {
                for part in 0..parts {
                    let at = part as f32 / parts as f32;
                    let n = n as isize;
                    let around = [level(n - 1), level(n), level(n + 1), level(n + 2)];
                    let y = base - full * curve(around, at).clamp(0.0, 1.0);
                    points.push((from + step * (n as f32 + at), y));
                }
            }
            points.push((from + long, base));
            if self.style == Style::Fill {
                mask.under(points, base, edge, FILL);
            }
            mask.line(points, self.stroke);
        }
    }

    fn wave(&self, mask: &mut Mask, levels: &Levels, points: &mut Vec<Point>) {
        let edge = self.room + self.stroke / 2.0;
        let middle = self.height / 2.0;
        let full = middle - edge;
        let last = (levels.wave.len().max(2) - 1) as f32;
        let step = (self.width - 2.0 * edge) / last;
        points.clear();
        points.extend(levels.wave.iter().enumerate().map(|(n, &sample)| {
            // Both ends come to the middle, over a twelfth of the width.
            let near = (n as f32).min(last - n as f32) / last * 12.0;
            let near = near.min(1.0);
            let held = near * near * (3.0 - 2.0 * near);
            let lifted = sample * (1.0 + 0.3 * self.pulse * levels.pulse) * held;
            (
                edge + step * n as f32,
                middle - full * lifted.clamp(-1.0, 1.0),
            )
        }));
        mask.line(points, self.stroke);
    }

    /// The middle, how far the bands start from it, and how long they get.
    fn round(&self, levels: &Levels) -> (Point, f32, f32) {
        let outer = self.width.min(self.height) / 2.0 - self.room - self.stroke / 2.0;
        let inner = outer * 0.5;
        let swell = 0.16 * self.pulse;
        let long = outer - inner * (1.0 + swell);
        let middle = (self.width / 2.0, self.height / 2.0);
        (middle, inner * (1.0 + swell * levels.pulse), long)
    }

    /// The direction of the place `at` of `count` around the circle: from the
    /// bottom, clockwise. Split sides both go down on the right and up on the
    /// left; mirrored ones have the low sounds at the bottom.
    fn turn(&self, at: f32, count: f32) -> f32 {
        let start = match self.sides {
            // From the top: the right is second, so half a turn before.
            Sides::Split | Sides::Mixed => PI / 2.0,
            Sides::Mirrored => -PI / 2.0,
        };
        start + TAU * at / count
    }

    fn circle(&self, mask: &mut Mask, levels: &Levels) {
        let count = self.drawn_bands(levels);
        let ((cx, cy), inner, long) = self.round(levels);
        let thick = (TAU * inner / count as f32 * self.thickness).max(1.0);
        let radius = thick / 2.0 * self.roundness;
        for n in 0..count {
            let (sin, cos) = self.turn(n as f32 + 0.5, count as f32).sin_cos();
            let end = inner + (self.band(levels, n) * long).max(thick.min(long * 0.06));
            mask.slab(
                (cx + cos * inner, cy + sin * inner),
                (cx + cos * end, cy + sin * end),
                thick,
                radius,
            );
        }
    }

    fn ring(&self, mask: &mut Mask, levels: &Levels, points: &mut Vec<Point>) {
        let count = self.drawn_bands(levels);
        let ((cx, cy), inner, long) = self.round(levels);
        let level = |n: usize| self.band(levels, n % count);
        let parts = (TAU * (inner + long) / count as f32 / 4.0).ceil() as usize;
        // The line, and a thinner one inside that moves the other way.
        for (long, stroke) in [(long, self.stroke), (-inner * 0.4, self.stroke * 0.45)] {
            points.clear();
            for n in 0..count {
                let around = [level(n + count - 1), level(n), level(n + 1), level(n + 2)];
                for part in 0..parts {
                    let at = part as f32 / parts as f32;
                    let far = inner + long * curve(around, at).clamp(0.0, 1.0);
                    let (sin, cos) = self.turn(n as f32 + 0.5 + at, count as f32).sin_cos();
                    points.push((cx + cos * far, cy + sin * far));
                }
            }
            if let Some(&first) = points.first() {
                points.push(first);
            }
            mask.line(points, stroke.max(1.0));
        }
    }

    fn meter(&self, mask: &mut Mask, levels: &Levels, light: bool) {
        let flat = self.width >= self.height;
        let (long, across) = if flat {
            (self.width, self.height)
        } else {
            (self.height, self.width)
        };
        let rows = if self.sides == Sides::Split { 2 } else { 1 };
        let gap = if rows == 2 { across * 0.06 } else { 0.0 };
        let free = (across - 2.0 * self.room - gap) / rows as f32;
        let breadth = free.min(long * 0.09).round();
        let top = ((across - breadth * rows as f32 - gap) / 2.0).round();
        let swell = breadth * 0.12 * self.pulse * (levels.pulse - 1.0);
        for n in 0..if self.sides == Sides::Mixed { 1 } else { 2 } {
            let (from, to) = match (self.sides, n) {
                (Sides::Mirrored, 0) => (long / 2.0 - 2.0, self.room),
                (Sides::Mirrored, _) => (long / 2.0 + 2.0, long - self.room),
                _ => (self.room, long - self.room),
            };
            let row = if rows == 2 { n } else { 0 };
            let side = top + (breadth + gap) * row as f32;
            let part = |mask: &mut Mask, a: f32, b: f32, strength: f32| {
                let (a, b) = (from + (to - from) * a, from + (to - from) * b);
                let (a, b) = if flat {
                    (a.min(b), a.max(b))
                } else {
                    (long - a.max(b), long - a.min(b))
                };
                let round = (b - a).min(breadth) / 2.0 * self.roundness;
                let (near, far) = (side - swell, side + breadth + swell);
                if flat {
                    mask.bar((a, near), (b, far), round, strength);
                } else {
                    mask.bar((near, a), (far, b), round, strength);
                }
            };
            let (loud, peak) = (levels.loud[n], levels.peak[n]);
            if self.thickness >= 0.995 {
                self.whole_meter(mask, light, (loud, peak), part);
            } else {
                self.segments(mask, light, (loud, peak), part);
            }
        }
    }

    fn whole_meter(
        &self,
        mask: &mut Mask,
        light: bool,
        (loud, peak): (f32, f32),
        part: impl Fn(&mut Mask, f32, f32, f32),
    ) {
        if !light {
            part(mask, 0.0, 1.0, OFF);
        }
        if loud > 0.0 {
            part(mask, 0.0, loud, 1.0);
        }
        if peak > 0.01 {
            part(mask, (peak - 0.006).max(0.0), peak, 1.0);
        }
    }

    fn segments(
        &self,
        mask: &mut Mask,
        light: bool,
        (loud, peak): (f32, f32),
        part: impl Fn(&mut Mask, f32, f32, f32),
    ) {
        let halves = if self.sides == Sides::Mirrored { 2 } else { 1 };
        let count = (self.segments / halves).max(4);
        let top = (peak * count as f32).ceil() as usize;
        for n in 0..count {
            // The last one lights up little by little.
            let lit = (loud * count as f32 - n as f32).clamp(0.0, 1.0);
            let lit = if n + 1 == top { 1.0 } else { lit };
            if light && lit <= 0.0 {
                continue;
            }
            let from = n as f32 / count as f32;
            let to = from + self.thickness / count as f32;
            part(mask, from, to, OFF + (1.0 - OFF) * lit);
        }
    }

    /// Where the pixel in (`x`, `y`) is between the first color and the last.
    #[must_use]
    pub fn shade(&self, direction: Direction, x: f32, y: f32) -> f32 {
        let (from_left, from_top) = (
            (x - self.room) / (self.width - 2.0 * self.room),
            (y - self.room) / (self.height - 2.0 * self.room),
        );
        let halves = |at: f32| match self.sides {
            Sides::Mixed => at,
            Sides::Split => (at * 2.0).fract(),
            Sides::Mirrored => (at * 2.0 - 1.0).abs(),
        };
        let from_middle = |at: f32| (at * 2.0 - 1.0).abs();
        match (self.style, direction) {
            (Style::Circle | Style::Ring, _) => self.round_shade(direction, x, y),
            (Style::Meter, _) => {
                let at = if self.width >= self.height {
                    from_left
                } else {
                    1.0 - from_top
                };
                if self.sides == Sides::Mirrored {
                    from_middle(at)
                } else {
                    at
                }
            }
            (Style::Wave, Direction::Along) => from_left,
            (Style::Wave | Style::MirrorBars, Direction::Level) => from_middle(from_top),
            (Style::MirrorSideBars, Direction::Level) => from_middle(from_left),
            (Style::Bars | Style::Line | Style::Fill, Direction::Level) => 1.0 - from_top,
            (Style::SideBars, Direction::Level) => from_left,
            // Split bars that grow both ways have a way for each side.
            (Style::MirrorBars, Direction::Along) if self.sides == Sides::Split => from_left,
            (Style::MirrorSideBars, Direction::Along) if self.sides == Sides::Split => {
                1.0 - from_top
            }
            (Style::SideBars | Style::MirrorSideBars, Direction::Along) => halves(1.0 - from_top),
            (_, Direction::Along) => halves(from_left),
        }
    }

    fn round_shade(&self, direction: Direction, x: f32, y: f32) -> f32 {
        let (dx, dy) = (x - self.width / 2.0, y - self.height / 2.0);
        if direction == Direction::Level {
            let outer = self.width.min(self.height) / 2.0 - self.room;
            return ((dx * dx + dy * dy).sqrt() / outer * 2.0 - 1.0).clamp(0.0, 1.0);
        }
        // From the bottom to the top on both sides: a turn has no seam.
        (dx.atan2(dy) / PI).abs()
    }
}

/// A smooth curve through the two middle values.
fn curve([a, b, c, d]: [f32; 4], at: f32) -> f32 {
    let (two, three) = (at * at, at * at * at);
    0.5 * (2.0 * b
        + (c - a) * at
        + (2.0 * a - 5.0 * b + 4.0 * c - d) * two
        + (3.0 * b - a - 3.0 * c + d) * three)
}
