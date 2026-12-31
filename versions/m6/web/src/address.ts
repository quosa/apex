import type { Seed } from "./sim";

/** Reads the track from an address that ends in #track=123 or #learn=123. */
export function seedInAddress(): Seed {
  const number = /^#(?:track|learn)=(\d{1,10})$/.exec(location.hash)?.[1];
  const seed = Number(number);
  return number !== undefined && seed < 2 ** 32 ? seed : null;
}
