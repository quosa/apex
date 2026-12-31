//! What a driver sees. This is the only place where an observation is built.
use core::f64::consts::PI;

use crate::{CarSpec, CarState, Track};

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

/// The rays, then speed, steering angle and the share of grip in use.
pub const OBSERVATION_SIZE: usize = RAY_COUNT + 3;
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

pub fn observe(track: &Track, state: &CarState, spec: &CarSpec) -> [f32; OBSERVATION_SIZE] {
    let mut seen = [0.0; OBSERVATION_SIZE];
    for (value, distance) in seen.iter_mut().zip(rays(track, state)) {
        *value = (distance / RAY_RANGE) as f32;
    }
    seen[RAY_COUNT] = (state.speed / SPEED_SCALE) as f32;
    seen[RAY_COUNT + 1] = (state.steer / spec.max_steer) as f32;
    seen[RAY_COUNT + 2] = state.grip_used(spec) as f32;
    seen
}
