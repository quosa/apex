import type { InputSource } from "./types";

const DRIVING_KEYS = new Set([
  "ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "KeyA", "KeyD", "KeyW", "KeyS",
]);

/** Arrow keys or WASD. `onUse` runs whenever a driving key goes down. */
export function keyboard(onUse: () => void): InputSource {
  const down = new Set<string>();
  addEventListener("keydown", (event) => {
    if (!DRIVING_KEYS.has(event.code) || event.ctrlKey || event.metaKey || event.altKey) return;
    event.preventDefault();
    down.add(event.code);
    onUse();
  });
  addEventListener("keyup", (event) => down.delete(event.code));

  const held = (...codes: string[]) => (codes.some((code) => down.has(code)) ? 1 : 0);
  return {
    read() {
      const brake = held("ArrowDown", "KeyS");
      return {
        stick: held("ArrowRight", "KeyD") - held("ArrowLeft", "KeyA"),
        pedal: brake ? -1 : held("ArrowUp", "KeyW"),
      };
    },
    release: () => down.clear(),
  };
}
