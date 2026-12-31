import { driveScreen } from "./screens/drive";
import { learnScreen } from "./screens/learn";
import { packScreen } from "./screens/pack";
import { loadSim } from "./sim";

const app = document.querySelector<HTMLElement>("#app")!;

// Safari zooms on pinch and double tap even where touch-action forbids it.
for (const name of ["gesturestart", "dblclick"]) {
  document.addEventListener(name, (event) => event.preventDefault());
}

try {
  const sim = await loadSim();
  const wanted = () => /^#(learn|pack)\b/.exec(location.hash)?.[1] as "learn" | "pack" | undefined ?? "drive";
  // A screen lives as long as the page, so going to the other one loads the page again.
  const now = wanted();
  addEventListener("hashchange", () => wanted() !== now && location.reload());
  const screen = await { drive: driveScreen, learn: learnScreen, pack: packScreen }[now](app, sim);
  Object.assign(window, { apex: { sim, ...screen } });
} catch (error) {
  app.textContent = `The game could not start: ${error}`;
}
