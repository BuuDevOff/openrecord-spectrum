//! A small antialiased rasterizer for the shapes of the spectrum.
//!
//! It only makes a **mask**: how much of each pixel is covered. The colors
//! are a plane of their own that does not change from a frame to the next
//! ([`crate::picture`]), so a frame costs one byte a pixel.

/// A rectangle of whole pixels, the ends left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x0: usize,
    pub y0: usize,
    pub x1: usize,
    pub y1: usize,
}

impl Area {
    pub const EMPTY: Self = Self {
        x0: usize::MAX,
        y0: usize::MAX,
        x1: 0,
        y1: 0,
    };

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.x0 >= self.x1 || self.y0 >= self.y1
    }

    /// The smallest area that holds both.
    #[must_use]
    pub fn and(self, other: Self) -> Self {
        Self {
            x0: self.x0.min(other.x0),
            y0: self.y0.min(other.y0),
            x1: self.x1.max(other.x1),
            y1: self.y1.max(other.y1),
        }
    }

    /// The area with `by` pixels more on each side, inside `width` by `height`.
    #[must_use]
    pub fn grown(self, by: usize, width: usize, height: usize) -> Self {
        if self.is_empty() {
            return self;
        }
        Self {
            x0: self.x0.saturating_sub(by),
            y0: self.y0.saturating_sub(by),
            x1: (self.x1 + by).min(width),
            y1: (self.y1 + by).min(height),
        }
    }
}

/// How much of each pixel is covered, 255 for all of it. Shapes are given in
/// the pixels of the picture; a mask with a `scale` under 1 is a small
/// version of it.
#[derive(Debug, Clone)]
pub struct Mask {
    pub width: usize,
    pub height: usize,
    pub cover: Vec<u8>,
    /// Where something was drawn since the last [`Self::clear`].
    pub drawn: Area,
    scale: f32,
}

/// `value` from 0 to 1, as a byte.
fn byte(value: f32) -> u8 {
    // The cast holds a number out of 0..=255 to its ends.
    (value * 255.0 + 0.5) as u8
}

/// The whole pixels from `from` to `to` that are inside `0..end`.
fn pixels(from: f32, to: f32, end: usize) -> (usize, usize) {
    let first = from.floor().max(0.0) as usize;
    let last = (to.ceil().max(0.0) as usize).min(end);
    (first.min(last), last)
}

/// How much of the pixel `at` lies between `from` and `to`.
fn overlap(at: usize, from: f32, to: f32) -> f32 {
    let at = at as f32;
    ((at + 1.0).min(to) - at.max(from)).max(0.0)
}

/// Keep the most covered of both.
fn lay(row: &mut [u8], cover: u8) {
    if cover == 255 {
        row.fill(255);
    } else {
        for pixel in row {
            *pixel = (*pixel).max(cover);
        }
    }
}

impl Mask {
    #[must_use]
    pub fn new(width: usize, height: usize, scale: f32) -> Self {
        Self {
            width,
            height,
            cover: vec![0; width * height],
            drawn: Area::EMPTY,
            scale,
        }
    }

    /// Wipe what was drawn, and nothing else.
    pub fn clear(&mut self) {
        let Area { x0, y0, x1, y1 } = self.drawn;
        for y in y0..y1 {
            self.cover[y * self.width..][x0..x1].fill(0);
        }
        self.drawn = Area::EMPTY;
    }

    fn touch(&mut self, x: (usize, usize), y: (usize, usize)) {
        let area = Area {
            x0: x.0,
            y0: y.0,
            x1: x.1,
            y1: y.1,
        };
        if !area.is_empty() {
            self.drawn = self.drawn.and(area);
        }
    }

    /// A rectangle with round corners of `radius`, covered by `strength`.
    pub fn bar(&mut self, from: (f32, f32), to: (f32, f32), radius: f32, strength: f32) {
        let scale = self.scale;
        let (x0, y0, x1, y1) = (from.0 * scale, from.1 * scale, to.0 * scale, to.1 * scale);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let radius = (radius * scale).min((x1 - x0) / 2.0).min((y1 - y0) / 2.0);
        let (left, right) = pixels(x0, x1, self.width);
        let (top, bottom) = pixels(y0, y1, self.height);
        if left >= right || top >= bottom {
            return;
        }
        self.touch((left, right), (top, bottom));
        // The pixels of a row that its two ends do not touch.
        let inner_left = ((x0 + radius).ceil().max(0.0) as usize).clamp(left, right);
        let inner_right = ((x1 - radius).floor().max(0.0) as usize).clamp(inner_left, right);
        for y in top..bottom {
            let tall = overlap(y, y0, y1) * strength;
            // How far into the round corners the middle of the row is.
            let middle = y as f32 + 0.5;
            let deep = (y0 + radius - middle).max(middle - (y1 - radius)).max(0.0);
            let row = &mut self.cover[y * self.width..][..self.width];
            lay(&mut row[inner_left..inner_right], byte(tall));
            for x in (left..inner_left).chain(inner_right..right) {
                let mut cover = overlap(x, x0, x1);
                if deep > 0.0 && radius > 0.0 {
                    let middle = x as f32 + 0.5;
                    let aside = (x0 + radius - middle).max(middle - (x1 - radius)).max(0.0);
                    let corner = radius - (aside * aside + deep * deep).sqrt() + 0.5;
                    cover = cover.min(corner.clamp(0.0, 1.0));
                }
                row[x] = row[x].max(byte(cover * tall));
            }
        }
    }

    /// A bar in any direction, from the middle of one end to the middle of
    /// the other, `thick` wide, its corners rounded by `radius`.
    pub fn slab(&mut self, from: (f32, f32), to: (f32, f32), thick: f32, radius: f32) {
        let scale = self.scale;
        let (ax, ay, bx, by) = (from.0 * scale, from.1 * scale, to.0 * scale, to.1 * scale);
        let long = ((bx - ax).powi(2) + (by - ay).powi(2)).sqrt();
        // Under a pixel wide it is a pixel wide and fainter.
        let thick = thick * scale;
        let strength = thick.min(1.0);
        let half = thick.max(1.0) / 2.0;
        let (ux, uy) = if long > 1e-4 {
            ((bx - ax) / long, (by - ay) / long)
        } else {
            (1.0, 0.0)
        };
        let half_long = (long / 2.0).max(0.25);
        let radius = (radius * scale).min(half).min(half_long);
        let (cx, cy) = ((ax + bx) / 2.0, (ay + by) / 2.0);
        let reach_x = half_long * ux.abs() + half * uy.abs() + 1.0;
        let reach_y = half_long * uy.abs() + half * ux.abs() + 1.0;
        let (left, right) = pixels(cx - reach_x, cx + reach_x, self.width);
        let (top, bottom) = pixels(cy - reach_y, cy + reach_y, self.height);
        if left >= right || top >= bottom {
            return;
        }
        self.touch((left, right), (top, bottom));
        for y in top..bottom {
            let dy = y as f32 + 0.5 - cy;
            // Where the row is within reach of the sides, and of the ends.
            let mut span = (left as f32, right as f32);
            for (slope, across, reach) in
                [(uy, dy * ux, half + 1.0), (ux, -dy * uy, half_long + 1.0)]
            {
                if slope.abs() > 1e-3 {
                    let ends = ((across - reach) / slope, (across + reach) / slope);
                    span.0 = span.0.max(cx + ends.0.min(ends.1) - 0.5);
                    span.1 = span.1.min(cx + ends.0.max(ends.1) + 0.5);
                }
            }
            if span.0 >= span.1 {
                continue;
            }
            let (x0, x1) = pixels(span.0, span.1, right);
            let row = &mut self.cover[y * self.width..][x0..x1];
            for (x, pixel) in (x0..).zip(row) {
                let dx = x as f32 + 0.5 - cx;
                let along = (dx * ux + dy * uy).abs() - (half_long - radius);
                let aside = (dx * uy - dy * ux).abs() - (half - radius);
                let out = if along <= 0.0 {
                    aside
                } else if aside <= 0.0 {
                    along
                } else {
                    (along * along + aside * aside).sqrt()
                };
                let cover = (radius - out + 0.5).clamp(0.0, 1.0);
                *pixel = (*pixel).max(byte(cover * strength));
            }
        }
    }

    /// A line through `points`, `thick` wide, its joints and ends round.
    pub fn line(&mut self, points: &[(f32, f32)], thick: f32) {
        let half = thick / 2.0;
        for pair in points.windows(2) {
            let ((ax, ay), (bx, by)) = (pair[0], pair[1]);
            let long = ((bx - ax).powi(2) + (by - ay).powi(2)).sqrt().max(1e-4);
            let (ex, ey) = ((bx - ax) / long * half, (by - ay) / long * half);
            self.slab((ax - ex, ay - ey), (bx + ex, by + ey), thick, half);
        }
    }

    /// Fill between the line of `points`, which goes from left to right, and
    /// the height `base`: `far` covered where the line is the furthest it may
    /// go, at `top`, and `near` at the base.
    pub fn under(&mut self, points: &[(f32, f32)], base: f32, top: f32, (near, far): (f32, f32)) {
        let scale = self.scale;
        let (base, top) = (base * scale, top * scale);
        for pair in points.windows(2) {
            let ((ax, ay), (bx, by)) = (pair[0], pair[1]);
            let (ax, ay, bx, by) = (ax * scale, ay * scale, bx * scale, by * scale);
            if bx <= ax {
                continue;
            }
            // A column belongs to the piece of line its middle is under.
            let first = (ax - 0.5).ceil().max(0.0) as usize;
            let last = ((bx - 0.5).ceil().max(0.0) as usize).min(self.width);
            for x in first..last {
                let at = (x as f32 + 0.5 - ax) / (bx - ax);
                let edge = ay + (by - ay) * at;
                let (y0, y1) = (edge.min(base), edge.max(base));
                let (from, to) = pixels(y0, y1, self.height);
                self.touch((x, x + 1), (from, to));
                for y in from..to {
                    let up = (y as f32 + 0.5 - base) / (top - base);
                    let cover = overlap(y, y0, y1) * (near + (far - near) * up);
                    let pixel = &mut self.cover[y * self.width + x];
                    *pixel = (*pixel).max(byte(cover));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn covered(mask: &Mask) -> f32 {
        mask.cover.iter().map(|&c| f32::from(c) / 255.0).sum()
    }

    #[test]
    fn a_bar_covers_its_surface_even_between_pixels() {
        for (radius, surface) in [(0.0, 10.5 * 20.25), (5.0, 10.5 * 20.25 - 21.46)] {
            let mut mask = Mask::new(40, 40, 1.0);
            mask.bar((3.25, 4.5), (13.75, 24.75), radius, 1.0);
            let got = covered(&mask);
            assert!((got - surface).abs() < 2.0, "{got} for {surface}");
        }
    }

    #[test]
    fn a_slab_covers_the_same_in_every_direction() {
        for turn in 0..24 {
            let (sin, cos) = (turn as f32 * 0.31).sin_cos();
            let mut mask = Mask::new(100, 100, 1.0);
            let end = |by: f32| (50.0 + cos * by, 50.0 + sin * by);
            mask.slab(end(-30.0), end(30.0), 8.0, 0.0);
            let got = covered(&mask);
            assert!((got - 480.0).abs() < 8.0, "{got} at {turn}");
        }
    }

    #[test]
    fn a_thin_line_is_fainter_and_not_gone() {
        let mut mask = Mask::new(100, 10, 1.0);
        mask.slab((10.0, 5.3), (90.0, 5.3), 0.25, 0.0);
        assert!((covered(&mask) - 20.0).abs() < 2.0);
    }

    #[test]
    fn what_was_drawn_is_known_and_wiped() {
        let mut mask = Mask::new(64, 64, 0.5);
        mask.bar((20.0, 20.0), (60.0, 40.0), 3.0, 1.0);
        mask.slab((100.0, 100.0), (110.0, 120.0), 6.0, 3.0);
        mask.under(&[(4.0, 60.0), (30.0, 50.0)], 80.0, 0.0, (0.2, 0.6));
        let Area { x0, y0, x1, y1 } = mask.drawn;
        for (at, _) in mask.cover.iter().enumerate().filter(|(_, &c)| c > 0) {
            let (x, y) = (at % 64, at / 64);
            assert!((x0..x1).contains(&x) && (y0..y1).contains(&y));
        }
        mask.clear();
        assert!(mask.drawn.is_empty() && mask.cover.iter().all(|&c| c == 0));
    }

    #[test]
    fn shapes_past_the_edges_are_cut() {
        let mut mask = Mask::new(20, 20, 1.0);
        mask.bar((-50.0, -50.0), (90.0, 90.0), 4.0, 1.0);
        mask.slab((-40.0, -3.0), (80.0, 60.0), 9.0, 2.0);
        mask.line(&[(-9.0, 30.0), (40.0, -30.0)], 3.0);
        mask.under(&[(-9.0, -30.0), (40.0, 90.0)], 10.0, -30.0, (0.2, 0.6));
        assert!(mask.cover.iter().all(|&c| c == 255));
    }
}
