"""Scores a driver on the 100 frozen test tracks.

A driver is a function from observations, float32 (cars, 16), to actions, float32
(cars, 2). Every driver gets one attempt per track, from a standing start, with two
minutes to finish a lap.
"""

import json
from dataclasses import dataclass
from pathlib import Path
from typing import Callable

import apex_sim
import numpy as np

Driver = Callable[[np.ndarray], np.ndarray]

TEST_TRACKS = Path(__file__).parent / "test_tracks.json"


@dataclass
class Score:
    seeds: list[int]
    ticks: np.ndarray  # of each lap, 0 where the driver did not finish
    laps_driven: np.ndarray  # how far it got, 1 where it finished

    @property
    def finished(self) -> np.ndarray:
        return self.ticks > 0

    @property
    def seconds(self) -> np.ndarray:
        """Lap times, with NaN where the driver did not finish."""
        return np.where(self.finished, self.ticks / apex_sim.TICKS_PER_SECOND, np.nan)

    def lap_time_against(self, other: "Score") -> float:
        """Average lap time relative to `other` on the tracks both finished, minus 1.

        -0.15 means laps that are 15% shorter.
        """
        assert self.seeds == other.seeds
        both = self.finished & other.finished
        return float(self.ticks[both].sum() / other.ticks[both].sum() - 1)


def frozen_seeds() -> list[int]:
    """The test tracks, after checking that the generator still makes the same ones."""
    tracks = json.loads(TEST_TRACKS.read_text())["tracks"]
    for track in tracks:
        if apex_sim.generated_track(track["seed"])[0] != track["track"]:
            raise RuntimeError(f"test track {track['seed']} has changed")
    return [track["seed"] for track in tracks]


def evaluate(driver: Driver, seeds: list[int]) -> Score:
    gym = apex_sim.Gym.lineup(seeds)
    running = np.ones(len(gym), dtype=bool)
    # Laps driven when each attempt ended. A car that has finished may drive on.
    reached = np.zeros(len(gym))
    for _ in range(apex_sim.LAP_LIMIT // apex_sim.TICKS_PER_DECISION):
        actions = np.asarray(driver(gym.observe()), dtype=np.float32)
        _, crashed, _ = gym.step(actions)
        reached = np.where(running, gym.laps_driven(), reached)
        running &= ~crashed & (gym.first_laps() == 0)
        if not running.any():
            break
    ticks = gym.first_laps()
    return Score(seeds, ticks, np.where(ticks > 0, 1.0, reached))


def main() -> None:
    score = evaluate(apex_sim.rule_based, frozen_seeds())
    failed = [
        f"{seed} at {part:.0%}"
        for seed, part, ok in zip(score.seeds, score.laps_driven, score.finished)
        if not ok
    ]
    print("Rule-based driver on the test tracks")
    print(f"  finished     {score.finished.sum()} of {len(score.seeds)}")
    print(f"  average lap  {np.nanmean(score.seconds):.2f} s")
    print(f"  failed       {', '.join(failed) or 'none'}")


if __name__ == "__main__":
    main()
