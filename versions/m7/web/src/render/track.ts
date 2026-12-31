import type { Point, TrackView } from "../sim";

const GRASS = "#3f6b45";
const GRASS_STRIPE = "#3a6440";
const ASPHALT = "#4a4e55";
const STRIPE = 12;

/** Builds the shapes once and returns a function that draws them in world metres. */
export function trackPainter(track: TrackView) {
  const road = new Path2D();
  road.addPath(outline(track.left));
  road.addPath(outline(track.right));
  const edges = [outline(track.left), outline(track.right)];
  const centre = outline(track.centre);

  const xs = track.centre.map((p) => p[0]);
  const ys = track.centre.map((p) => p[1]);
  const margin = 200;
  const [x0, x1] = [Math.min(...xs) - margin, Math.max(...xs) + margin];
  const [y0, y1] = [Math.min(...ys) - margin, Math.max(...ys) + margin];
  const stripes = new Path2D();
  for (let x = x0; x < x1; x += 2 * STRIPE) stripes.rect(x, y0, STRIPE, y1 - y0);

  const line = startLine(track);

  return (ctx: CanvasRenderingContext2D) => {
    ctx.fillStyle = GRASS;
    ctx.fillRect(x0, y0, x1 - x0, y1 - y0);
    ctx.fillStyle = GRASS_STRIPE;
    ctx.fill(stripes);

    ctx.fillStyle = ASPHALT;
    ctx.fill(road, "evenodd");

    // Dashes give a sense of speed.
    ctx.strokeStyle = "rgb(255 255 255 / 0.16)";
    ctx.lineWidth = 0.25;
    ctx.setLineDash([4, 8]);
    ctx.stroke(centre);

    for (const edge of edges) {
      ctx.setLineDash([]);
      ctx.lineWidth = 0.9;
      ctx.strokeStyle = "#f2f2ee";
      ctx.stroke(edge);
      ctx.setLineDash([3, 3]);
      ctx.strokeStyle = "#d8402f";
      ctx.stroke(edge);
    }
    ctx.setLineDash([]);
    line(ctx);
  };
}

/** A chequered line across the first centreline point. */
function startLine({ centre, left, right }: TrackView) {
  const [cx, cy] = centre[0]!;
  const [lx, ly] = left[0]!;
  const [rx, ry] = right[0]!;
  const across = Math.hypot(lx - rx, ly - ry);
  const angle = Math.atan2(ly - ry, lx - rx);
  const size = across / 12;
  const dark = new Path2D();
  for (let i = 0; i < 12; i++) dark.rect(-across / 2 + i * size, (i % 2) * size - size, size, size);
  return (ctx: CanvasRenderingContext2D) => {
    ctx.save();
    ctx.translate(cx, cy);
    ctx.rotate(angle);
    ctx.fillStyle = "#f2f2ee";
    ctx.fillRect(-across / 2, -size, across, 2 * size);
    ctx.fillStyle = "#1c1f23";
    ctx.fill(dark);
    ctx.restore();
  };
}

export function outline(points: Point[]) {
  const path = new Path2D();
  for (const [x, y] of points) path.lineTo(x, y);
  path.closePath();
  return path;
}
