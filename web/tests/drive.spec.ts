import { expect, type Page, test } from "@playwright/test";
import type { CarView, Sim } from "../src/sim";

interface Snapshot {
  phase: string;
  botDrives: boolean;
  seed: number | null;
  ticks: number;
  hash: string;
  actions: number[];
  car: CarView;
  pixelsPerMetre: number;
}
declare const apex: { sim: Sim; snapshot(): Snapshot };

const snapshot = (page: Page) => page.evaluate(() => apex.snapshot());

/** Presses or moves a finger on the touch controls. Works in every engine. */
async function finger(page: Page, area: string, type: string, x: number, y: number, id: number) {
  await page.evaluate(
    ([area, type, x, y, id]) => {
      const target = document.querySelector(`[data-${area}]`)!;
      // Made-up pointers cannot be captured, which is irrelevant here.
      (target as HTMLElement).setPointerCapture = () => {};
      target.dispatchEvent(
        new PointerEvent(type, { pointerId: id, clientX: x, clientY: y, pointerType: "touch", bubbles: true }),
      );
    },
    [area, type, x, y, id] as const,
  );
}

/**
 * Lets the game run until `done`, for at most 10 seconds of game time. The page clock is
 * under our control, so a machine that draws slowly gives the same result as a fast one.
 */
async function driveUntil(page: Page, done: (now: Snapshot) => boolean) {
  for (let step = 0; step < 100; step++) {
    if (done(await snapshot(page))) return;
    await page.clock.runFor(100);
  }
  const { phase, car } = await snapshot(page);
  throw new Error(`Never happened. Phase ${phase}, car ${JSON.stringify(car)}`);
}

test.beforeEach(async ({ page }) => {
  await page.clock.install();
  await page.goto("/");
  await page.waitForFunction(() => "apex" in window);
});

test("keyboard: drive, steer, crash, try again, and replay to the same state", async ({ page }) => {
  await expect(page.getByRole("heading", { name: "The circuit" })).toBeVisible();
  expect((await snapshot(page)).ticks).toBe(0);

  await page.keyboard.down("ArrowUp");
  await driveUntil(page, (now) => now.car.speed > 8);
  await page.keyboard.down("ArrowRight");
  await driveUntil(page, (now) => now.phase === "crashed");
  await expect(page.getByRole("heading", { name: "Off the track" })).toBeVisible();

  const end = await snapshot(page);
  expect(end.car.heading).toBeLessThan(0);
  const repeated = await page.evaluate(
    ({ actions, ticks }) => apex.sim.replay(null, actions, ticks).hash(),
    end,
  );
  expect(repeated).toBe(end.hash);

  await page.keyboard.up("ArrowRight");
  await page.keyboard.up("ArrowUp");
  await page.getByRole("button", { name: "Try again" }).click();
  await expect(page.getByRole("heading", { name: "The circuit" })).toBeVisible();
  expect((await snapshot(page)).car.speed).toBe(0);
});

test("touch: both thumbs work at once, and a thumb slides from gas to brake", async ({ page }) => {
  const box = (name: string) => page.locator(`[data-${name}]`).boundingBox();
  const middle = async (name: string) => {
    const { x, y, width, height } = (await box(name))!;
    return [x + width / 2, y + height / 2] as const;
  };
  // Show the touch controls also where the test runs as a desktop.
  await finger(page, "stick", "pointerdown", 100, 300, 9);
  await finger(page, "stick", "pointerup", 100, 300, 9);
  const [gasX, gasY] = await middle("gas");
  const [brakeX, brakeY] = await middle("brake");

  await finger(page, "pedals", "pointerdown", gasX, gasY, 1);
  await driveUntil(page, (now) => now.car.speed > 4);
  await finger(page, "stick", "pointerdown", 100, 300, 2);
  await finger(page, "stick", "pointermove", 60, 300, 2);
  await driveUntil(page, (now) => now.car.steer > 0.01);
  await finger(page, "stick", "pointermove", 160, 300, 2);
  await driveUntil(page, (now) => now.car.steer < -0.01);
  await finger(page, "stick", "pointerup", 160, 300, 2);

  await finger(page, "pedals", "pointermove", brakeX, brakeY, 1);
  await driveUntil(page, (now) => now.car.speed === 0);
  expect((await snapshot(page)).phase).toBe("driving");
});

test("the page pauses when it loses focus", async ({ page }) => {
  await page.keyboard.down("ArrowUp");
  await driveUntil(page, (now) => now.phase === "driving");
  await page.evaluate(() => window.dispatchEvent(new Event("blur")));
  await expect(page.getByRole("heading", { name: "Paused" })).toBeVisible();
  await page.getByRole("button", { name: "Continue" }).click();
  expect((await snapshot(page)).phase).toBe("driving");
});

// Fonts differ between devices, so the layout needs room for wider text.
for (const text of ["normal", "wide"]) {
  test(`controls and readouts fit on the screen in both orientations, ${text} text`, async ({ page }) => {
    if (text === "wide") {
      await page.addStyleTag({ content: "* { letter-spacing: 0.06em !important; }" });
    }
    await finger(page, "stick", "pointerdown", 100, 300, 9);
    await finger(page, "stick", "pointerup", 100, 300, 9);
    await page.getByRole("button", { name: "Rays" }).click();
    // 870x287 is a recent iPhone held sideways in Safari with its tab bar.
  // The smallest is an iPhone 6, also with Safari's bars taking part of its height.
    for (const [width, height] of [[844, 390], [390, 844], [667, 375], [667, 331], [870, 287], [375, 667], [375, 553], [1180, 820]] as const) {
      await page.setViewportSize({ width, height });
      for (const name of ["lap", "speed", "rays", "senses", "camera", "restart", "map", "gas", "brake", "base"]) {
        const box = await page.locator(`[data-${name}]`).boundingBox();
      if (name === "senses" && !box) continue; // Hidden on a low screen while a message shows.
      if (!box) throw new Error(`${name} is missing`);
        const where = `${name} at ${width}x${height}`;
        expect(box.x, where).toBeGreaterThanOrEqual(0);
        expect(box.y, where).toBeGreaterThanOrEqual(0);
        expect(box.x + box.width, where).toBeLessThanOrEqual(width);
        expect(box.y + box.height, where).toBeLessThanOrEqual(height);
      }
      const map = (await page.locator("[data-map]").boundingBox())!;
    const gas = (await page.locator("[data-gas]").boundingBox())!;
    expect(map.y + map.height, `map covers gas at ${width}x${height}`).toBeLessThanOrEqual(gas.y);
    const senses = await page.locator("[data-senses]").boundingBox();
    const base = (await page.locator("[data-base]").boundingBox())!;
    if (senses) expect(senses.y + senses.height, `senses cover the stick at ${width}x${height}`).toBeLessThanOrEqual(base.y);
    // The first thing a player reads must not cover a button or the map.
      const message = (await page.locator("[data-message]").boundingBox())!;
      for (const name of ["rays", "camera", "restart", "map", "gas", "brake", "base", "senses"]) {
        const box = await page.locator(`[data-${name}]`).boundingBox();
      if (name === "senses" && !box) continue; // Hidden on a low screen while a message shows.
      if (!box) throw new Error(`${name} is missing`);
        const apart =
          box.x >= message.x + message.width ||
          box.x + box.width <= message.x ||
          box.y >= message.y + message.height ||
          box.y + box.height <= message.y;
        expect(apart, `message covers ${name} at ${width}x${height}`).toBe(true);
      }
    }
  });
}

test("touch: a full lap can be driven, timed and saved as the best", async ({ page }) => {
  test.setTimeout(120_000);
  // The page clock runs faster than real time. Every tick happens, with one frame per decision.
  await page.setViewportSize({ width: 480, height: 270 });
  await finger(page, "pedals", "pointerdown", 400, 200, 1);
  await finger(page, "stick", "pointerdown", 100, 200, 2);

  const lapsDone = () => page.locator("[data-last]").textContent();
  for (let decision = 0; decision < 1500 && (await lapsDone()) === "–"; decision++) {
    await page.evaluate(() => {
      const { car } = apex.snapshot();
      const flat = apex.sim.newGame(null).centre();
      const count = flat.length / 2;
      const point = (i: number) => [flat[2 * (i % count)]!, flat[2 * (i % count) + 1]!] as const;
      const distance = (i: number) => Math.hypot(point(i)[0] - car.x, point(i)[1] - car.y);
      let here = 0;
      for (let i = 1; i < count; i++) if (distance(i) < distance(here)) here = i;
      const bearing = (i: number) => {
        const angle = Math.atan2(point(i)[1] - car.y, point(i)[0] - car.x) - car.heading;
        return Math.atan2(Math.sin(angle), Math.cos(angle));
      };

      // Aim about 10 m ahead. Slow down when the road 45 m ahead is off to one side.
      const slide = Math.max(-1, Math.min(1, -2.5 * bearing(here + 3)));
      const target = Math.abs(bearing(here + 12)) > 0.3 ? 11 : 20;
      const send = (area: string, id: number, x: number) =>
        document
          .querySelector(`[data-${area}]`)!
          .dispatchEvent(new PointerEvent("pointermove", { pointerId: id, clientX: x, clientY: 200 }));
      send("stick", 2, 100 + 56 * slide);
      send("pedals", 1, car.speed < target ? 470 : 250);
    });
    await page.clock.fastForward(1000 / 15);
  }

  const last = await lapsDone();
  expect(last, (await snapshot(page)).phase).toMatch(/^[01]:\d\d\.\d\d$/);
  await expect(page.locator("[data-best]")).toHaveText(last!);
  await page.goto("/");
  await expect(page.locator("[data-best]")).toHaveText(last!);
});

test("a new track can be driven, survives a reload, and leads back to the circuit", async ({ page }) => {
  await page.getByRole("button", { name: "New track" }).click();
  const { seed } = await snapshot(page);
  expect(seed).toBeGreaterThan(0);
  await expect(page.getByRole("heading", { name: `Track ${seed}` })).toBeVisible();

  await page.keyboard.down("ArrowUp");
  await driveUntil(page, (now) => now.car.speed > 5);
  await page.keyboard.up("ArrowUp");
  const end = await snapshot(page);
  const repeated = await page.evaluate(
    ({ seed, actions, ticks }) => apex.sim.replay(seed, actions, ticks).hash(),
    end,
  );
  expect(repeated).toBe(end.hash);

  await page.reload();
  await expect(page.getByRole("heading", { name: `Track ${seed}` })).toBeVisible();
  await page.getByRole("button", { name: "Circuit" }).click();
  await expect(page.getByRole("heading", { name: "The circuit" })).toBeVisible();
  expect((await snapshot(page)).seed).toBeNull();
});

test("the rays overlay shows what the car sees", async ({ page }) => {
  const senses = page.locator("[data-senses]");
  await expect(senses).toBeHidden();
  await page.getByRole("button", { name: "Rays" }).click();
  await expect(senses).toBeVisible();
  await page.keyboard.down("ArrowUp");
  await driveUntil(page, (now) => now.car.speed > 10);
  await expect(page.locator("[data-seen-speed]")).toHaveText(/^0\.2\d$/);
  await expect(page.locator("[data-progress]")).toHaveText(/^[1-9]%$/);
  await page.getByRole("button", { name: "Rays" }).click();
  await expect(senses).toBeHidden();
});

test("the bot can be watched, laps in its announced time, and hands the car back", async ({ page }) => {
  test.setTimeout(120_000);
  await page.setViewportSize({ width: 480, height: 270 });
  const announced = await page.locator("[data-bot]").textContent();
  expect(announced).toMatch(/^[01]:\d\d\.\d\d$/);

  await page.getByRole("button", { name: "Watch bot" }).click();
  await expect(page.getByText("The bot is driving")).toBeVisible();
  for (let frame = 0; frame < 700; frame++) {
    if ((await page.locator("[data-last]").textContent()) !== "–") break;
    await page.clock.fastForward(90);
  }
  await expect(page.locator("[data-last]")).toHaveText(announced!);
  await expect(page.locator("[data-best]")).toHaveText("–");

  await page.getByRole("button", { name: "Drive yourself" }).click();
  await expect(page.getByRole("heading", { name: "The circuit" })).toBeVisible();
  expect((await snapshot(page)).botDrives).toBe(false);
});

test("the road stays wide enough to read on a phone held sideways in Safari", async ({ page }) => {
  await page.setViewportSize({ width: 870, height: 287 });
  await page.keyboard.down("ArrowUp");
  await driveUntil(page, (now) => now.car.speed > 24);
  const { pixelsPerMetre } = await snapshot(page);
  // The road is 12 m wide.
  expect(12 * pixelsPerMetre).toBeGreaterThan(60);
});

test("the page can fill the screen where the browser allows it", async ({ page, browserName }) => {
  test.skip(browserName === "webkit", "Safari on iPhone does not allow it");
  await page.getByRole("button", { name: "Full screen" }).click();
  await page.waitForFunction(() => document.fullscreenElement !== null);
  await expect(page.locator("[data-fullscreen]")).toBeHidden();
  await page.keyboard.press("f");
  await page.waitForFunction(() => document.fullscreenElement === null);
  await expect(page.locator("[data-fullscreen]")).toBeVisible();
});
