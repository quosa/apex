//! Drivers that turn an observation into an action. They get nothing else, so they
//! see exactly what a learned driver sees.
use crate::{Action, OBSERVATION_SIZE, RAY_ANGLES, RAY_COUNT, RAY_RANGE, SPEED_SCALE};

/// Drives without having learned anything: heads for the open road and brakes for
/// what is straight ahead.
pub fn rule_based(seen: &[f32; OBSERVATION_SIZE]) -> Action {
    let distance = |ray: usize| f64::from(seen[ray]) * RAY_RANGE;

    // The average ray direction, weighted by distance squared. The outermost rays
    // point backwards and are left out.
    let (mut sum, mut weights) = (0.0, 0.0);
    for (ray, angle) in RAY_ANGLES.iter().enumerate().take(RAY_COUNT - 1).skip(1) {
        let weight = distance(ray) * distance(ray);
        sum += weight * angle;
        weights += weight;
    }
    let direction = if weights > 0.0 { sum / weights } else { 0.0 };

    // The speed from which 9 m/s² of braking gets down to 8 m/s with 6 m to spare.
    let front = RAY_COUNT / 2;
    let ahead = distance(front - 1)
        .min(distance(front))
        .min(distance(front + 1));
    let target = libm::sqrt(18.0 * (ahead - 6.0).max(0.0) + 64.0);
    let speed = f64::from(seen[RAY_COUNT]) * SPEED_SCALE;

    Action::new((2.5 * direction) as f32, (0.5 * (target - speed)) as f32)
}
