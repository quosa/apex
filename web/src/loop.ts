/** A pause longer than this is skipped instead of being simulated in one go. */
const LONGEST_FRAME = 0.1;

/**
 * Turns real time into fixed ticks. `draw` receives how far the display is
 * between the last two ticks (0 to 1), so motion is smooth at any refresh rate.
 */
export function startLoop(
  ticksPerSecond: number,
  tick: () => void,
  draw: (between: number, seconds: number) => void,
) {
  let last = performance.now();
  let owed = 0;
  const frame = (now: number) => {
    const seconds = Math.min(Math.max(now - last, 0) / 1000, LONGEST_FRAME);
    last = now;
    owed += seconds * ticksPerSecond;
    while (owed >= 1) {
      tick();
      owed -= 1;
    }
    draw(owed, seconds);
    requestAnimationFrame(frame);
  };
  requestAnimationFrame(frame);
}

/** Seconds as minutes and seconds: 0:43.33. */
export const clock = (seconds: number) =>
  `${Math.floor(seconds / 60)}:${(seconds % 60).toFixed(2).padStart(5, "0")}`;
