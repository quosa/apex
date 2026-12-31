mod generate;
mod grid;

use alloc::vec::Vec;

use crate::Hasher;
use grid::{Grid, hit};

pub const TRACK_POINTS: usize = 256;
/// Metres from the centreline to each edge.
pub const HALF_WIDTH: f64 = 6.0;

/// How many points to each side of the last known position `project` looks at. A search
/// of the whole track could jump to a neighbouring stretch at a hairpin.
const WINDOW: isize = 6;
const SAMPLES_PER_CURVE: usize = 60;

/// The hand-drawn circuit, as control points in metres. It starts at the first point,
/// on a straight.
const CIRCUIT: [[f64; 2]; 16] = [
    [-10.0, -90.0],
    [40.0, -90.0],
    [90.0, -86.0],
    [135.0, -60.0],
    [140.0, -5.0],
    [95.0, 15.0],
    [70.0, 50.0],
    [95.0, 95.0],
    [60.0, 125.0],
    [10.0, 100.0],
    [-15.0, 40.0],
    [-65.0, 25.0],
    [-105.0, 65.0],
    [-150.0, 40.0],
    [-135.0, -50.0],
    [-70.0, -90.0],
];

/// A closed centreline of evenly spaced points, with an edge on each side.
#[derive(Clone, Debug)]
pub struct Track {
    pub centre: Vec<[f64; 2]>,
    pub tangent: Vec<[f64; 2]>,
    pub left: Vec<[f64; 2]>,
    pub right: Vec<[f64; 2]>,
    pub length: f64,
    grid: Grid,
}

/// A position relative to the nearest centreline point.
#[derive(Clone, Copy, Debug)]
pub struct Projection {
    pub index: usize,
    /// Metres past that point, in the driving direction.
    pub along: f64,
    /// Metres to the left of the centreline.
    pub lateral: f64,
}

impl Track {
    pub fn circuit() -> Self {
        Self::from_control_points(&CIRCUIT)
    }

    /// Smooths the control points with a Catmull-Rom spline and spaces the result evenly.
    pub fn from_control_points(control: &[[f64; 2]]) -> Self {
        let curve = catmull_rom(control);
        let (centre, length) = space_evenly(&curve);
        Self::from_centreline(centre, length)
    }

    fn from_centreline(centre: Vec<[f64; 2]>, length: f64) -> Self {
        let n = centre.len();
        let tangent: Vec<_> = (0..n)
            .map(|i| {
                let (before, after) = (centre[(i + n - 1) % n], centre[(i + 1) % n]);
                let (dx, dy) = (after[0] - before[0], after[1] - before[1]);
                let size = distance(before, after);
                [dx / size, dy / size]
            })
            .collect();
        let edge = |offset: f64| {
            let shift =
                |(c, t): (&[f64; 2], &[f64; 2])| [c[0] - t[1] * offset, c[1] + t[0] * offset];
            centre.iter().zip(&tangent).map(shift).collect()
        };
        let (left, right): (Vec<_>, Vec<_>) = (edge(HALF_WIDTH), edge(-HALF_WIDTH));
        Self {
            grid: Grid::new([&left, &right]),
            left,
            right,
            centre,
            tangent,
            length,
        }
    }

    /// Equal hashes mean bit-identical tracks. Everything else follows from the centreline.
    pub fn hash(&self) -> u64 {
        let mut hash = Hasher::default();
        hash.f64(self.length);
        for &value in self.centre.as_flattened() {
            hash.f64(value);
        }
        hash.finish()
    }

    /// Metres from a point to the nearest edge in `direction`, a unit vector, or `range`
    /// if nothing is closer.
    pub fn cast(&self, from: [f64; 2], direction: [f64; 2], range: f64) -> f64 {
        self.grid
            .cast(from, direction, range)
            .unwrap_or_else(|| self.cast_all(from, direction, range))
    }

    /// The same as `cast`, but tests every segment. Slow, and simple enough to trust.
    pub fn cast_all(&self, from: [f64; 2], direction: [f64; 2], range: f64) -> f64 {
        let mut nearest = range;
        for edge in [&self.left, &self.right] {
            for (i, &to) in edge.iter().enumerate() {
                let segment = [edge[(i + edge.len() - 1) % edge.len()], to];
                nearest = hit(&segment, from, direction, nearest);
            }
        }
        nearest
    }

    /// Metres between two neighbouring points.
    pub fn spacing(&self) -> f64 {
        self.length / self.centre.len() as f64
    }

    /// Finds the nearest centreline point, looking only close to the point `near`.
    pub fn project(&self, [x, y]: [f64; 2], near: usize) -> Projection {
        let n = self.centre.len() as isize;
        let mut index = near;
        let mut best = f64::INFINITY;
        for offset in -WINDOW..=WINDOW {
            let i = (near as isize + offset).rem_euclid(n) as usize;
            let (dx, dy) = (self.centre[i][0] - x, self.centre[i][1] - y);
            let squared = dx * dx + dy * dy;
            if squared < best {
                (best, index) = (squared, i);
            }
        }
        let ([cx, cy], [tx, ty]) = (self.centre[index], self.tangent[index]);
        let (dx, dy) = (x - cx, y - cy);
        Projection {
            index,
            along: dx * tx + dy * ty,
            lateral: dy * tx - dx * ty,
        }
    }

    /// Metres driven along the centreline between two nearby positions.
    pub fn progress(&self, from: Projection, to: Projection) -> f64 {
        let n = self.centre.len() as isize;
        let mut points = to.index as isize - from.index as isize;
        if points > n / 2 {
            points -= n;
        } else if points < -n / 2 {
            points += n;
        }
        points as f64 * self.spacing() + to.along - from.along
    }
}

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    libm::sqrt(dx * dx + dy * dy)
}

fn catmull_rom(control: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let n = control.len();
    let mut curve = Vec::with_capacity(n * SAMPLES_PER_CURVE);
    for i in 0..n {
        let p = [i + n - 1, i, i + 1, i + 2].map(|j| control[j % n]);
        for sample in 0..SAMPLES_PER_CURVE {
            let t = sample as f64 / SAMPLES_PER_CURVE as f64;
            curve.push([0, 1].map(|axis| {
                let [a, b, c, d] = p.map(|point| point[axis]);
                0.5 * (2.0 * b
                    + (c - a) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                    + (3.0 * b - a - 3.0 * c + d) * t * t * t)
            }));
        }
    }
    curve
}

/// Returns `TRACK_POINTS` points at equal distances along the closed curve, and its length.
fn space_evenly(curve: &[[f64; 2]]) -> (Vec<[f64; 2]>, f64) {
    let next = |i: usize| curve[(i + 1) % curve.len()];
    let length: f64 = (0..curve.len()).map(|i| distance(curve[i], next(i))).sum();

    let mut points = Vec::with_capacity(TRACK_POINTS);
    let (mut i, mut start) = (0, 0.0);
    let mut size = distance(curve[0], next(0));
    for k in 0..TRACK_POINTS {
        let wanted = length * k as f64 / TRACK_POINTS as f64;
        while start + size < wanted {
            start += size;
            i += 1;
            size = distance(curve[i], next(i));
        }
        let share = (wanted - start) / size;
        let (a, b) = (curve[i], next(i));
        points.push([a[0] + (b[0] - a[0]) * share, a[1] + (b[1] - a[1]) * share]);
    }
    (points, length)
}
