// The only file that touches the wasm module.
import init, { Driver, Duel, fingerprint, Game, rayAngles, ruleLap, simVersion, Swarm, ticksPerSecond } from "../pkg/apex_sim_wasm.js";

export type { Driver, Duel, Game, Swarm };
/** The number of a generated track, or null for the hand-drawn circuit. */
export type Seed = number | null;
export type Point = readonly [x: number, y: number];

/** Metres and radians. x points right, y points up, angles grow counter-clockwise. */
export interface CarView {
  x: number;
  y: number;
  heading: number;
  steer: number;
  speed: number;
  /** Share of the grip in use, 0 to 1. At 1 the car runs wide. */
  grip: number;
  crashed: boolean;
}

export interface TrackView {
  centre: Point[];
  left: Point[];
  right: Point[];
}

export interface CarSize {
  length: number;
  width: number;
  wheelbase: number;
}

const FIELDS = 7;

export async function loadSim() {
  await init();
  return {
    version: simVersion(),
    ticksPerSecond: ticksPerSecond(),
    rayAngles: Array.from(rayAngles()),
    fingerprint,
    ruleLap: (seed: Seed) => ruleLap(seed) ?? null,
    newGame: (seed: Seed) => new Game(seed),
    newSwarm: (track: Seed, policy: ArrayLike<number>, cars: number, seed: number) =>
      new Swarm(track, Float32Array.from(policy), cars, seed),
    newDuel: (track: Seed, even: Driver, odd: Driver, laps: number) => new Duel(track, even, odd, laps),
    /** The driver trained for any track, or the one that then learned to race in a pack. */
    loadDriver: async (file: "driver.json" | "pack.json" = "driver.json") =>
      new Driver(Float32Array.from((await loadLearned(file)).policy)),
    replay: (seed: Seed, actions: ArrayLike<number>, ticks: number) =>
      Game.replay(seed, Float32Array.from(actions), ticks),
  };
}

/** Loads a file made by the training, and refuses one made for other physics. */
export async function loadLearned(file: string) {
  const answer = await fetch(`./${file}`);
  if (!answer.ok) throw new Error(`${file} did not load (${answer.status})`);
  const content = await answer.json();
  if (content.sim_version !== simVersion()) throw new Error(`${file} is for another version`);
  return content;
}

export type Sim = Awaited<ReturnType<typeof loadSim>>;

export function readCars(game: Game | Swarm | Duel): CarView[] {
  const data = game.cars();
  const cars: CarView[] = [];
  for (let i = 0; i < data.length; i += FIELDS) {
    const [x, y, heading, steer, speed, grip, crashed] = data.subarray(i, i + FIELDS) as unknown as [
      number, number, number, number, number, number, number,
    ];
    cars.push({ x, y, heading, steer, speed, grip, crashed: crashed === 1 });
  }
  return cars;
}

export function readTrack(game: Game): TrackView {
  return { centre: points(game.centre()), left: points(game.left()), right: points(game.right()) };
}

export function readCarSize(game: Game): CarSize {
  const [length, width, wheelbase] = game.carSize() as unknown as [number, number, number];
  return { length, width, wheelbase };
}

function points(flat: Float64Array): Point[] {
  return Array.from({ length: flat.length / 2 }, (_, i) => [flat[2 * i]!, flat[2 * i + 1]!]);
}
