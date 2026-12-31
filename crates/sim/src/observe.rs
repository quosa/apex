//! What a driver sees. This is the only place where an observation is built.
use core::f64::consts::PI;

use crate::{
    CarSpec, CarState, Track,
    contact::{cast, dot},
};

pub const RAY_COUNT: usize = 13;
/// Metres. A ray that hits nothing closer reports this.
pub const RAY_RANGE: f64 = 120.0;
/// Radians from the car's nose, from right to left. Tighter toward the front.
pub const RAY_ANGLES: [f64; RAY_COUNT] = {
    let mut angles = [
        -100.0, -70.0, -45.0, -30.0, -18.0, -8.0, 0.0, 8.0, 18.0, 30.0, 45.0, 70.0, 100.0,
    ];
    let mut i = 0;
    while i < RAY_COUNT {
        angles[i] = angles[i] * PI / 180.0;
        i += 1;
    }
    angles
};

/// What a car sees when it is alone: the rays, then speed, steering angle and the share of
/// grip in use.
pub const SOLO_SIZE: usize = RAY_COUNT + 3;
/// Then for each ray how near the closest car is, and how fast the gap closes.
pub const OBSERVATION_SIZE: usize = SOLO_SIZE + 2 * RAY_COUNT;
/// Metres. Cars further away are not seen.
pub const CAR_RANGE: f64 = 60.0;
/// m/s that counts as 1 in the observation.
pub const SPEED_SCALE: f64 = 50.0;

/// Metres to the nearest track edge along each of `RAY_ANGLES`.
pub fn rays(track: &Track, state: &CarState) -> [f64; RAY_COUNT] {
    RAY_ANGLES.map(|angle| {
        let angle = state.heading + angle;
        track.cast(
            [state.x, state.y],
            [libm::cos(angle), libm::sin(angle)],
            RAY_RANGE,
        )
    })
}

/// Rays pass over cars to the edge of the road, so `others` only changes the last 26 numbers.
/// Those are 0 where no car is seen.
pub fn observe<'a>(
    track: &Track,
    state: &CarState,
    spec: &CarSpec,
    others: impl Iterator<Item = (&'a CarState, &'a CarSpec)>,
) -> [f32; OBSERVATION_SIZE] {
    let mut seen = [0.0; OBSERVATION_SIZE];
    for (value, distance) in seen.iter_mut().zip(rays(track, state)) {
        *value = (distance / RAY_RANGE) as f32;
    }
    seen[RAY_COUNT] = (state.speed / SPEED_SCALE) as f32;
    seen[RAY_COUNT + 1] = (state.steer / spec.max_steer) as f32;
    seen[RAY_COUNT + 2] = state.grip_used(spec) as f32;

    let from = [state.x, state.y];
    let velocity = |car: &CarState| {
        [
            car.speed * libm::cos(car.heading),
            car.speed * libm::sin(car.heading),
        ]
    };
    let own = velocity(state);
    let mut nearest = [CAR_RANGE; RAY_COUNT];
    for (other, other_spec) in others {
        let between = [other.x - state.x, other.y - state.y];
        let reach = CAR_RANGE + other_spec.length;
        if dot(between, between) > reach * reach {
            continue;
        }
        let theirs = velocity(other);
        for (i, angle) in RAY_ANGLES.into_iter().enumerate() {
            let angle = state.heading + angle;
            let direction = [libm::cos(angle), libm::sin(angle)];
            let distance = cast(other, other_spec, from, direction, nearest[i]);
            if distance < nearest[i] {
                nearest[i] = distance;
                let closing = dot(own, direction) - dot(theirs, direction);
                seen[SOLO_SIZE + i] = (1.0 - distance / CAR_RANGE) as f32;
                seen[SOLO_SIZE + RAY_COUNT + i] = (closing / SPEED_SCALE) as f32;
            }
        }
    }
    seen
}
