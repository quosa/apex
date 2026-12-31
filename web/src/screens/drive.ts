import version from "../../../version.json";
import { keyboard } from "../input/keyboard";
import { touch } from "../input/touch";
import type { Controls } from "../input/types";
import { startLoop } from "../loop";
import { Camera, type Screen, wrap } from "../render/camera";
import { drawCar } from "../render/car";
import { Marks } from "../render/marks";
import { minimap } from "../render/minimap";
import { drawRays } from "../render/rays";
import { trackPainter } from "../render/track";
import { type CarView, type Game, readCars, readCarSize, readTrack, type Seed, type Sim } from "../sim";
import template from "./drive.html?raw";

const CAR_COLOUR = "#ffc83d";
/** Every version shares one origin, so the key names the version. */
const bestKey = (seed: Seed) => `apex:${version.id}:best:${seed ?? "circuit"}`;
/** Generated tracks offered to players are numbered 1 to this. */
const PLAYER_TRACKS = 9999;

/** Only iPhones and iPads have `standalone`. It is false while Safari's own bars are visible. */
const safariBarsShow = "standalone" in navigator && navigator.standalone === false;

type Phase = "ready" | "driving" | "paused" | "crashed";

export function driveScreen(app: HTMLElement, sim: Sim) {
  app.innerHTML = template;
  const find = <T extends HTMLElement>(name: string) => app.querySelector<T>(`[data-${name}]`)!;
  const canvas = find<HTMLCanvasElement>("canvas");
  const ctx = canvas.getContext("2d", { alpha: false })!;
  const message = find("message");

  const map = find<HTMLCanvasElement>("map");

  let seed: Seed = seedInAddress();
  let game: Game = sim.newGame(seed);
  let paintTrack = trackPainter(readTrack(game));
  let paintMap = minimap(map, readTrack(game));
  const size = readCarSize(game);
  const camera = new Camera();
  let showRays = false;
  let botDrives = false;
  let botLap: number | null = null;

  let marks = new Marks();
  let now: CarView = readCars(game)[0]!;
  let before = now;
  let phase: Phase = "ready";
  let best = readBest(seed);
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
        seed === null ? "The circuit" : `Track ${seed}`,
        keys ? "Press ↑ to go. ← → steer, ↓ brakes." : "Press Gas to go. Slide your left thumb to steer.",
      ],
      paused: ["Paused", ""],
      crashed: [botDrives ? "The bot left the track" : "Off the track", ""],
      driving: ["", ""],
    };
    const [title, hint] = texts[phase];
    message.hidden = phase === "driving";
    find("title").textContent = title;
    find("hint").textContent = hint;
    find("tip").hidden = phase !== "ready" || !safariBarsShow || document.fullscreenEnabled;
    find("again").hidden = phase !== "crashed";
    find("resume").hidden = phase !== "paused";
    find("new-track").hidden = phase === "paused";
    find("circuit").hidden = phase === "paused" || seed === null;
    find("watch").hidden = phase === "paused";
    find("fullscreen").hidden =
      phase !== "ready" || !document.fullscreenEnabled || document.fullscreenElement !== null;
    app.dataset.phase = phase;
    find("watching").hidden = !botDrives || phase !== "driving";
  }

  function setPhase(next: Phase) {
    phase = next;
    showMessage();
  }

  /** Puts the car back on the line, with the player or the bot at the wheel. */
  function restart(withBot = false) {
    botDrives = withBot;
    app.dataset.driver = withBot ? "bot" : "player";
    game.free();
    game = sim.newGame(seed);
    marks = new Marks();
    now = before = readCars(game)[0]!;
    lapsShown = 0;
    for (const source of sources) source.release();
    find("last").textContent = "–";
    camera.reset(now, screen);
    setPhase(withBot ? "driving" : "ready");
  }

  function chooseTrack(next: Seed) {
    seed = next;
    // The address then opens the same track again, and can be shared.
    history.replaceState(null, "", seed === null ? location.pathname : `#track=${seed}`);
    restart();
    paintTrack = trackPainter(readTrack(game));
    paintMap = minimap(map, readTrack(game));
    best = readBest(seed);
    botLap = sim.ruleLap(seed);
    showTimes();
  }
  const newTrack = () => chooseTrack(1 + Math.floor(Math.random() * PLAYER_TRACKS));

  function tick() {
    const { stick, pedal } = controls();
    if ((phase === "ready" || phase === "paused") && pedal > 0) setPhase("driving");
    if (phase !== "driving") return;

    if (botDrives) game.controlByRule();
    else game.control(stick, pedal);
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
    const isBest = !botDrives && (best === null || ticks < best);
    if (isBest) {
      best = ticks;
      store(bestKey(seed), String(ticks));
    }
    find("last").textContent = time(ticks);
    find("last").classList.toggle("record", isBest);
    showTimes();
  }

  const time = (ticks: number) => {
    const seconds = ticks / sim.ticksPerSecond;
    const minutes = Math.floor(seconds / 60);
    return `${minutes}:${(seconds % 60).toFixed(2).padStart(5, "0")}`;
  };
  const showTimes = () => {
    find("best").textContent = best === null ? "–" : time(best);
    find("best").classList.toggle("beaten", best !== null && botLap !== null && best < botLap);
    find("bot").textContent = botLap === null ? "–" : time(botLap);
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
    if (showRays) {
      drawRays(ctx, car, now, sim.rayAngles, game.rays());
      showSenses();
    }
    drawCar(ctx, car, size, CAR_COLOUR);
    paintMap([car]);
    find("lap").textContent = time(game.lapTicks());
    find("speed").textContent = String(Math.round(car.speed * 3.6));
  }

  /** The numbers a driver gets besides the rays, on the same scale. */
  function showSenses() {
    const [speed, steer, grip] = game.observation().slice(sim.rayAngles.length);
    const lap = (game.distance() / game.trackLength()) % 1;
    find("progress").textContent = `${Math.floor(lap * 100)}%`;
    find("seen-speed").textContent = speed!.toFixed(2);
    find("seen-steer").textContent = steer!.toFixed(2);
    find("seen-grip").textContent = grip!.toFixed(2);
  }

  // iPhones have no such call; there the tip about the Home Screen shows instead.
  const toggleFullScreen = async () => {
    if (!document.fullscreenEnabled) return;
    try {
      if (document.fullscreenElement) await document.exitFullscreen();
      else await document.documentElement.requestFullscreen({ navigationUI: "hide" });
    } catch {
      // The browser refused. The game works the same in a normal page.
    }
  };
  document.addEventListener("fullscreenchange", showMessage);

  const toggleRays = () => {
    showRays = !showRays;
    find("senses").hidden = !showRays;
    find("rays").setAttribute("aria-pressed", String(showRays));
  };
  const pause = () => {
    for (const source of sources) source.release();
    if (phase === "driving") setPhase("paused");
  };
  const toggleCamera = () => {
    camera.mode = camera.mode === "follow" ? "north" : "follow";
    camera.reset(now, screen);
  };

  find("again").addEventListener("click", () => restart());
  find("restart").addEventListener("click", () => restart());
  find("resume").addEventListener("click", () => setPhase("driving"));
  find("watch").addEventListener("click", () => restart(true));
  find("take-over").addEventListener("click", () => restart());
  find("new-track").addEventListener("click", newTrack);
  find("circuit").addEventListener("click", () => chooseTrack(null));
  find("fullscreen").addEventListener("click", toggleFullScreen);
  find("rays").addEventListener("click", toggleRays);
  find("camera").addEventListener("click", toggleCamera);
  addEventListener("keydown", (event) => {
    if (event.repeat || event.ctrlKey || event.metaKey || event.altKey) return;
    if (event.code === "KeyR" || (event.code === "Space" && phase === "crashed")) {
      event.preventDefault();
      restart();
    }
    if (event.code === "KeyB") restart(!botDrives);
    if (event.code === "KeyC") toggleCamera();
    if (event.code === "KeyV") toggleRays();
    if (event.code === "KeyF") toggleFullScreen();
    if (event.code === "KeyN") newTrack();
  });
  addEventListener("hashchange", () => chooseTrack(seedInAddress()));
  addEventListener("blur", pause);
  document.addEventListener("visibilitychange", () => document.hidden && pause());
  new ResizeObserver(resize).observe(canvas);

  useTouch(matchMedia("(any-pointer: coarse)").matches);
  botLap = sim.ruleLap(seed);
  showTimes();
  resize();
  startLoop(sim.ticksPerSecond, tick, draw);

  // For the browser tests: the state of the game that is on screen.
  return {
    snapshot: () => ({
      phase,
      botDrives,
      seed,
      ticks: game.now(),
      hash: game.hash(),
      actions: Array.from(game.recording()),
      car: now,
      pixelsPerMetre: camera.scale,
    }),
  };
}

/** Reads a track number from an address that ends in #track=123. */
function seedInAddress(): Seed {
  const number = /^#track=(\d{1,10})$/.exec(location.hash)?.[1];
  const seed = Number(number);
  return number !== undefined && seed < 2 ** 32 ? seed : null;
}

const readBest = (seed: Seed) => Number(readStored(bestKey(seed))) || null;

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
