import version from "../../../version.json";
import { keyboard } from "../input/keyboard";
import { touch } from "../input/touch";
import type { Controls } from "../input/types";
import { clock, startLoop } from "../loop";
import { between, Camera, type Screen } from "../render/camera";
import { drawCar } from "../render/car";
import { Marks } from "../render/marks";
import { minimap } from "../render/minimap";
import { drawRays } from "../render/rays";
import { trackPainter } from "../render/track";
import { seedInAddress } from "../address";
import { Ghost } from "../race";
import { type CarView, type Driver, type Game, readCars, readCarSize, readTrack, type Seed, type Sim } from "../sim";
import template from "./drive.html?raw";

const NAMES = { bot: "bot", ai: "AI" } as const;
const CAR_COLOUR = "#ffc83d";
const GHOST_COLOUR = "#6cc8ff";
/** Every version shares one origin, so the key names the version. */
const bestKey = (seed: Seed) => `apex:${version.id}:best:${seed ?? "circuit"}`;
/** Generated tracks offered to players are numbered 1 to this. */
const PLAYER_TRACKS = 9999;

/** Who is at the wheel: the player, the rule-based driver or the learned one. */
type Pilot = "player" | "bot" | "ai";

type Opponent = Exclude<Pilot, "player">;

type Phase = "ready" | "driving" | "paused" | "crashed";

export function driveScreen(app: HTMLElement, sim: Sim) {
  app.innerHTML = template;
  app.dataset.driver = "player";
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
  let pilot: Pilot = "player";
  let botLap: number | null = null;
  let ai: Driver | null = null;
  let aiLap: number | null = null;
  /** Who the player races against, and that car while they do. */
  let opponent: Opponent | null = null;
  let ghost: Ghost | null = null;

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
        keys ? "Press ↑ to go. ← → steer, ↓ brakes." : "Gas to go, left thumb to steer.",
      ],
      paused: ["Paused", ""],
      crashed: [{ player: "Off the track", bot: "The bot left the track", ai: "The AI left the track" }[pilot], ""],
      driving: ["", ""],
    };
    const [title, hint] = texts[phase];
    message.hidden = phase === "driving";
    find("title").textContent = title;
    find("hint").textContent = hint;
    find("again").hidden = phase !== "crashed";
    find("resume").hidden = phase !== "paused";
    find("new-track").hidden = phase === "paused";
    find("circuit").hidden = phase === "paused" || seed === null;
    find("watch").hidden = phase === "paused" || ai === null;
    find("learn").hidden = phase !== "ready";
    find("pack").hidden = phase !== "ready";
    find("race").hidden = phase === "paused";
    find("race").textContent = `Ghost: ${opponent ? NAMES[opponent] : "off"}`;
    app.dataset.phase = phase;
    find("watching").hidden = pilot === "player" || phase !== "driving";
    find("pilot").textContent = pilot === "ai" ? "The AI is driving" : "The bot is driving";
  }

  function setPhase(next: Phase) {
    phase = next;
    showMessage();
  }

  /** Puts the car back on the line. */
  function restart(next: Pilot = "player") {
    pilot = next;
    app.dataset.driver = pilot;
    game.free();
    game = sim.newGame(seed);
    marks = new Marks();
    now = before = readCars(game)[0]!;
    lapsShown = 0;
    ghost?.free();
    const rival = pilot === "player" ? opponent : null;
    ghost = rival && new Ghost(sim, seed, (game) => steerBy(rival, game));
    find("gap").hidden = ghost === null;
    find("gap").textContent = rival && `Race the ${NAMES[rival]}`;
    for (const source of sources) source.release();
    find("last").textContent = "–";
    camera.reset(now, screen);
    setPhase(pilot === "player" ? "ready" : "driving");
  }

  function chooseTrack(next: Seed) {
    seed = next;
    // The address then opens the same track again, and can be shared.
    history.replaceState(null, "", seed === null ? location.pathname : `#track=${seed}`);
    restart();
    paintTrack = trackPainter(readTrack(game));
    paintMap = minimap(map, readTrack(game));
    best = readBest(seed);
    timeDrivers();
  }
  function timeDrivers() {
    botLap = sim.ruleLap(seed);
    aiLap = ai?.lap(seed) ?? null;
    showTimes();
  }
  const newTrack = () => chooseTrack(1 + Math.floor(Math.random() * PLAYER_TRACKS));

  function steerBy(driver: Opponent, game: Game) {
    if (driver === "bot") game.controlByRule();
    else game.controlByDriver(ai!);
  }

  function tick() {
    const { stick, pedal } = controls();
    if ((phase === "ready" || phase === "paused") && pedal > 0) setPhase("driving");
    if (phase !== "driving") return;

    if (pilot === "player") game.control(stick, pedal);
    else steerBy(pilot, game);
    game.tick();
    before = now;
    now = readCars(game)[0]!;
    if (ghost) {
      ghost.tick(game.distance());
      // Once the lap is done, the result stays.
      if (lapsShown === 0 && game.now() % 6 === 0) showGap(ghost);
    }
    marks.add(before, now, size);

    const laps = game.laps();
    if (laps.length > lapsShown) {
      lapsShown = laps.length;
      finishLap(laps[laps.length - 1]!);
    }
    if (now.crashed) setPhase("crashed");
  }

  function showGap({ gap, now }: Ghost) {
    const seconds = (Math.abs(gap) / sim.ticksPerSecond).toFixed(1);
    find("gap").textContent = now.crashed ? `The ${NAMES[opponent!]} is out` : `${seconds} s ${gap < 0 ? "behind" : "ahead"}`;
  }

  /** The race is over one lap. Whoever needs fewer ticks wins; the opponent's lap is known. */
  function showResult(ticks: number) {
    const lap = opponent === "bot" ? botLap : aiLap;
    const lead = lap === null ? null : lap - ticks;
    const seconds = (Math.abs(lead ?? 0) / sim.ticksPerSecond).toFixed(2);
    find("gap").textContent =
      lead === null ? "You won" : lead === 0 ? "A tie" : `${lead > 0 ? "Won" : "Lost"} by ${seconds} s`;
  }

  function finishLap(ticks: number) {
    if (ghost && lapsShown === 1) showResult(ticks);
    const isBest = pilot === "player" && (best === null || ticks < best);
    if (isBest) {
      best = ticks;
      store(bestKey(seed), String(ticks));
    }
    find("last").textContent = time(ticks);
    find("last").classList.toggle("record", isBest);
    showTimes();
  }

  const time = (ticks: number) => clock(ticks / sim.ticksPerSecond);
  const showTimes = () => {
    find("best").textContent = best === null ? "–" : time(best);
    find("best").classList.toggle("beaten", best !== null && botLap !== null && best < botLap);
    find("bot").textContent = botLap === null ? "–" : time(botLap);
    find("ai").textContent = aiLap === null ? "–" : time(aiLap);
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

  function draw(progress: number, seconds: number) {
    const mix = phase === "driving" ? progress : 1;
    const car = between(before, now, mix);
    const other = ghost && between(ghost.before, ghost.now, mix);
    camera.apply(ctx, car, screen, seconds);
    paintTrack(ctx);
    marks.draw(ctx);
    if (showRays) {
      drawRays(ctx, car, now, sim.rayAngles, game.rays());
      showSenses();
    }
    if (other) {
      ctx.globalAlpha = 0.6;
      drawCar(ctx, other, size, GHOST_COLOUR);
      ctx.globalAlpha = 1;
    }
    drawCar(ctx, car, size, CAR_COLOUR);
    const player = { ...car, colour: CAR_COLOUR };
    paintMap(other ? [{ ...other, colour: GHOST_COLOUR }, player] : [player]);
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

  const changeOpponent = () => {
    opponent = opponent === null ? "bot" : opponent === "bot" && ai ? "ai" : null;
    restart();
  };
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
  find("watch").addEventListener("click", () => restart("ai"));
  find("race").addEventListener("click", changeOpponent);
  for (const screen of ["learn", "pack"]) {
    find(screen).addEventListener("click", () => (location.hash = seed === null ? screen : `${screen}=${seed}`));
  }
  find("take-over").addEventListener("click", () => restart());
  find("new-track").addEventListener("click", newTrack);
  find("circuit").addEventListener("click", () => chooseTrack(null));
  find("rays").addEventListener("click", toggleRays);
  find("camera").addEventListener("click", toggleCamera);
  addEventListener("keydown", (event) => {
    if (event.repeat || event.ctrlKey || event.metaKey || event.altKey) return;
    if (event.code === "KeyR" || (event.code === "Space" && phase === "crashed")) {
      event.preventDefault();
      restart();
    }
    if (event.code === "KeyB") restart(pilot === "bot" ? "player" : "bot");
    if (event.code === "KeyI" && ai) restart(pilot === "ai" ? "player" : "ai");
    if (event.code === "KeyG") changeOpponent();
    if (event.code === "KeyC") toggleCamera();
    if (event.code === "KeyV") toggleRays();
    if (event.code === "KeyN") newTrack();
  });
  addEventListener("hashchange", () => chooseTrack(seedInAddress()));
  addEventListener("blur", pause);
  document.addEventListener("visibilitychange", () => document.hidden && pause());
  new ResizeObserver(resize).observe(canvas);

  useTouch(matchMedia("(any-pointer: coarse)").matches);
  timeDrivers();
  // The game does not wait for this file, and works without it.
  sim.loadDriver().then(
    (driver) => {
      ai = driver;
      timeDrivers();
      showMessage();
    },
    (error) => console.error(error),
  );
  resize();
  startLoop(sim.ticksPerSecond, tick, draw);

  // For the browser tests: the state of the game that is on screen.
  return {
    newGhost: (track: Seed, driver: Driver) => new Ghost(sim, track, (game) => game.controlByDriver(driver)),
    snapshot: () => ({
      phase,
      pilot,
      seed,
      ticks: game.now(),
      hash: game.hash(),
      actions: Array.from(game.recording()),
      car: now,
      ghost: ghost && { car: ghost.now, gap: ghost.gap },
      pixelsPerMetre: camera.scale,
    }),
  };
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
