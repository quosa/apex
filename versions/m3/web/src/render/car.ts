import type { CarSize, CarView } from "../sim";

export function drawCar(ctx: CanvasRenderingContext2D, car: CarView, size: CarSize, colour: string) {
  const { length, width, wheelbase } = size;
  const [l, w] = [length / 2, width / 2];
  ctx.save();
  ctx.translate(car.x, car.y);
  ctx.rotate(car.heading);

  ctx.fillStyle = "rgb(0 0 0 / 0.25)";
  ctx.fillRect(-l - 0.2, -w - 0.2, length + 0.4, width + 0.4);

  ctx.fillStyle = "#15181b";
  for (const [x, turn] of [[wheelbase / 2, car.steer], [-wheelbase / 2, 0]] as const) {
    for (const side of [-1, 1]) {
      ctx.save();
      ctx.translate(x, side * (w - 0.1));
      ctx.rotate(turn);
      ctx.fillRect(-0.4, -0.2, 0.8, 0.4);
      ctx.restore();
    }
  }

  ctx.fillStyle = colour;
  ctx.beginPath();
  ctx.roundRect(-l, -w + 0.15, length, width - 0.3, [0.4, 0.8, 0.8, 0.4]);
  ctx.fill();
  ctx.fillStyle = "#1d2a33";
  ctx.beginPath();
  ctx.roundRect(-0.9, -w + 0.4, 1.7, width - 0.8, 0.35);
  ctx.fill();
  ctx.restore();
}
