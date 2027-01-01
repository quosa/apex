"""Picks the best pack driver and lets it race the step 6 driver on the 100 test tracks.

  python train/judge_pack.py runs/pack-0 runs/pack-1 runs/pack-2

Races on check tracks choose the moment of each run, and then the run: the one that wins
most, of those that cause fewer bumps than their rivals. The test tracks have no say in it.
The driver goes to web/public/pack.json, and one of its races to fixtures/pack_race.json,
so the browser can be checked against it.
"""

import argparse
import json
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import apex_sim
import numpy as np

from judge import frozen_seeds
from pack import first_driver, races
from ppo import ANY, ROOT
from stages import numbers

MOMENTS = 12  # from the second half of a run
CHOOSING = ANY.check[100:200]
CONFIRMING = ANY.check[200:400]


def best_moment(run: Path, first: list[float]) -> tuple[float, int, list[float]]:
    policies = np.load(run / "policies.npy")
    updates = np.linspace(len(policies) // 2, len(policies) - 1, MOMENTS).astype(int)

    def won(update):
        result = races(numbers(policies[update]), first, CHOOSING)
        return result["won"] if result["bumps"] < result["rival_bumps"] else 0.0

    with ThreadPoolExecutor(2) as pool:
        scores = list(pool.map(won, updates))
    best = int(np.argmax(scores))
    return scores[best], int(updates[best]), numbers(policies[updates[best]])


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("runs", type=Path, nargs="+")
    parser.add_argument("--check-only", action="store_true", help="leave the test tracks alone")
    args = parser.parse_args()
    first = first_driver()
    found = []
    for run in args.runs:
        won, update, policy = best_moment(run, first)
        found.append((won, run.name, update, policy))
        print(f"{run.name}, update {update}: won {won:.1%} when chosen", flush=True)
        print(f"  other check tracks  {races(policy, first, CONFIRMING)}", flush=True)
        if not args.check_only:
            print(f"  test tracks         {races(policy, first, frozen_seeds())}", flush=True)
    if args.check_only:
        return

    _, run, update, policy = max(found)
    content = {"sim_version": apex_sim.SIM_VERSION, "run": run, "update": update, "policy": policy}
    path = ROOT / "web/public/pack.json"
    path.write_text(json.dumps(content, separators=(",", ":")) + "\n")
    print(f"{run} goes to {path.relative_to(ROOT)}")
    write_race(policy, first)


def write_race(policy: list[float], first: list[float]):
    """The race the page shows first on track 7."""
    places, ticks, crashed, bumps = apex_sim.drive_races([7], [[0, 1] * 4], [policy, first], 3)
    race = {"places": places, "ticks": ticks, "crashed": crashed, "bumps": bumps}
    race = {name: values[0].tolist() for name, values in race.items()}
    content = {"sim_version": apex_sim.SIM_VERSION, "track": 7, "laps": 3} | race
    (ROOT / "fixtures/pack_race.json").write_text(json.dumps(content) + "\n")


if __name__ == "__main__":
    main()
