"""Picks the best moment of each training run and judges it on the 100 test tracks.

  python train/judge.py runs/any-0 runs/any-1 runs/any-2

The moment is chosen by the check tracks in the log: the shortest laps among the moments that
finish at least 99.5% of them, or the most reliable moment if none does. The test tracks have no say in it, so their result is what to expect on a new track.
The best run by the same measure goes to web/public/driver.json, which the game loads. Its laps
go to fixtures/driver_laps.json, so the browser can be checked against them. Lap times are from Rust.
"""

import argparse
import csv
import json
import sys
from pathlib import Path

import apex_sim
import numpy as np

from ppo import ROOT, evaluate
from stages import numbers

sys.path.insert(0, str(ROOT / "eval"))
from evaluate import frozen_seeds  # noqa: E402


RELIABLE = 0.995


def best_update(run: Path) -> tuple[float, float, int]:
    """How far from reliable, lap time against the rule, and the update."""
    rows = [row for row in csv.DictReader(open(run / "log.csv")) if row["against_rule"]]
    return min(
        (max(0.0, RELIABLE - float(r["finished"])), float(r["against_rule"]), int(r["update"]))
        for r in rows
    )


def judge(run: Path, seeds: list[int], rule) -> tuple:
    missed, against, update = best_update(run)
    policy = numbers(np.load(run / "policies.npy")[update])
    score = evaluate(lambda seen: apex_sim.policy_mean(policy, seen), seeds)
    failed = [f"{s} at {part:.0%}" for s, part in zip(seeds, score.laps_driven) if part < 1]
    print(f"{run.name}, update {update}")
    print(f"  check tracks  laps {against:+.1%} against the rule, {missed:.1%} short of reliable")
    print(f"  test tracks   {score.finished.mean():.0%} finished, laps "
          f"{score.lap_time_against(rule):+.1%}, average {np.nanmean(score.seconds):.2f} s")  # fmt: skip
    print(f"  failed        {', '.join(failed) or 'none'}")
    return (missed, against), run.name, update, policy


def write_laps(policy: list[float], seeds: list[int]):
    """Ticks per lap, 0 for a track the driver does not finish."""
    laps = evaluate(lambda seen: apex_sim.policy_mean(policy, seen), seeds).ticks.tolist()
    content = {"sim_version": apex_sim.SIM_VERSION, "tracks": seeds, "ticks": laps}
    (ROOT / "fixtures/driver_laps.json").write_text(json.dumps(content) + "\n")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("runs", type=Path, nargs="+")
    args = parser.parse_args()
    seeds = frozen_seeds()
    rule = evaluate(apex_sim.rule_based, seeds)
    _, run, update, policy = min(judge(run, seeds, rule) for run in args.runs)
    content = {"sim_version": apex_sim.SIM_VERSION, "run": run, "update": update, "policy": policy}
    path = ROOT / "web/public/driver.json"
    path.write_text(json.dumps(content, separators=(",", ":")) + "\n")
    write_laps(policy, seeds)
    print(f"{run} goes to {path.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
