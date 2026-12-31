//! What happens when two cars touch. A car always moves the way it points, so a hit
//! changes its place and its speed, but never turns it.
//!
//! The car that is to blame takes the whole hit, and the other drives on as if nothing had
//! happened. If they shared it, as real cars do, a push from behind would throw careful
//! drivers off the road and cost the careless ones little.
use crate::{CarSpec, CarState};

/// Share of the closing speed that is left, the other way round, after a hit.
const BOUNCE: f64 = 0.2;

pub(crate) struct Hit {
    /// Metres per second at which the cars came together.
    pub speed: f64,
    /// Whether the first car did more to close the gap than the second.
    pub first_to_blame: bool,
}

/// Moves the car that is to blame out of the other if they overlap. Returns the hit if they
/// were moving towards each other.
pub(crate) fn collide(
    a: &mut CarState,
    a_spec: &CarSpec,
    b: &mut CarState,
    b_spec: &CarSpec,
) -> Option<Hit> {
    let between = [b.x - a.x, b.y - a.y];
    let reach = 0.5 * (a_spec.length + a_spec.width + b_spec.length + b_spec.width);
    if dot(between, between) > reach * reach {
        return None;
    }

    // Two rectangles are apart if they are apart along one of their four sides.
    let (a_sides, b_sides) = (sides(a), sides(b));
    let mut depth = f64::INFINITY;
    let mut normal = [0.0; 2];
    for axis in [a_sides[0], a_sides[1], b_sides[0], b_sides[1]] {
        let gap = dot(between, axis);
        let overlap =
            half_size(a_spec, a_sides, axis) + half_size(b_spec, b_sides, axis) - libm::fabs(gap);
        if overlap <= 0.0 {
            return None;
        }
        if overlap < depth {
            depth = overlap;
            // Points from the first car to the second.
            normal = if gap < 0.0 { axis.map(|v| -v) } else { axis };
        }
    }

    let a_part = a.speed * dot(a_sides[0], normal);
    let b_part = -b.speed * dot(b_sides[0], normal);
    let first_to_blame = a_part >= b_part;
    let (guilty, side, away) = if first_to_blame {
        (a, a_sides[0], normal.map(|v| -v))
    } else {
        (b, b_sides[0], normal)
    };
    guilty.x += depth * away[0];
    guilty.y += depth * away[1];
    let speed = a_part + b_part;
    if speed <= 0.0 {
        return None;
    }
    let change = (1.0 + BOUNCE) * speed * dot(side, away);
    guilty.speed = (guilty.speed + change).max(0.0);
    Some(Hit {
        speed,
        first_to_blame,
    })
}

/// Metres from `from` to the car along `direction`, a unit vector, or `range` if it is
/// not in the way.
pub(crate) fn cast(
    car: &CarState,
    spec: &CarSpec,
    from: [f64; 2],
    direction: [f64; 2],
    range: f64,
) -> f64 {
    let between = [from[0] - car.x, from[1] - car.y];
    let (mut enter, mut leave) = (0.0, range);
    for (side, half) in sides(car)
        .into_iter()
        .zip([0.5 * spec.length, 0.5 * spec.width])
    {
        let (place, slope) = (dot(between, side), dot(direction, side));
        if libm::fabs(slope) < 1e-12 {
            if libm::fabs(place) > half {
                return range;
            }
            continue;
        }
        let (one, other) = ((-half - place) / slope, (half - place) / slope);
        enter = one.min(other).max(enter);
        leave = one.max(other).min(leave);
    }
    if enter <= leave { enter } else { range }
}

/// Unit vectors along the car and to its left.
fn sides(car: &CarState) -> [[f64; 2]; 2] {
    let (sin, cos) = (libm::sin(car.heading), libm::cos(car.heading));
    [[cos, sin], [-sin, cos]]
}

fn half_size(spec: &CarSpec, sides: [[f64; 2]; 2], axis: [f64; 2]) -> f64 {
    0.5 * (spec.length * libm::fabs(dot(sides[0], axis))
        + spec.width * libm::fabs(dot(sides[1], axis)))
}

pub(crate) fn dot(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
