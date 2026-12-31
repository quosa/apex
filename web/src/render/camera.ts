import type { CarView, TrackView } from "../sim";

export type CameraMode = "follow" | "north";

/**
 * Metres visible ahead of the car, at standstill and at 50 m/s. A phone held sideways
 * is so low that the road would become a thin line, so there we show less of it, larger.
 */
const AHEAD_TALL = [50, 105] as const;
const AHEAD_LOW = [28, 62] as const;
/** Screen heights, in CSS pixels, where these apply. In between they are mixed. */
const TALL = 600;
const LOW = 300;
/** Never show less than this across the short side of the screen. */
const LEAST_WIDTH = 42;

export interface Screen {
  width: number;
  height: number;
  pixelRatio: number;
}

export class Camera {
  mode: CameraMode = "follow";
  private heading = 0;
  /** CSS pixels per metre. */
  scale = 0;

  /** Moves straight to the car, without easing. */
  reset(car: CarView, screen: Screen) {
    this.heading = car.heading;
    this.scale = this.scaleFor(car, screen);
  }

  /** Points the canvas at the car. Afterwards, drawing is in world metres with y up. */
  apply(ctx: CanvasRenderingContext2D, car: CarView, screen: Screen, seconds: number) {
    const ease = (rate: number) => 1 - Math.exp(-rate * seconds);
    this.heading += wrap(car.heading - this.heading) * ease(7);
    this.scale += (this.scaleFor(car, screen) - this.scale) * ease(1.5);

    const follow = this.mode === "follow";
    const scale = this.scale * screen.pixelRatio;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.translate(
      (screen.width / 2) * screen.pixelRatio,
      screen.height * (follow ? this.carHeight(screen) : 0.5) * screen.pixelRatio,
    );
    ctx.scale(scale, -scale);
    if (follow) ctx.rotate(Math.PI / 2 - this.heading);
    ctx.translate(-car.x, -car.y);
  }

  /** How far down the screen the car sits. In portrait it stays clear of the thumbs. */
  private carHeight({ width, height }: Screen) {
    if (height > width) return 0.64;
    return 0.86 - 0.1 * tallness(height);
  }

  private scaleFor(car: CarView, screen: Screen) {
    const tall = tallness(screen.height);
    const [slow, fast] = [0, 1].map((i) => mix(AHEAD_LOW[i]!, AHEAD_TALL[i]!, tall));
    const ahead = mix(slow!, fast!, Math.min(car.speed / 50, 1));
    if (this.mode === "north") return Math.min(screen.width, screen.height) / (2 * ahead);
    const byHeight = (screen.height * this.carHeight(screen)) / ahead;
    return Math.min(byHeight, screen.width / LEAST_WIDTH);
  }
}

/** Fits the track into part of the screen, north up. Returns CSS pixels per metre. */
export function showAll(
  ctx: CanvasRenderingContext2D,
  track: TrackView,
  part: { x: number; y: number; width: number; height: number },
  screen: Screen,
) {
  const range = (values: number[]) => [Math.min(...values), Math.max(...values)] as const;
  const edges = [...track.left, ...track.right];
  const [x0, x1] = range(edges.map((p) => p[0]));
  const [y0, y1] = range(edges.map((p) => p[1]));
  const scale = Math.min(part.width / (x1 - x0 + 6), part.height / (y1 - y0 + 6));
  const { pixelRatio } = screen;
  ctx.setTransform(scale * pixelRatio, 0, 0, -scale * pixelRatio,
    (part.x + part.width / 2) * pixelRatio, (part.y + part.height / 2) * pixelRatio);
  ctx.translate(-(x0 + x1) / 2, -(y0 + y1) / 2);
  return scale;
}

const mix = (a: number, b: number, share: number) => a + (b - a) * share;

/** 0 for a low screen, 1 for a tall one. */
const tallness = (height: number) => Math.min(Math.max((height - LOW) / (TALL - LOW), 0), 1);

/** The same angle within half a turn of zero. */
function wrap(angle: number) {
  return Math.atan2(Math.sin(angle), Math.cos(angle));
}

/** The car between two ticks. `mix` goes from 0 to 1. */
export function between(before: CarView, now: CarView, mix: number): CarView {
  return {
    ...now,
    x: before.x + (now.x - before.x) * mix,
    y: before.y + (now.y - before.y) * mix,
    heading: before.heading + wrap(now.heading - before.heading) * mix,
  };
}
