//! Python binding. Translation only; behaviour belongs in `apex-sim`.
use ::apex_sim::{CarSpec, Track};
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
}
