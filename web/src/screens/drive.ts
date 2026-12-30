import version from "../../../version.json";
import { keyboard } from "../input/keyboard";
import { touch } from "../input/touch";
import type { Controls } from "../input/types";
import { startLoop } from "../loop";
import { Camera, type Screen, wrap } from "../render/camera";
import { drawCar } from "../render/car";
import { Marks } from "../render/marks";
import { minimap } from "../render/minimap";
import { trackPainter } from "../render/track";
import { type CarView, type Game, readCars, readCarSize, readTrack, type Sim } from "../sim";
import template from "./drive.html?raw";

const CAR_COLOUR = "#ffc83d";
/** Every version shares one origin, so the key names the version. */
const BEST_KEY = `apex:${version.id}:best`;

type Phase = "ready" | "driving" | "paused" | "crashed";

export function driveScreen(app: HTMLElement, sim: Sim) {
  app.innerHTML = template;
  const find = <T extends HTMLElement>(name: string) => app.querySelector<T>(`[data-${name}]`)!;
  const canvas = find<HTMLCanvasElement>("canvas");
  const ctx = canvas.getContext("2d", { alpha: false })!;
  const message = find("message");

  let game: Game = sim.newGame();
  const track = readTrack(game);
  const size = readCarSize(game);
  const paintTrack = trackPainter(track);
  const paintMap = minimap(find<HTMLCanvasElement>("map"), track);
  const camera = new Camera();

  let marks = new Marks();
  let now: CarView = readCars(game)[0]!;
  let before = now;
  let phase: Phase = "ready";
  let best = Number(readStored(BEST_KEY)) || null;
  let lapsShown = 0;

  // Input. The page shows touch controls or key hints, whichever was used last.
  const useTouch = (on: boolean) => {
    app.dataset.input = on ? "touch" : "keys";
    showMessage();
  };
  const sources = [keyboard(() => useTouch(false)), touch(app, () => useTouch(true))];
  const controls = (): Controls => {
    const all = sources.map((source) => source.read());
    const strongest = (values: number[]) =>
      values.reduce((a, b) => (Math.abs(b) > Math.abs(a) ? b : a), 0);
    return { stick: strongest(all.map((c) => c.stick)), pedal: strongest(all.map((c) => c.pedal)) };
  };

  function showMessage() {
    const keys = app.dataset.input === "keys";
    const texts: Record<Phase, [string, string]> = {
      ready: [
        "Ready",
        keys ? "Press ↑ to go. ← → steer, ↓ brakes." : "Press Gas to go. Slide your left thumb to steer.",
      ],
      paused: ["Paused", keys ? "Press ↑ to continue." : "Press Gas to continue."],
      crashed: ["Off the track", ""],
      driving: ["", ""],
    };
    const [title, hint] = texts[phase];
    message.hidden = phase === "driving";
    find("title").textContent = title;
    find("hint").textContent = hint;
    find("again").hidden = phase !== "crashed";
  }

  function setPhase(next: Phase) {
    phase = next;
    showMessage();
  }

  function restart() {
    game.free();
    game = sim.newGame();
    marks = new Marks();
    now = before = readCars(game)[0]!;
    lapsShown = 0;
    for (const source of sources) source.release();
    find("last").textContent = "–";
    camera.reset(now, screen);
    setPhase("ready");
  }

  function tick() {
    const { stick, pedal } = controls();
    if ((phase === "ready" || phase === "paused") && pedal > 0) setPhase("driving");
    if (phase !== "driving") return;

    game.control(stick, pedal);
    game.tick();
    before = now;
    now = readCars(game)[0]!;
    marks.add(before, now, size);

    const laps = game.laps();
    if (laps.length > lapsShown) {
      lapsShown = laps.length;
      finishLap(laps[laps.length - 1]!);
    }
    if (now.crashed) setPhase("crashed");
  }

  function finishLap(ticks: number) {
    const isBest = best === null || ticks < best;
    if (isBest) {
      best = ticks;
      store(BEST_KEY, String(ticks));
    }
    find("last").textContent = time(ticks);
    find("last").classList.toggle("record", isBest);
    showBest();
  }

  const time = (ticks: number) => {
    const seconds = ticks / sim.ticksPerSecond;
    const minutes = Math.floor(seconds / 60);
    return `${minutes}:${(seconds % 60).toFixed(2).padStart(5, "0")}`;
  };
  const showBest = () => {
    find("best").textContent = best === null ? "–" : time(best);
  };

  let screen: Screen = { width: 0, height: 0, pixelRatio: 1 };
  function resize() {
    const { width, height } = canvas.getBoundingClientRect();
    // Beyond 2 the eye gains nothing and a phone has to work much harder.
    screen = { width, height, pixelRatio: Math.min(devicePixelRatio, 2) };
    canvas.width = Math.round(width * screen.pixelRatio);
    canvas.height = Math.round(height * screen.pixelRatio);
    camera.reset(now, screen);
  }

  function draw(between: number, seconds: number) {
    const mix = phase === "driving" ? between : 1;
    const car: CarView = {
      ...now,
      x: before.x + (now.x - before.x) * mix,
      y: before.y + (now.y - before.y) * mix,
      heading: before.heading + wrap(now.heading - before.heading) * mix,
    };
    camera.apply(ctx, car, screen, seconds);
    paintTrack(ctx);
    marks.draw(ctx);
    drawCar(ctx, car, size, CAR_COLOUR);
    paintMap([car]);
    find("lap").textContent = time(game.lapTicks());
    find("speed").textContent = String(Math.round(car.speed * 3.6));
  }

  const pause = () => {
    for (const source of sources) source.release();
    if (phase === "driving") setPhase("paused");
  };
  const toggleCamera = () => {
    camera.mode = camera.mode === "follow" ? "north" : "follow";
    camera.reset(now, screen);
  };

  find("again").addEventListener("click", restart);
  find("restart").addEventListener("click", restart);
  find("camera").addEventListener("click", toggleCamera);
  addEventListener("keydown", (event) => {
    if (event.repeat || event.ctrlKey || event.metaKey || event.altKey) return;
    if (event.code === "KeyR" || (event.code === "Space" && phase === "crashed")) {
      event.preventDefault();
      restart();
    }
    if (event.code === "KeyC") toggleCamera();
  });
  addEventListener("blur", pause);
  document.addEventListener("visibilitychange", () => document.hidden && pause());
  new ResizeObserver(resize).observe(canvas);

  useTouch(matchMedia("(any-pointer: coarse)").matches);
  showBest();
  resize();
  startLoop(sim.ticksPerSecond, tick, draw);

  // For the browser tests: the state of the game that is on screen.
  return {
    snapshot: () => ({
      phase,
      ticks: game.now(),
      hash: game.hash(),
      actions: Array.from(game.recording()),
      car: now,
    }),
  };
}

// Storage throws in some private browsing modes. The game works without it.
function readStored(key: string) {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function store(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {
    // The best lap then lasts until the page closes.
  }
}
