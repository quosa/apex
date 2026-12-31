import { driveScreen } from "./screens/drive";
import { learnScreen } from "./screens/learn";
import { loadSim } from "./sim";

const app = document.querySelector<HTMLElement>("#app")!;

// Safari zooms on pinch and double tap even where touch-action forbids it.
for (const name of ["gesturestart", "dblclick"]) {
  document.addEventListener(name, (event) => event.preventDefault());
}

try {
  const sim = await loadSim();
  const learning = () => /^#learn\b/.test(location.hash);
  // A screen lives as long as the page, so going to the other one loads the page again.
  const wasLearning = learning();
  addEventListener("hashchange", () => learning() !== wasLearning && location.reload());
  const screen = wasLearning ? await learnScreen(app, sim) : driveScreen(app, sim);
  Object.assign(window, { apex: { sim, ...screen } });
} catch (error) {
  app.textContent = `The game could not start: ${error}`;
}
