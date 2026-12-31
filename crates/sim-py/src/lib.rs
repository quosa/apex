//! Python binding. Translation only; behaviour belongs in `apex-sim`.
use ::apex_sim::{CarSpec, Crowd, Policy, Track, World, drive_lap, rule_based};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

mod gym;
mod pack;

type CrowdResult = (u32, Vec<f64>, Vec<u32>);

#[pymodule(name = "apex_sim")]
mod module {
    use super::*;

    #[pymodule_export]
    use super::gym::{Gym, policy_mean, rule_based_batch};

    #[pymodule_export]
    use super::pack::{PackGym, drive_races};

    #[pymodule_export]
    const SIM_VERSION: u32 = ::apex_sim::SIM_VERSION;
    #[pymodule_export]
    const TICKS_PER_SECOND: u32 = ::apex_sim::TICKS_PER_SECOND;
    #[pymodule_export]
    const TICKS_PER_DECISION: u32 = ::apex_sim::TICKS_PER_DECISION;
    #[pymodule_export]
    const LAP_LIMIT: u32 = ::apex_sim::LAP_LIMIT;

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

    /// Lets a crowd drive on a track, `None` for the circuit, until it is over. Returns the ticks this took,
    /// how much of a lap each car drove and the ticks of its first lap, or 0.
    #[pyfunction]
    fn drive_crowd(
        track: Option<u32>,
        policy: Vec<f32>,
        cars: usize,
        seed: u64,
    ) -> PyResult<CrowdResult> {
        let policy =
            Policy::new(policy).ok_or_else(|| PyValueError::new_err("not a valid policy"))?;
        let track = track.map_or_else(Track::circuit, Track::generate);
        let mut crowd = Crowd::new(track, policy, cars, seed);
        while !crowd.over() {
            crowd.tick();
        }
        let world = crowd.world();
        let first = |car: &::apex_sim::Car| car.laps.first().copied().unwrap_or(0);
        let laps = world.cars().iter().map(first).collect();
        Ok((world.now(), crowd.reached(), laps))
    }

    /// Ticks the rule-based driver needs for a lap from a standing start, or None if it fails.
    #[pyfunction]
    fn rule_lap(seed: u32) -> Option<u32> {
        drive_lap(Track::generate(seed), CarSpec::default(), rule_based)
    }
}
