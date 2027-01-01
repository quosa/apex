import { expect, type Page, test } from "@playwright/test";
import race from "../../fixtures/pack_race.json" with { type: "json" };
import type { CarView, Sim } from "../src/sim";
import { WIDE_TEXT } from "./wide";

interface Snapshot {
  races: number;
  teams: string[];
  over: boolean;
  ticks: number;
  cars: CarView[];
  watched: number | null;
}
declare const apex: { sim: Sim; snapshot(): Snapshot };
const snapshot = (page: Page) => page.evaluate(() => apex.snapshot());

test.beforeEach(async ({ page }) => {
  await page.clock.install();
  await page.goto("/#pack=7");
  await page.waitForFunction(() => "apex" in window);
});

test("a race goes exactly as in the native build", async ({ page }) => {
  const result = await page.evaluate(async ({ track, laps }) => {
    const [ours, theirs] = [await apex.sim.loadDriver("pack.json"), await apex.sim.loadDriver()];
    const duel = apex.sim.newDuel(track, ours, theirs, laps);
    while (!duel.over()) duel.tick();
    const order = Array.from(duel.order());
    return { places: order.map((_, car) => order.indexOf(car)), bumps: Array.from(duel.bumps()) };
  }, race);
  expect(result).toEqual({ places: race.places, bumps: race.bumps });
});

test("8 cars race, can be followed, and start again with the grid swapped", async ({ page }) => {
  test.setTimeout(120_000);
  await page.setViewportSize({ width: 480, height: 270 });
  await expect(page.getByText("Lap 1 of 3")).toBeVisible();
  const { cars, teams, races } = await snapshot(page);
  expect(cars).toHaveLength(8);
  expect(races).toBe(1);

  await page.getByRole("button", { name: /^Place 3/ }).click();
  await expect(page.getByRole("button", { name: "Whole track" })).toBeVisible();
  expect((await snapshot(page)).watched).not.toBeNull();
  await page.getByRole("button", { name: "Whole track" }).click();

  // Every tick happens, with one frame per 90 ms.
  for (let frame = 0; frame < 1500 && !(await snapshot(page)).over; frame++) await page.clock.fastForward(90);
  await expect(page.locator("[data-title]")).toHaveText(/^(New AI wins|Old AI wins|A tie)$/);
  for (let frame = 0; frame < 70; frame++) await page.clock.fastForward(90);
  const next = await snapshot(page);
  expect(next.races).toBe(2);
  expect(next.teams).toEqual([teams[1], teams[0]]);
});

test("the race can be reached from the game and leads back to the same track", async ({ page }) => {
  await page.getByRole("button", { name: "Drive", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Track 7" })).toBeVisible();
  await page.getByRole("button", { name: "AI race" }).click();
  await expect(page.getByText("Lap 1 of 3")).toBeVisible();
});

for (const text of ["normal", "wide"]) {
  test(`nothing covers the track in a race, ${text} text`, async ({ page }) => {
    if (text === "wide") await page.addStyleTag({ content: WIDE_TEXT });
    for (const [width, height] of [
      [1180, 820], [844, 390], [390, 844], [870, 287], [667, 375], [667, 331], [375, 667], [375, 553],
    ] as const) {
      await page.setViewportSize({ width, height });
      await page.waitForFunction((width) => innerWidth === width, width);
      const { view, parts, cut } = await page.evaluate(() => {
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
      expect(cut, `text that does not fit ${screen}`).toEqual([]);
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
