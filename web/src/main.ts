import { driveScreen } from "./screens/drive";
import { loadSim } from "./sim";

const app = document.querySelector<HTMLElement>("#app")!;

// Safari zooms on pinch and double tap even where touch-action forbids it.
for (const name of ["gesturestart", "dblclick"]) {
  document.addEventListener(name, (event) => event.preventDefault());
}

try {
  const sim = await loadSim();
  const screen = driveScreen(app, sim);
  Object.assign(window, { apex: { sim, ...screen } });
} catch (error) {
  app.textContent = `The game could not start: ${error}`;
}
