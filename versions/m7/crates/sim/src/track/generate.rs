use alloc::vec::Vec;
use core::f64::consts::TAU;

use super::{HALF_WIDTH, Track, distance};
use crate::Rng;

const MIN_RADIUS: f64 = 10.0;
/// Free ground between two stretches of road, in metres.
const MIN_GAP: f64 = 4.0;
/// Points closer than this along the road are neighbours, not separate stretches.
const NEIGHBOURS: f64 = 45.0;
/// Metres of road ahead of the start line that should be as straight as possible.
const START_STRAIGHT: f64 = 50.0;

impl Track {
    /// A random track. The same seed always gives the same track.
    pub fn generate(seed: u32) -> Self {
        let mut rng = Rng::new(seed.into());
        loop {
            let track = Self::from_control_points(&control_points(&mut rng));
            if track
                .turns()
                .all(|turn| track.spacing() / turn >= MIN_RADIUS)
                && !track.overlaps()
            {
                return track.with_straight_start();
            }
        }
    }

    /// The bend at each point, in radians, never negative. It compares the segments on
    /// both sides; the tangents are smoothed and would hide a sharp kink.
    fn turns(&self) -> impl Iterator<Item = f64> + '_ {
        let n = self.centre.len();
        (0..n).map(move |i| {
            let [a, b, c] = [i + n - 1, i, i + 1].map(|j| self.centre[j % n]);
            let ([px, py], [qx, qy]) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
            libm::fabs(libm::atan2(px * qy - py * qx, px * qx + py * qy))
        })
    }

    fn overlaps(&self) -> bool {
        let n = self.centre.len();
        (0..n).any(|i| {
            (0..i).any(|j| {
                let along = (i - j).min(n - (i - j)) as f64 * self.spacing();
                along > NEIGHBOURS
                    && distance(self.centre[i], self.centre[j]) < 2.0 * HALF_WIDTH + MIN_GAP
            })
        })
    }

    /// Moves the start line to where the road ahead turns least.
    fn with_straight_start(self) -> Self {
        let n = self.centre.len();
        let turns: Vec<f64> = self.turns().collect();
        let ahead = (START_STRAIGHT / self.spacing()) as usize;
        let bend = |start: usize| -> f64 { (0..=ahead).map(|k| turns[(start + k) % n]).sum() };
        let start = (0..n)
            .min_by(|&a, &b| bend(a).total_cmp(&bend(b)))
            .unwrap_or(0);

        let mut centre = self.centre;
        centre.rotate_left(start);
        Self::from_centreline(centre, self.length)
    }
}

/// 9 to 14 points around a circle, at radius 60 to 190 m, in either direction.
fn control_points(rng: &mut Rng) -> Vec<[f64; 2]> {
    let n = 9 + (rng.next_u64() % 6) as usize;
    let mut points: Vec<_> = (0..n)
        .map(|i| {
            let angle = (i as f64 + rng.uniform(-0.3, 0.3)) * TAU / n as f64;
            let radius = rng.uniform(60.0, 190.0);
            [radius * libm::cos(angle), radius * libm::sin(angle)]
        })
        .collect();
    if rng.uniform(0.0, 1.0) < 0.5 {
        points.reverse();
    }
    points
}
