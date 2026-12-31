import { expect, test } from "@playwright/test";
import fingerprints from "../../fixtures/fingerprint.json" with { type: "json" };
import lap from "../../fixtures/lap.json" with { type: "json" };
import tracks from "../../fixtures/tracks.json" with { type: "json" };
import type { Sim } from "../src/sim";

declare const apex: { sim: Sim };

test.beforeEach(async ({ page }) => {
  await page.goto("/");
  await page.waitForFunction(() => "apex" in window);
});

test("the maths matches the native build", async ({ page }) => {
  const hashes = await page.evaluate(
    (cases) => cases.map((c) => apex.sim.fingerprint(c.seed, c.rounds)),
    fingerprints,
  );
  expect(hashes).toEqual(fingerprints.map((c) => c.hash));
});

test("the recorded lap ends in the same state as in the native build", async ({ page }) => {
  const result = await page.evaluate(({ actions, ticks }) => {
    const game = apex.sim.replay(null, actions, ticks);
    return { version: apex.sim.version, laps: Array.from(game.laps()), hash: game.hash() };
  }, lap);
  expect(result).toEqual({ version: lap.sim_version, laps: lap.laps, hash: lap.hash });
});

test("generated tracks and observations match the native build", async ({ page }) => {
  const seeds = tracks.tracks.map((track) => track.seed);
  const result = await page.evaluate((seeds) => {
    return seeds.map((seed) => {
      const game = apex.sim.newGame(seed);
      return { seed, hash: game.trackHash(), observation: Array.from(game.observation()), rule_lap: apex.sim.ruleLap(seed) };
    });
  }, seeds);
  // JSON holds the shortest text for a 32-bit number, so compare as 32-bit numbers.
  expect(result).toEqual(
    tracks.tracks.map((track) => ({
      ...track,
      observation: Array.from(Float32Array.from(track.observation)),
    })),
  );
});
