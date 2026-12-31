import type { CarView, TrackView } from "../sim";
import { outline } from "./track";

/** Draws the whole circuit, north up, into its own small canvas. */
export function minimap(canvas: HTMLCanvasElement, track: TrackView) {
  const ctx = canvas.getContext("2d")!;
  const path = outline(track.centre);
  const xs = track.centre.map((p) => p[0]);
  const ys = track.centre.map((p) => p[1]);
  const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  const scale = Math.min(canvas.width / (x1 - x0 + 40), canvas.height / (y1 - y0 + 40));

  return (cars: (CarView & { colour: string })[]) => {
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.setTransform(scale, 0, 0, -scale, canvas.width / 2, canvas.height / 2);
    ctx.translate(-(x0 + x1) / 2, -(y0 + y1) / 2);
    ctx.lineWidth = 7;
    ctx.strokeStyle = "rgb(255 255 255 / 0.75)";
    ctx.stroke(path);
    for (const car of cars) {
      ctx.fillStyle = car.colour;
      ctx.beginPath();
      ctx.arc(car.x, car.y, 11, 0, 2 * Math.PI);
      ctx.fill();
    }
  };
}
