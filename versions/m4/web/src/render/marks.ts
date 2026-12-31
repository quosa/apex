import type { CarSize, CarView, Point } from "../sim";

const MOST = 1200;

/** Tyre marks, left where the car asked for all of its grip. */
export class Marks {
  private lines: [Point, Point][] = [];

  add(before: CarView, now: CarView, size: CarSize) {
    if (before.grip < 1 || now.grip < 1 || now.speed < 8) return;
    for (const side of [-1, 1]) {
      this.lines.push([rearWheel(before, size, side), rearWheel(now, size, side)]);
    }
    if (this.lines.length > MOST) this.lines.splice(0, this.lines.length - MOST);
  }

  draw(ctx: CanvasRenderingContext2D) {
    ctx.beginPath();
    for (const [from, to] of this.lines) {
      ctx.moveTo(...from);
      ctx.lineTo(...to);
    }
    ctx.lineWidth = 0.3;
    ctx.strokeStyle = "rgb(20 20 22 / 0.45)";
    ctx.stroke();
  }
}

function rearWheel(car: CarView, { width, wheelbase }: CarSize, side: number): Point {
  const [along, across] = [-wheelbase / 2, side * (width / 2 - 0.1)];
  const [cos, sin] = [Math.cos(car.heading), Math.sin(car.heading)];
  return [car.x + along * cos - across * sin, car.y + along * sin + across * cos];
}
