import { seedInAddress } from "../address";
import { startLoop } from "../loop";
import { between, Camera, type Screen, showAll } from "../render/camera";
import { drawCar } from "../render/car";
import { trackPainter } from "../render/track";
import { type CarView, type Duel, readCars, readCarSize, readTrack, type Sim } from "../sim";
import template from "./pack.html?raw";

const CARS = 8;
const LAPS = 3;
/** Seconds to look at the result before the next race. */
const PAUSE = 5;
const COLOURS = { new: "#ffc83d", old: "#6cc8ff" } as const;
type Team = keyof typeof COLOURS;

/** Watch the driver that learned to race in a pack against the one that sees only the road. */
export async function packScreen(app: HTMLElement, sim: Sim) {
  const drivers = { new: await sim.loadDriver("pack.json"), old: await sim.loadDriver() };

  app.innerHTML = template;
  const find = <T extends HTMLElement>(name: string) => app.querySelector<T>(`[data-${name}]`)!;
  const canvas = find<HTMLCanvasElement>("canvas");
  const ctx = canvas.getContext("2d", { alpha: false })!;

  const seed = seedInAddress();
  const game = sim.newGame(seed);
  const track = readTrack(game);
  const paintTrack = trackPainter(track);
  const size = readCarSize(game);
  const camera = new Camera();
  let follow = false;

  let races = 0;
  /** The first team starts in front. They take turns. */
  let teams: [Team, Team] = ["old", "new"];
  let duel: Duel;
  let now: CarView[] = [];
  let before: CarView[] = [];
  let watched = 0;
  let over = false;
  let waited = 0;
  const team = (car: number) => teams[car % 2]!;

  const places = Array.from({ length: CARS }, () => {
    const button = document.createElement("button");
    button.type = "button";
    button.addEventListener("click", () => {
      watched = Number(button.dataset.car);
      if (!follow) toggleCamera();
      else camera.reset(now[watched]!, screen);
      showFacts();
    });
    find("order").append(button);
    return button;
  });

  function start() {
    duel?.free();
    teams = [teams[1], teams[0]];
    duel = sim.newDuel(seed, drivers[teams[0]], drivers[teams[1]], LAPS);
    races++;
    now = before = readCars(duel);
    over = false;
    waited = 0;
    showFacts();
  }

  function showFacts() {
    const order = Array.from(duel.order());
    const bumps = duel.bumps();
    const average = { new: 0, old: 0 };
    for (const name of ["new", "old"] as const) {
      const cars = order.filter((car) => team(car) === name);
      const sum = (value: (car: number) => number) => cars.reduce((total, car) => total + value(car), 0);
      average[name] = sum((car) => order.indexOf(car) + 1) / cars.length;
      find(`${name}-place`).textContent = average[name].toFixed(1);
      find(`${name}-bumps`).textContent = String(sum((car) => bumps[car]!));
      find(`${name}-out`).textContent = String(sum((car) => Number(now[car]!.crashed)));
    }
    const lap = Math.min(Math.max(...duel.laps()) + 1, LAPS);
    const lead = average.old - average.new;
    find("title").textContent = !over
      ? `Lap ${lap} of ${LAPS}`
      : lead === 0 ? "A tie" : `${lead > 0 ? "New" : "Old"} AI wins`;
    places.forEach((button, place) => {
      const car = order[place]!;
      button.dataset.car = String(car);
      button.dataset.team = team(car);
      button.textContent = now[car]!.crashed ? "×" : String(place + 1);
      const out = now[car]!.crashed ? ", out" : "";
      button.setAttribute("aria-label", `Place ${place + 1}: ${team(car)} AI${out}`);
      button.setAttribute("aria-pressed", String(follow && car === watched));
    });
  }

  function tick() {
    if (over) {
      if (++waited >= PAUSE * sim.ticksPerSecond) start();
      return;
    }
    duel.tick();
    before = now;
    now = readCars(duel);
    over = duel.over();
    if (duel.now() % 6 === 0 || over) showFacts();
  }

  let screen: Screen = { width: 0, height: 0, pixelRatio: 1 };
  let view = new DOMRect();
  function resize() {
    const { width, height } = canvas.getBoundingClientRect();
    screen = { width, height, pixelRatio: Math.min(devicePixelRatio, 2) };
    canvas.width = Math.round(width * screen.pixelRatio);
    canvas.height = Math.round(height * screen.pixelRatio);
    view = find("view").getBoundingClientRect();
    camera.reset(now[watched]!, screen);
  }

  function draw(progress: number, seconds: number) {
    const cars = now.map((car, i) => between(before[i]!, car, over ? 1 : progress));
    // Those that are out come first, so that nobody hides behind them.
    const sorted = cars.map((_, i) => i).sort((a, b) => Number(cars[b]!.crashed) - Number(cars[a]!.crashed));
    if (follow) {
      camera.apply(ctx, cars[watched]!, screen, seconds);
      paintTrack(ctx);
      for (const i of sorted) {
        ctx.globalAlpha = cars[i]!.crashed ? 0.35 : 1;
        drawCar(ctx, cars[i]!, size, COLOURS[team(i)]);
      }
      ctx.globalAlpha = 1;
      return;
    }
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.fillStyle = "#3f6b45";
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    const scale = showAll(ctx, track, view, screen);
    paintTrack(ctx);
    for (const i of sorted) {
      const { x, y, crashed } = cars[i]!;
      ctx.globalAlpha = crashed ? 0.35 : 1;
      ctx.fillStyle = COLOURS[team(i)];
      ctx.beginPath();
      ctx.arc(x, y, 4.5 / scale, 0, 2 * Math.PI);
      ctx.fill();
    }
    ctx.globalAlpha = 1;
  }

  function toggleCamera() {
    follow = !follow;
    find("camera").textContent = follow ? "Whole track" : "Follow";
    camera.reset(now[watched]!, screen);
    showFacts();
  }
  find("camera").addEventListener("click", toggleCamera);
  find("drive").addEventListener("click", () => (location.hash = seed === null ? "" : `track=${seed}`));
  addEventListener("keydown", (event) => {
    if (event.code === "KeyC" && !event.repeat) toggleCamera();
  });

  start();
  new ResizeObserver(resize).observe(canvas);
  resize();
  startLoop(sim.ticksPerSecond, tick, draw);

  // For the browser tests.
  return {
    snapshot: () => ({ races, teams, over, ticks: duel.now(), cars: now, watched: follow ? watched : null }),
  };
}
