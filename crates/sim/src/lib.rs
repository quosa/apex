//! The simulation. It is `no_std` on purpose: there is no clock, file or global
//! random generator to reach for, and sin, cos and tan can only come from `libm`,
//! which gives the same bits in the native and WebAssembly builds.
#![no_std]
#![forbid(unsafe_code)]

mod hash;

pub use hash::{Hasher, fingerprint};

/// Bump when the observation, the action or the physics changes.
/// Older policy files and replays are then invalid.
pub const SIM_VERSION: u32 = 1;
