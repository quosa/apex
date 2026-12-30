import type { CarView } from "../sim";

export type CameraMode = "follow" | "north";

/** Metres visible ahead of the car at standstill and at 50 m/s. */
const AHEAD_SLOW = 50;
const AHEAD_FAST = 105;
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
  private scale = 0;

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
    return height > width ? 0.64 : 0.76;
  }

  private scaleFor(car: CarView, screen: Screen) {
    const ahead = AHEAD_SLOW + (AHEAD_FAST - AHEAD_SLOW) * Math.min(car.speed / 50, 1);
    if (this.mode === "north") return Math.min(screen.width, screen.height) / (2 * ahead);
    const byHeight = (screen.height * this.carHeight(screen)) / ahead;
    return Math.min(byHeight, screen.width / LEAST_WIDTH);
  }
}

/** The same angle within half a turn of zero. */
export function wrap(angle: number) {
  return Math.atan2(Math.sin(angle), Math.cos(angle));
}
