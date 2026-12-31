import type { CarView } from "../sim";

/** Beyond this, a ray is drawn as clear road ahead. Metres. */
const FAR = 60;

/**
 * Draws each ray from the car to where it hits the edge. `seen` is the car at the last
 * tick, which the distances belong to; `car` is where it is drawn between two ticks.
 */
export function drawRays(
  ctx: CanvasRenderingContext2D,
  car: CarView,
  seen: CarView,
  angles: number[],
  distances: ArrayLike<number>,
) {
  ctx.lineWidth = 0.25;
  angles.forEach((angle, i) => {
    const distance = distances[i]!;
    const x = seen.x + distance * Math.cos(seen.heading + angle);
    const y = seen.y + distance * Math.sin(seen.heading + angle);
    // From orange when close to pale blue when far.
    const near = 1 - Math.min(distance / FAR, 1);
    const colour = `hsl(${200 - 175 * near} 100% ${80 - 15 * near}%)`;
    ctx.strokeStyle = ctx.fillStyle = colour;
    ctx.beginPath();
    ctx.moveTo(car.x, car.y);
    ctx.lineTo(x, y);
    ctx.stroke();
    ctx.beginPath();
    ctx.arc(x, y, 0.7, 0, 2 * Math.PI);
    ctx.fill();
  });
}
