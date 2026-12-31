//! Python binding. Translation only; behaviour belongs in `apex-sim`.
use ::apex_sim::{CarSpec, Track, World, drive_lap, rule_based};
use pyo3::prelude::*;

#[pymodule(name = "apex_sim")]
mod module {
    use super::*;

    #[pymodule_export]
    const SIM_VERSION: u32 = ::apex_sim::SIM_VERSION;

    #[pyfunction]
    fn fingerprint(seed: u32, rounds: u32) -> String {
        format!("{:016x}", ::apex_sim::fingerprint(seed, rounds))
    }

    /// Drives a recorded lap. Returns the state hash and the ticks of each lap.
    #[pyfunction]
    fn replay(actions: Vec<f32>, ticks: u32) -> (String, Vec<u32>) {
        let spec = CarSpec::default();
        let world = ::apex_sim::replay(Track::circuit(), spec, &actions, ticks);
        (
            format!("{:016x}", world.hash()),
            world.cars()[0].laps.clone(),
        )
    }

    /// The hash of a generated track, and what a car sees on its start line.
    #[pyfunction]
    fn generated_track(seed: u32) -> (String, Vec<f32>) {
        let world = World::new(Track::generate(seed), CarSpec::default());
        let hash = format!("{:016x}", world.track().hash());
        (hash, world.observe(0).to_vec())
    }

    /// Ticks the rule-based driver needs for a lap from a standing start, or None if it fails.
    #[pyfunction]
    fn rule_lap(seed: u32) -> Option<u32> {
        drive_lap(Track::generate(seed), CarSpec::default(), rule_based)
    }
}
