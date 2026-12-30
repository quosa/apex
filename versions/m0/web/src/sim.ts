// The only file that touches the wasm module.
import init, { fingerprint, simVersion } from "../pkg/apex_sim_wasm.js";

export async function loadSim() {
  await init();
  return { fingerprint, version: simVersion() };
}

export type Sim = Awaited<ReturnType<typeof loadSim>>;
