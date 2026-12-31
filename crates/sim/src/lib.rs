//! The simulation. It is `no_std` on purpose: there is no clock, file or global
//! random generator to reach for, and sin, cos and tan can only come from `libm`,
//! which gives the same bits in the native and WebAssembly builds.
//!
//! Units are metres, seconds and radians. x points right, y points up, and angles
//! grow counter-clockwise, so positive steering turns left.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod assist;
mod car;
mod contact;
mod crowd;
mod drivers;
mod hash;
mod observe;
mod policy;
mod race;
mod rng;
mod track;
mod world;

pub use assist::steer_for_stick;
pub use car::{Action, CarSpec, CarState};
pub use crowd::Crowd;
pub use drivers::rule_based;
pub use hash::{Hasher, fingerprint};
pub use observe::{
    CAR_RANGE, OBSERVATION_SIZE, RAY_ANGLES, RAY_COUNT, RAY_RANGE, SOLO_SIZE, SPEED_SCALE, observe,
    rays,
};
pub use policy::{POLICY_SIZE, Policy, SOLO_POLICY_SIZE};
pub use race::Race;
pub use rng::Rng;
pub use track::{HALF_WIDTH, Projection, TRACK_POINTS, Track};
pub use world::{Car, Status, World, drive_lap, replay};

/// Bump when the observation, the action or the physics changes.
/// Older policy files and replays are then invalid.
pub const SIM_VERSION: u32 = 4;

pub const TICKS_PER_SECOND: u32 = 60;
/// A driver that needs longer than two minutes for a lap has failed.
pub const LAP_LIMIT: u32 = 120 * TICKS_PER_SECOND;
/// Drivers act on every 4th tick, which is 15 times a second.
pub const TICKS_PER_DECISION: u32 = 4;
/// Seconds per tick.
pub const DT: f64 = 1.0 / TICKS_PER_SECOND as f64;
