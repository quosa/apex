import cases from "../../fixtures/fingerprint.json";
import { loadSim } from "./sim";

const app = document.querySelector<HTMLElement>("#app")!;

try {
  const sim = await loadSim();
  const rows = cases.map(({ seed, rounds, hash }) => {
    const ok = sim.fingerprint(seed, rounds) === hash;
    return `<tr data-ok="${ok}"><td>${seed}</td><td><code>${hash}</code></td><td>${ok ? "Same" : "Different"}</td></tr>`;
  });
  app.innerHTML = `
    <h1>Apex</h1>
    <p>The simulation runs in this browser. Each row repeats a calculation done by the native build; the results must be identical.</p>
    <table>
      <thead><tr><th>Seed</th><th>Native result</th><th>This browser</th></tr></thead>
      <tbody>${rows.join("")}</tbody>
    </table>
    <p>Simulation version ${sim.version}</p>`;
} catch (error) {
  app.textContent = `The simulation could not start: ${error}`;
}
