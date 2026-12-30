//! Python binding. Translation only; behaviour belongs in `apex-sim`.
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
}
