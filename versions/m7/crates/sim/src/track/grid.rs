//! A grid over the track edges, so a ray only tests the few segments it passes.
use alloc::{vec, vec::Vec};

const CELL: f64 = 8.0;
/// Segments also count for a cell they come this close to, so that rounding
/// can never place a hit in a cell that does not list its segment.
const MARGIN: f64 = 1e-3;

/// The two ends of a piece of track edge.
pub(crate) type Segment = [[f64; 2]; 2];

#[derive(Clone, Debug)]
pub(crate) struct Grid {
    origin: [f64; 2],
    columns: usize,
    rows: usize,
    /// The segments of cell `i` are `segments[starts[i]..starts[i + 1]]`.
    starts: Vec<u32>,
    segments: Vec<Segment>,
}

impl Grid {
    pub(crate) fn new(edges: [&[[f64; 2]]; 2]) -> Self {
        let points = || edges.into_iter().flatten();
        let low = |axis: usize| points().map(|p| p[axis]).fold(f64::INFINITY, f64::min) - CELL;
        let high = |axis: usize| points().map(|p| p[axis]).fold(f64::NEG_INFINITY, f64::max) + CELL;
        let origin = [low(0), low(1)];
        let [columns, rows] = [0, 1].map(|axis| ((high(axis) - origin[axis]) / CELL) as usize + 1);

        let mut cells = vec![Vec::new(); columns * rows];
        for edge in edges {
            for (i, &to) in edge.iter().enumerate() {
                let from = edge[(i + edge.len() - 1) % edge.len()];
                let range = |axis: usize| {
                    let cell = |value: f64| ((value - origin[axis]) / CELL) as usize;
                    let (a, b) = (from[axis], to[axis]);
                    cell(a.min(b) - MARGIN)..=cell(a.max(b) + MARGIN)
                };
                for row in range(1) {
                    for column in range(0) {
                        cells[row * columns + column].push([from, to]);
                    }
                }
            }
        }

        let mut starts = vec![0];
        let mut segments = Vec::new();
        for cell in cells {
            segments.extend(cell);
            starts.push(segments.len() as u32);
        }
        Self {
            origin,
            columns,
            rows,
            starts,
            segments,
        }
    }

    /// Distance along the ray to the nearest segment, or `range` if none is closer.
    /// Returns `None` for a ray that starts outside the grid.
    pub(crate) fn cast(&self, from: [f64; 2], direction: [f64; 2], range: f64) -> Option<f64> {
        let sizes = [self.columns as isize, self.rows as isize];
        let mut cell = [0; 2];
        let mut step = [0; 2];
        // Distance along the ray to the next cell border, and between two borders.
        let mut border = [f64::INFINITY; 2];
        let mut width = [f64::INFINITY; 2];
        for axis in 0..2 {
            let place = (from[axis] - self.origin[axis]) / CELL;
            if !(place >= 0.0 && place < sizes[axis] as f64) {
                return None;
            }
            cell[axis] = place as isize;
            let inside = place - cell[axis] as f64;
            if direction[axis] > 0.0 {
                step[axis] = 1;
                width[axis] = CELL / direction[axis];
                border[axis] = (1.0 - inside) * width[axis];
            } else if direction[axis] < 0.0 {
                step[axis] = -1;
                width[axis] = -CELL / direction[axis];
                border[axis] = inside * width[axis];
            }
        }

        let mut nearest = range;
        loop {
            let i = cell[1] as usize * self.columns + cell[0] as usize;
            let listed = self.starts[i] as usize..self.starts[i + 1] as usize;
            for segment in &self.segments[listed] {
                nearest = hit(segment, from, direction, nearest);
            }
            let axis = usize::from(border[1] < border[0]);
            if nearest <= border[axis] {
                return Some(nearest);
            }
            cell[axis] += step[axis];
            border[axis] += width[axis];
            if cell[axis] < 0 || cell[axis] >= sizes[axis] {
                return Some(nearest);
            }
        }
    }
}

/// The distance along the ray to `segment` if that is below `nearest`, otherwise `nearest`.
pub(crate) fn hit(segment: &Segment, [x, y]: [f64; 2], [dx, dy]: [f64; 2], nearest: f64) -> f64 {
    let [from, to] = segment;
    let (ax, ay) = (from[0] - x, from[1] - y);
    let (ex, ey) = (to[0] - from[0], to[1] - from[1]);
    let across = dx * ey - dy * ex;
    if libm::fabs(across) < 1e-12 {
        return nearest; // Parallel to the ray.
    }
    let along_ray = (ax * ey - ay * ex) / across;
    let along_edge = (ax * dy - ay * dx) / across;
    if (0.0..nearest).contains(&along_ray) && (0.0..=1.0).contains(&along_edge) {
        along_ray
    } else {
        nearest
    }
}
