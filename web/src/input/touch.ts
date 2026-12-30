import type { InputSource } from "./types";

/** Thumb travel from the touch point to full stick, in CSS pixels. */
const TRAVEL = 56;

/**
 * A floating stick on the left and two pedals on the right.
 *
 * The stick is centred wherever the thumb lands. If the thumb goes past full
 * travel the centre follows, so steering back always responds at once.
 */
export function touch(root: HTMLElement, onUse: () => void): InputSource {
  const stickArea = root.querySelector<HTMLElement>("[data-stick]")!;
  const base = root.querySelector<HTMLElement>("[data-base]")!;
  const pedalArea = root.querySelector<HTMLElement>("[data-pedals]")!;
  const brake = root.querySelector<HTMLElement>("[data-brake]")!;
  const gas = root.querySelector<HTMLElement>("[data-gas]")!;
  let stick = 0;
  let pedal = 0;

  const showStick = () => base.style.setProperty("--stick", String(stick));
  let centre = 0;
  track(stickArea, {
    start(event) {
      onUse();
      const area = stickArea.getBoundingClientRect();
      centre = event.clientX;
      base.style.left = `${event.clientX - area.left}px`;
      base.style.top = `${event.clientY - area.top}px`;
      base.classList.add("held");
    },
    move(event) {
      const area = stickArea.getBoundingClientRect();
      const offset = event.clientX - centre;
      const beyond = offset - Math.min(TRAVEL, Math.max(-TRAVEL, offset));
      centre += beyond;
      base.style.left = `${centre - area.left}px`;
      stick = (event.clientX - centre) / TRAVEL;
      showStick();
    },
    end() {
      stick = 0;
      showStick();
      base.classList.remove("held");
      base.style.left = base.style.top = "";
    },
  });

  const setPedal = (value: number) => {
    pedal = value;
    gas.classList.toggle("held", value > 0);
    brake.classList.toggle("held", value < 0);
  };
  const pressPedal = (event: PointerEvent) => {
    // The boundary runs between the two pedals, so a thumb can slide across without looking.
    const boundary = (brake.getBoundingClientRect().right + gas.getBoundingClientRect().left) / 2;
    setPedal(event.clientX < boundary ? -1 : 1);
  };
  track(pedalArea, {
    start(event) {
      onUse();
      pressPedal(event);
    },
    move: pressPedal,
    end: () => setPedal(0),
  });

  return {
    read: () => ({ stick, pedal }),
    release() {
      stickArea.dispatchEvent(new Event("release"));
      pedalArea.dispatchEvent(new Event("release"));
    },
  };
}

interface Handlers {
  start(event: PointerEvent): void;
  move(event: PointerEvent): void;
  end(): void;
}

/** Follows one finger per area, so each thumb is independent of the other. */
function track(area: HTMLElement, { start, move, end }: Handlers) {
  let finger: number | null = null;
  area.addEventListener("pointerdown", (event) => {
    if (finger !== null) return;
    finger = event.pointerId;
    area.setPointerCapture(finger);
    start(event);
  });
  area.addEventListener("pointermove", (event) => {
    if (event.pointerId === finger) move(event);
  });
  const stop = (event: Event) => {
    if (finger === null) return;
    if (event instanceof PointerEvent && event.pointerId !== finger) return;
    finger = null;
    end();
  };
  for (const name of ["pointerup", "pointercancel", "lostpointercapture", "release"]) {
    area.addEventListener(name, stop);
  }
}
