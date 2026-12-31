import { expect, type Page, test } from "@playwright/test";
import driverLaps from "../../fixtures/driver_laps.json" with { type: "json" };
import type { Ghost } from "../src/race";
import type { CarView, Driver, Sim } from "../src/sim";
import { WIDE_TEXT } from "./wide";

interface Snapshot {
  phase: string;
  pilot: string;
  seed: number | null;
  ticks: number;
  hash: string;
  actions: number[];
  car: CarView;
  pixelsPerMetre: number;
  ghost: { car: CarView; gap: number } | null;
}
declare const apex: { sim: Sim; snapshot(): Snapshot; newGhost(seed: number, driver: Driver): Ghost };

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

interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/**
 * Measures all the named parts at once, leaving out the hidden ones. One question per
 * part takes too long on CI, where WebKit answers only after drawing a frame.
 */
async function measure(page: Page, width: number, names: string[]) {
  await page.waitForFunction((width) => innerWidth === width, width);
  return page.evaluate((names) => {
    const boxes: Record<string, Box> = {};
    for (const name of names) {
      const { left, top, right, bottom } = document
        .querySelector(`[data-${name}]`)!
        .getBoundingClientRect();
      if (right > left) boxes[name] = { left, top, right, bottom };
    }
    return boxes;
  }, names);
}

const SCREENS = [
  [1180, 820],
  [844, 390],
  [390, 844],
  // A recent iPhone held sideways in Safari with its tab bar.
  [870, 287],
  // The smallest is an iPhone 6, also with Safari's bars taking part of its height.
  [667, 375],
  [667, 331],
  [375, 667],
  [375, 553],
] as const;

// Fonts differ between devices, so the layout needs room for wider text.
for (const text of ["normal", "wide"]) {
  test(`controls and readouts fit on the screen in both orientations, ${text} text`, async ({ page }) => {
    if (text === "wide") {
      await page.addStyleTag({ content: WIDE_TEXT });
    }
    await finger(page, "stick", "pointerdown", 100, 300, 9);
    await finger(page, "stick", "pointerup", 100, 300, 9);
    await page.getByRole("button", { name: "Rays" }).click();
    // The fullest screen: a generated track, with a race against the learned driver.
    await page.evaluate(() => (location.hash = "track=7"));
    await page.getByRole("button", { name: "Ghost: off" }).click();
    await expect(page.locator("[data-gap]")).toBeVisible();

    const parts = ["lap", "speed", "rays", "senses", "camera", "restart", "map", "gas", "brake", "base"];
    for (const [width, height] of SCREENS) {
      await page.setViewportSize({ width, height });
      const { message, ...boxes } = await measure(page, width, [...parts, "message"]);
      const screen = `at ${width}x${height}`;

      // On a low screen the readings give way to the message.
      const expected = height < 320 ? parts.filter((name) => name !== "senses") : parts;
      expect(Object.keys(boxes), screen).toEqual(expected);
      for (const [name, box] of Object.entries(boxes)) {
        expect(box.left, `${name} ${screen}`).toBeGreaterThanOrEqual(0);
        expect(box.top, `${name} ${screen}`).toBeGreaterThanOrEqual(0);
        expect(box.right, `${name} ${screen}`).toBeLessThanOrEqual(width);
        expect(box.bottom, `${name} ${screen}`).toBeLessThanOrEqual(height);
      }

      const { map, gas, senses, base } = boxes;
      expect(map!.bottom, `map covers gas ${screen}`).toBeLessThanOrEqual(gas!.top);
      if (senses) {
        expect(senses.bottom, `senses cover the stick ${screen}`).toBeLessThanOrEqual(base!.top);
      }

      // The first thing a player reads must not cover a button or the map.
      for (const name of ["rays", "camera", "restart", "map", "gas", "brake", "base", "senses"]) {
        const box = boxes[name];
        if (!box) continue;
        const apart =
          box.left >= message!.right ||
          box.right <= message!.left ||
          box.top >= message!.bottom ||
          box.bottom <= message!.top;
        expect(apart, `message covers ${name} ${screen}`).toBe(true);
      }
    }
  });
}

test("touch: a full lap can be driven, timed, saved as the best and compared with the ghost", async ({ page }) => {
  test.setTimeout(120_000);
  // The page clock runs faster than real time. Every tick happens, with one frame per decision.
  await page.setViewportSize({ width: 480, height: 270 });
  await page.getByRole("button", { name: "Ghost: off" }).click();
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
  const seconds = (text: string) => Number(text.split(":")[0]) * 60 + Number(text.split(":")[1]);
  const behind = seconds(last!) - seconds((await page.locator("[data-bot]").textContent())!);
  const result = /^Lost by (\d+\.\d\d) s$/.exec((await page.locator("[data-gap]").textContent())!);
  // Three rounded numbers.
  expect(Math.abs(Number(result?.[1]) - behind)).toBeLessThan(0.02);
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

for (const [pilot, key, text] of [["bot", "b", "The bot is driving"], ["ai", "i", "The AI is driving"]] as const) {
  test(`the ${pilot} can be watched, laps in its announced time, and hands the car back`, async ({ page }) => {
    test.setTimeout(120_000);
    await page.setViewportSize({ width: 480, height: 270 });
    // A track that nothing was trained on.
    await page.evaluate(() => (location.hash = "track=7"));
    await expect(page.getByRole("heading", { name: "Track 7" })).toBeVisible();
    await expect(page.locator("[data-ai]")).not.toHaveText("–");
    const announced = await page.locator(`[data-${pilot}]`).textContent();
    expect(announced).toMatch(/^[01]:\d\d\.\d\d$/);

    if (pilot === "ai") await page.getByRole("button", { name: "Watch AI" }).click();
    else await page.keyboard.press(key);
    await expect(page.getByText(text)).toBeVisible();
    for (let frame = 0; frame < 700; frame++) {
      if ((await page.locator("[data-last]").textContent()) !== "–") break;
      await page.clock.fastForward(90);
    }
    await expect(page.locator("[data-last]")).toHaveText(announced!);
    await expect(page.locator("[data-best]")).toHaveText("–");

    await page.getByRole("button", { name: "Drive yourself" }).click();
    await expect(page.getByRole("heading", { name: "Track 7" })).toBeVisible();
    expect((await snapshot(page)).pilot).toBe("player");
  });
}

test("the learned driver laps the test tracks in the times of the evaluation script", async ({ page }) => {
  const laps = await page.evaluate(async (tracks) => {
    const driver = await apex.sim.loadDriver();
    return tracks.map((track) => driver.lap(track) ?? 0);
  }, driverLaps.tracks);
  expect(laps).toHaveLength(100);
  expect(laps).toEqual(driverLaps.ticks);
});

for (const [rival, presses] of [["bot", 1], ["AI", 2]] as const) {
  test(`race: the ${rival} starts with the player and pulls away`, async ({ page }) => {
    test.setTimeout(120_000);
    await page.setViewportSize({ width: 480, height: 270 });
    const gap = page.locator("[data-gap]");
    await expect(gap).toBeHidden();
    await expect(page.locator("[data-ai]")).not.toHaveText("–");
    for (let press = 0; press < presses; press++) await page.getByRole("button", { name: /^Ghost/ }).click();
    await expect(page.getByRole("button", { name: `Ghost: ${rival}` })).toBeVisible();
    await expect(gap).toHaveText(`Race the ${rival}`);
    // It waits on the line for as long as the player does.
    await page.clock.fastForward(90);
    const { ghost, car } = await snapshot(page);
    expect(ghost!.car).toEqual(car);

    await page.keyboard.down("ArrowUp");
    await driveUntil(page, (now) => now.ticks > 12);
    await page.keyboard.up("ArrowUp");
    await driveUntil(page, (now) => now.ghost!.gap < -60);
    await expect(gap).toHaveText(/^\d+\.\d s behind$/);
    expect((await snapshot(page)).ghost!.car.crashed).toBe(false);

    await page.getByRole("button", { name: "Restart" }).click();
    const again = await snapshot(page);
    expect(again.ghost!.gap).toBe(0);
    expect(again.ghost!.car).toEqual(again.car);
    for (let press = presses; press < 3; press++) await page.getByRole("button", { name: /^Ghost/ }).click();
    await expect(gap).toBeHidden();
    expect((await snapshot(page)).ghost).toBeNull();
  });
}

test("race: the gap is the time between the two cars, ahead and behind", async ({ page }) => {
  // The learned driver against itself, one started later: the gap is the delay, either way round.
  const gaps = await page.evaluate(async () => {
    const driver = await apex.sim.loadDriver();
    const drive = (game: ReturnType<Sim["newGame"]>) => (game.controlByDriver(driver), game.tick());
    const player = apex.sim.newGame(7);
    const early = apex.sim.newGame(7);
    for (let i = 0; i < 90; i++) drive(early);
    const [behind, ahead] = [apex.newGhost(7, driver), apex.newGhost(7, driver)];
    for (let i = 0; i < 1200; i++) {
      if (i >= 90) drive(player);
      behind.tick(player.distance());
      ahead.tick(early.distance());
      drive(early);
    }
    return [behind.gap, ahead.gap];
  });
  expect(gaps[0]).toBe(-90);
  expect(gaps[1]).toBeGreaterThanOrEqual(88);
  expect(gaps[1]).toBeLessThanOrEqual(90);
});

test("the road stays wide enough to read on a phone held sideways in Safari", async ({ page }) => {
  await page.setViewportSize({ width: 870, height: 287 });
  await page.keyboard.down("ArrowUp");
  await driveUntil(page, (now) => now.car.speed > 24);
  const { pixelsPerMetre } = await snapshot(page);
  // The road is 12 m wide.
  expect(12 * pixelsPerMetre).toBeGreaterThan(60);
});
