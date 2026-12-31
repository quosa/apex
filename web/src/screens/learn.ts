import { clock, startLoop } from "../loop";
import { Camera, type Screen, showAll, wrap } from "../render/camera";
import { drawCar } from "../render/car";
import { trackPainter } from "../render/track";
import { type CarView, readCars, readCarSize, readTrack, type Sim, type Swarm } from "../sim";
import template from "./learn.html?raw";

/** Written by train/stages.py. */
interface Learning {
  sim_version: number;
  cars: number;
  seed: number;
  stages: Stage[];
}

/** The policy at one moment of its training, and what its crowd achieves. */
interface Stage {
  decisions: number;
  /** Hours the cars had driven by then, all together. */
  hours: number;
  /** Share of a lap the average car gets. */
  reached: number;
  finished: number;
  /** Ticks of the fastest lap in the crowd, or null. */
  best_lap: number | null;
  policy: number[];
}

const COLOUR = "#ffc83d";
/** Seconds to look at the result before the next stage starts. */
const PAUSE = 2;

export async function learnScreen(app: HTMLElement, sim: Sim) {
  const answer = await fetch("./learning.json");
  if (!answer.ok) throw new Error(`the training data did not load (${answer.status})`);
  const learning = (await answer.json()) as Learning;
  if (learning.sim_version !== sim.version) throw new Error("the training data is for another version");
  const { stages } = learning;

  app.innerHTML = template;
  const find = <T extends HTMLElement>(name: string) => app.querySelector<T>(`[data-${name}]`)!;
  const canvas = find<HTMLCanvasElement>("canvas");
  const ctx = canvas.getContext("2d", { alpha: false })!;

  const game = sim.newGame(null);
  const track = readTrack(game);
  const paintTrack = trackPainter(track);
  const size = readCarSize(game);
  const camera = new Camera();
  let follow = false;

  let index = 0;
  let swarm: Swarm;
  let now: CarView[] = [];
  let before: CarView[] = [];
  let leader = 0;
  let over = false;
  let waited = 0;

  const bars = stages.map((stage, i) => {
    const bar = document.createElement("button");
    bar.type = "button";
    const result = stage.best_lap === null ? percent(stage.reached) : seconds(stage.best_lap);
    bar.setAttribute("aria-label", `Stage ${i + 1}: ${result}`);
    const fill = document.createElement("span");
    fill.className = "fill";
    fill.style.setProperty("--reached", String(stage.reached));
    const label = document.createElement("span");
    label.textContent = result;
    bar.append(fill, label);
    bar.addEventListener("click", () => start(i));
    find("bars").append(bar);
    return bar;
  });

  function start(next: number) {
    index = next;
    swarm?.free();
    const stage = stages[index]!;
    swarm = sim.newSwarm(stage.policy, learning.cars, learning.seed);
    now = before = readCars(swarm);
    leader = 0;
    over = false;
    waited = 0;
    camera.reset(now[0]!, screen);
    find("stage").textContent = `Stage ${index + 1} of ${stages.length}`;
    find("practice").textContent = index === 0 ? "No practice yet" : practice(stage.hours);
    bars.forEach((bar, i) => bar.setAttribute("aria-pressed", String(i === index)));
    showFacts();
  }

  function showFacts() {
    const first = Array.from(swarm.firstLaps());
    const laps = first.filter((lap) => lap > 0);
    const driving = now.filter((car, i) => !car.crashed && !first[i]).length;
    find("driving").textContent = `${driving} of ${now.length}`;
    find("finished").textContent = String(laps.length);
    find("lap").textContent = laps.length ? clock(Math.min(...laps) / sim.ticksPerSecond) : "–";
  }

  function tick() {
    if (over) {
      if (++waited >= PAUSE * sim.ticksPerSecond) start((index + 1) % stages.length);
      return;
    }
    swarm.tick();
    before = now;
    now = readCars(swarm);
    over = swarm.over();
    // The leader changes only when it is clear, so the camera does not flicker.
    const reached = swarm.reached();
    const ahead = (i: number) => (now[i]!.crashed && !over ? -1 : reached[i]!);
    for (let i = 0; i < now.length; i++) if (ahead(i) > ahead(leader) + 0.005) leader = i;
    if (swarm.now() % 6 === 0 || over) showFacts();
  }

  let screen: Screen = { width: 0, height: 0, pixelRatio: 1 };
  let view = new DOMRect();
  function resize() {
    const { width, height } = canvas.getBoundingClientRect();
    screen = { width, height, pixelRatio: Math.min(devicePixelRatio, 2) };
    canvas.width = Math.round(width * screen.pixelRatio);
    canvas.height = Math.round(height * screen.pixelRatio);
    view = find("view").getBoundingClientRect();
    if (now.length) camera.reset(now[leader]!, screen);
  }

  function draw(between: number, seconds: number) {
    const mix = over ? 1 : between;
    const cars = now.map((car, i) => {
      const was = before[i]!;
      return {
        ...car,
        x: was.x + (car.x - was.x) * mix,
        y: was.y + (car.y - was.y) * mix,
        heading: was.heading + wrap(car.heading - was.heading) * mix,
      };
    });
    if (follow) {
      camera.apply(ctx, cars[leader]!, screen, seconds);
      paintTrack(ctx);
      cars.forEach((car, i) => {
        if (i === leader) return;
        ctx.globalAlpha = car.crashed ? 0.3 : 0.55;
        drawCar(ctx, car, size, COLOUR);
      });
      ctx.globalAlpha = 1;
      drawCar(ctx, cars[leader]!, size, COLOUR);
      return;
    }
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.fillStyle = "#3f6b45";
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    const scale = showAll(ctx, track, view, screen);
    paintTrack(ctx);
    // Those that are out show where the road was too difficult.
    for (const crashed of [true, false]) {
      ctx.fillStyle = crashed ? "rgb(255 92 66 / 0.9)" : "rgb(255 200 61 / 0.85)";
      for (const car of cars) if (car.crashed === crashed) dot(car, (crashed ? 3 : 3.5) / scale);
    }
    ctx.fillStyle = "#fff";
    dot(cars[leader]!, 5.5 / scale);
    ctx.fillStyle = COLOUR;
    dot(cars[leader]!, 4 / scale);
  }

  function dot({ x, y }: CarView, radius: number) {
    ctx.beginPath();
    ctx.arc(x, y, radius, 0, 2 * Math.PI);
    ctx.fill();
  }

  const toggleCamera = () => {
    follow = !follow;
    find("camera").textContent = follow ? "Whole track" : "Follow";
    camera.reset(now[leader]!, screen);
  };
  find("camera").addEventListener("click", toggleCamera);
  find("drive").addEventListener("click", () => (location.hash = ""));
  addEventListener("keydown", (event) => {
    if (event.repeat || event.ctrlKey || event.metaKey || event.altKey) return;
    if (event.code === "KeyC") toggleCamera();
    if (event.code === "ArrowRight") start(Math.min(index + 1, stages.length - 1));
    if (event.code === "ArrowLeft") start(Math.max(index - 1, 0));
  });
  new ResizeObserver(resize).observe(canvas);

  const bot = sim.ruleLap(null);
  find("bot").textContent = bot === null ? "–" : clock(bot / sim.ticksPerSecond);
  resize();
  start(0);
  startLoop(sim.ticksPerSecond, tick, draw);

  function seconds(ticks: number) {
    return (ticks / sim.ticksPerSecond).toFixed(1);
  }

  // For the browser tests.
  return {
    snapshot: () => ({
      stage: index,
      over,
      ticks: swarm.now(),
      cars: now,
      reached: Array.from(swarm.reached()),
      laps: Array.from(swarm.firstLaps()),
    }),
  };
}

const percent = (share: number) => `${Math.round(share * 100)}%`;

function practice(hours: number) {
  if (hours < 1.95) return `After ${Math.round(hours * 60)} minutes of driving`;
  return `After ${Math.round(hours)} hours of driving`;
}
