//! Browser binding. Translation only; behaviour belongs in `apex-sim`.
use wasm_bindgen::prelude::*;

#[wasm_bindgen(js_name = simVersion)]
pub fn sim_version() -> u32 {
    apex_sim::SIM_VERSION
}

/// Hashes cross to JavaScript as text, since a number there cannot hold 64 bits.
#[wasm_bindgen]
pub fn fingerprint(seed: u32, rounds: u32) -> String {
    format!("{:016x}", apex_sim::fingerprint(seed, rounds))
}
