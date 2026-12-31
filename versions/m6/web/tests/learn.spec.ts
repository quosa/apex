import { expect, type Page, test } from "@playwright/test";
import learned from "../../fixtures/learned.json" with { type: "json" };
import type { CarView, Sim } from "../src/sim";
import { WIDE_TEXT } from "./wide";

interface Snapshot {
  stage: number;
  over: boolean;
  ticks: number;
  cars: CarView[];
  reached: number[];
  laps: number[];
}
declare const apex: { sim: Sim; snapshot(): Snapshot };
const snapshot = (page: Page) => page.evaluate(() => apex.snapshot());

/**
 * Lets the cars drive until `done`, for at most 20 seconds of their time. Every tick
 * happens, but only one frame in 90 ms is drawn: WebKit draws slowly on CI.
 */
async function watchUntil(page: Page, done: (now: Snapshot) => boolean) {
  for (let frame = 0; frame < 222; frame++) {
    if (done(await snapshot(page))) return;
    await page.clock.fastForward(90);
  }
  throw new Error("Never happened.");
}

test.beforeEach(async ({ page }) => {
  await page.clock.install();
  await page.goto("/#learn");
  await page.waitForFunction(() => "apex" in window);
});

test("every stage goes exactly as in the native build", async ({ page }) => {
  test.setTimeout(120_000);
  const results = await page.evaluate(async () => {
    const { cars, seed, stages } = await (await fetch("./learning.json")).json();
    return stages.map((stage: any) => {
      const swarm = apex.sim.newSwarm(null, stage.policy, cars, seed);
      while (!swarm.over()) swarm.tick();
      const laps = Array.from(swarm.firstLaps()).filter((lap) => lap > 0);
      const best_lap = laps.length ? Math.min(...laps) : null;
      return { native: stage.circuit, here: { ticks: swarm.now(), finished: laps.length, best_lap } };
    });
  });
  expect(results.length).toBeGreaterThan(5);
  for (const { native, here } of results) expect(here).toEqual(native);
});

test("the drivers of all three training runs lap as in the native build", async ({ page }) => {
  const laps = await page.evaluate((runs) => {
    return runs.map(({ policy }) => {
      const swarm = apex.sim.newSwarm(null, policy, 1, 1);
      while (!swarm.over()) swarm.tick();
      return swarm.firstLaps()[0];
    });
  }, learned.runs);
  expect(laps).toEqual(learned.runs.map((run) => run.lap));
});

test("the stages play one after the other, and a tap chooses one", async ({ page }) => {
  test.setTimeout(120_000);
  await page.setViewportSize({ width: 480, height: 270 });
  await expect(page.getByText("Stage 1 of 9")).toBeVisible();
  await expect(page.locator("[data-practice]")).toHaveText("none");
  await watchUntil(page, (now) => now.stage === 1);
  await expect(page.getByText("Stage 2 of 9")).toBeVisible();

  await page.getByRole("button", { name: /^Stage 9/ }).click();
  await expect(page.locator("[data-practice]")).toHaveText("134 hours");
  await watchUntil(page, (now) => now.ticks >= 120);
  const { cars, reached } = await snapshot(page);
  expect(cars).toHaveLength(64);
  expect(new Set(cars.map((car) => car.x)).size).toBe(64);
  expect(Math.max(...reached)).toBeGreaterThan(0);

  await page.getByRole("button", { name: "Follow" }).click();
  await expect(page.getByRole("button", { name: "Whole track" })).toBeVisible();
});

test("the training can be watched on any track", async ({ page }) => {
  await page.evaluate(() => (location.hash = "track=7"));
  await expect(page.getByRole("heading", { name: "Track 7" })).toBeVisible();
  await page.getByRole("button", { name: "Training" }).click();
  await expect(page.getByText("Stage 1 of 9")).toBeVisible();
  const [here, circuit] = await page.evaluate(() => [apex.snapshot().cars[0]!, apex.sim.newGame(null).cars()] as const);
  expect(here.x).not.toBeCloseTo(circuit[0]!, 1);
  await page.getByRole("button", { name: "Drive", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Track 7" })).toBeVisible();
});

test("the training screen and the game lead to each other", async ({ page }) => {
  await page.getByRole("button", { name: "Drive", exact: true }).click();
  await page.getByRole("button", { name: "Training" }).click();
  await expect(page.getByText("Stage 1 of 9")).toBeVisible();
});

for (const text of ["normal", "wide"]) {
  test(`nothing covers the track on the training screen, ${text} text`, async ({ page }) => {
    if (text === "wide") {
      await page.addStyleTag({ content: WIDE_TEXT });
    }
    // The longest text on the screen.
    await page.getByRole("button", { name: /^Stage 4/ }).click();
    for (const [width, height] of [
      [1180, 820], [844, 390], [390, 844], [870, 287], [667, 375], [667, 331], [375, 667], [375, 553],
    ] as const) {
      await page.setViewportSize({ width, height });
      await page.waitForFunction((width) => innerWidth === width, width);
      const found = await page.evaluate(() => {
        const box = (selector: string) => {
          const { left, top, right, bottom } = document.querySelector(selector)!.getBoundingClientRect();
          return { left, top, right, bottom };
        };
        const cut = Array.from(document.querySelectorAll<HTMLElement>(".learn *"))
          .filter((part) => part.scrollWidth > part.clientWidth + 1 && part.clientWidth > 0)
          .map((part) => part.textContent);
        return { view: box(".view"), parts: [".facts", ".learn .buttons", ".stages"].map(box), cut };
      });
      const screen = `at ${width}x${height}`;
      const { view, parts, cut } = found;
      expect(cut, `text that does not fit ${screen}`).toEqual([]);
      // Room for a track that is about 290 m by 230 m, at 0.8 pixels per metre or more.
      expect(Math.min((view.right - view.left) / 306, (view.bottom - view.top) / 246), screen).toBeGreaterThan(0.8);
      const apart = (a: typeof view, b: typeof view) =>
        a.left >= b.right || a.right <= b.left || a.top >= b.bottom || a.bottom <= b.top;
      const all = [view, ...parts];
      all.forEach((a, i) => {
        expect(a.left >= 0 && a.top >= 0 && a.right <= width && a.bottom <= height, `part ${i} ${screen}`).toBe(true);
        for (const b of all.slice(i + 1)) expect(apart(a, b), `part ${i} is covered ${screen}`).toBe(true);
      });
    }
  });
}
