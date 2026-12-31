//! The light around the shapes: a small version of the mask, blurred twice,
//! a tight halo and a wide one.

use crate::raster::{Area, Mask};

/// How far apart the halo and its wide part are.
const WIDE: f32 = 2.4;

/// The glow of a picture, and all the memory it needs.
#[derive(Debug, Clone)]
pub struct Glow {
    /// The small version of the picture the shapes are drawn into.
    pub mask: Mask,
    /// One of its pixels is so many of the picture.
    step: usize,
    /// How far the light reaches, in pixels of the picture.
    pub reach: usize,
    tight: Vec<f32>,
    wide: Vec<f32>,
    spare: Vec<f32>,
    sums: Vec<f32>,
    row: Vec<f32>,
    /// How much of the light each small column and row keeps: it dies before
    /// the edges of the picture rather than being cut by them.
    columns: Vec<f32>,
    rows: Vec<f32>,
    radii: [usize; 2],
}

/// How wide the tight halo is, for `strength` from 0 to 1.
fn sigma(width: usize, height: usize, strength: f32) -> f32 {
    width.min(height) as f32 * (0.010 + 0.018 * strength)
}

/// The room the light needs around the shapes, in pixels.
#[must_use]
pub fn room(width: usize, height: usize, strength: f32) -> f32 {
    if strength <= 0.0 {
        return 0.0;
    }
    sigma(width, height, strength) * WIDE * 1.5
}

/// The radius of a box that, passed twice, blurs as much as `sigma`.
fn radius(sigma: f32) -> usize {
    (((6.0 * sigma * sigma + 1.0).sqrt() - 1.0) / 2.0)
        .round()
        .max(1.0) as usize
}

fn fading(small: usize, step: usize, length: usize, room: f32) -> Vec<f32> {
    let (step, length) = (step as f32, length as f32);
    (0..small)
        .map(|at| {
            let at = (at as f32 + 0.5) * step;
            let near = ((at.min(length - at) - step) / room).clamp(0.0, 1.0);
            near * near * (3.0 - 2.0 * near)
        })
        .collect()
}

/// 0, 1, 2 and on, for as many pixels as a small one is wide.
const RAMP: [f32; MAX_STEP] = {
    let mut ramp = [0.0; MAX_STEP];
    let mut n = 0;
    while n < MAX_STEP {
        ramp[n] = n as f32;
        n += 1;
    }
    ramp
};
const MAX_STEP: usize = 16;

impl Glow {
    #[must_use]
    pub fn new(width: usize, height: usize, strength: f32) -> Self {
        let sigma = sigma(width, height, strength);
        // Between one and two small pixels for the tight halo: the shapes are
        // antialiased there too, so it stays smooth.
        let step = ((sigma / 1.4) as usize).clamp(1, MAX_STEP);
        // One small pixel more than needed, so that the last can be blended.
        let (w, h) = (width.div_ceil(step) + 1, height.div_ceil(step) + 1);
        let small = sigma / step as f32;
        let radii = [
            radius(small),
            radius(small * (WIDE * WIDE - 1.0_f32).sqrt()),
        ];
        let room = room(width, height, strength);
        Self {
            mask: Mask::new(w, h, 1.0 / step as f32),
            step,
            reach: (2 * (radii[0] + radii[1]) + 2) * step,
            tight: vec![0.0; w * h],
            wide: vec![0.0; w * h],
            spare: vec![0.0; w * h],
            sums: vec![0.0; w],
            row: vec![0.0; w],
            columns: fading(w, step, width, room),
            rows: fading(h, step, height, room),
            radii,
        }
    }

    /// Blur what was drawn into the small mask; `strength` is how bright the
    /// light is.
    pub fn blur(&mut self, strength: f32) {
        let (w, h) = (self.mask.width, self.mask.height);
        for (light, &cover) in self.tight.iter_mut().zip(&self.mask.cover) {
            *light = f32::from(cover);
        }
        for _ in 0..2 {
            across(&self.tight, &mut self.spare, w, self.radii[0]);
            down(
                &self.spare,
                &mut self.tight,
                &mut self.sums,
                (w, h),
                self.radii[0],
            );
        }
        self.wide.copy_from_slice(&self.tight);
        for _ in 0..2 {
            across(&self.wide, &mut self.spare, w, self.radii[1]);
            down(
                &self.spare,
                &mut self.wide,
                &mut self.sums,
                (w, h),
                self.radii[1],
            );
        }
        let (near, far) = (0.55 * strength, 0.95 * strength);
        let rows = self
            .tight
            .chunks_exact_mut(w)
            .zip(self.wide.chunks_exact(w));
        for ((tight, wide), &row) in rows.zip(&self.rows) {
            for ((light, &wide), &column) in tight.iter_mut().zip(wide).zip(&self.columns) {
                // Never brighter than the shape, however many are close.
                let sum = (*light * near + wide * far) / 255.0;
                *light = 255.0 * sum / (1.0 + sum * 0.45) * row * column;
            }
        }
    }

    /// The light of the row `y` of the picture, into `light`, for the columns
    /// of `area`.
    pub fn light(&mut self, y: usize, area: Area, light: &mut [f32]) {
        let (w, step) = (self.mask.width, self.step as f32);
        let at = ((y as f32 + 0.5) / step - 0.5).max(0.0);
        let (above, between) = (at as usize, at.fract());
        let rows = self.tight[above * w..].split_at(w);
        for ((small, &a), &b) in self.row.iter_mut().zip(rows.0).zip(rows.1) {
            *small = a + (b - a) * between;
        }
        // From one small pixel to the next in equal steps.
        let mut x = area.x0;
        while x < area.x1 {
            let at = ((x as f32 + 0.5) / step - 0.5).max(0.0);
            let left = at as usize;
            let (from, to) = (self.row[left], self.row[left + 1]);
            let next = (((left as f32 + 1.5) * step - 0.5).ceil() as usize).clamp(x + 1, area.x1);
            let slope = (to - from) / step;
            let start = from + (at - left as f32) * (to - from);
            for (light, &n) in light[x..next].iter_mut().zip(&RAMP) {
                *light = start + slope * n;
            }
            x = next;
        }
    }
}

/// The mean of the `2 * radius + 1` pixels around each, along the rows.
fn across(from: &[f32], to: &mut [f32], width: usize, radius: usize) {
    let part = 1.0 / (2 * radius + 1) as f32;
    for (from, to) in from.chunks_exact(width).zip(to.chunks_exact_mut(width)) {
        let mut sum: f32 = from.iter().take(radius).sum();
        for x in 0..width {
            sum += from.get(x + radius).copied().unwrap_or(0.0);
            to[x] = sum * part;
            if x >= radius {
                sum -= from[x - radius];
            }
        }
    }
}

/// The same along the columns, a whole row at a time.
fn down(
    from: &[f32],
    to: &mut [f32],
    sums: &mut [f32],
    (width, height): (usize, usize),
    radius: usize,
) {
    let part = 1.0 / (2 * radius + 1) as f32;
    let row = |y: usize| &from[y * width..][..width];
    sums.fill(0.0);
    for y in 0..radius.min(height) {
        for (sum, &light) in sums.iter_mut().zip(row(y)) {
            *sum += light;
        }
    }
    for y in 0..height {
        if y + radius < height {
            for (sum, &light) in sums.iter_mut().zip(row(y + radius)) {
                *sum += light;
            }
        }
        for (to, &sum) in to[y * width..][..width].iter_mut().zip(sums.iter()) {
            *to = sum * part;
        }
        if y >= radius {
            for (sum, &light) in sums.iter_mut().zip(row(y - radius)) {
                *sum -= light;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_light_is_round_and_dies_before_the_edges() {
        let mut glow = Glow::new(300, 200, 1.0);
        glow.mask.bar((140.0, 90.0), (160.0, 110.0), 10.0, 1.0);
        glow.blur(1.0);
        let whole = Area {
            x0: 0,
            y0: 0,
            x1: 300,
            y1: 200,
        };
        let mut picture = vec![vec![0.0; 300]; 200];
        for (y, row) in picture.iter_mut().enumerate() {
            glow.light(y, whole, row);
        }
        let right = picture[100][175];
        assert!(right > 8.0, "{right}");
        for other in [picture[100][124], picture[75][150], picture[124][150]] {
            assert!((right - other).abs() < right * 0.15, "{right} and {other}");
        }
        for row in &picture {
            assert!(row[0] < 0.5 && row[299] < 0.5);
        }
        assert!(picture[0].iter().chain(&picture[199]).all(|&l| l < 0.5));
    }
}
