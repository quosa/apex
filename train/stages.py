"""Picks moments of a training run for the web page, and keeps the result of every run.

  python train/stages.py runs/circuit-2 19 40 --all runs/circuit-0 runs/circuit-1 runs/circuit-2

The stages are every policy up to the first one that finishes a lap, then the updates named,
then the last. They go to web/public/learning.json, which the training screen loads. The last
policy of every run goes to fixtures/learned.json, so the tests can check that it finishes.
"""

import argparse
import json
from pathlib import Path

import apex_sim
import numpy as np

from ppo import CARS, DECISIONS

ROOT = Path(__file__).parent.parent
CROWD = 64
SEED = 1


def numbers(policy: np.ndarray) -> list[float]:
    """The shortest text that gives back the same 32-bit numbers."""
    return [float(str(value)) for value in policy]


def stage(update: int, policy: np.ndarray) -> dict:
    ticks, reached, laps = apex_sim.drive_crowd(policy.tolist(), CROWD, SEED)
    finished = [lap for lap in laps if lap]
    decisions = update * CARS * DECISIONS
    per_hour = 3600 * apex_sim.TICKS_PER_SECOND / apex_sim.TICKS_PER_DECISION
    return {
        "decisions": decisions,
        "hours": round(decisions / per_hour, 2),
        "ticks": ticks,
        "reached": round(float(np.mean(reached)), 4),
        "finished": len(finished),
        "best_lap": min(finished, default=None),
        "policy": numbers(policy),
    }


def learned(run: Path) -> dict:
    policy = np.load(run / "policies.npy")[-1]
    lap = apex_sim.drive_crowd(policy.tolist(), 1, SEED)[2][0]
    return {"run": run.name, "lap": lap, "policy": numbers(policy)}


def write(path: Path, content: dict):
    path.write_text(json.dumps(content, separators=(",", ":")) + "\n")
    print(f"{path.relative_to(ROOT)}: {path.stat().st_size / 1000:.0f} kB")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("run", type=Path)
    parser.add_argument("updates", type=int, nargs="*")
    parser.add_argument("--all", type=Path, nargs="+", required=True)
    args = parser.parse_args()

    policies = np.load(args.run / "policies.npy")
    stages = []
    for update, policy in enumerate(policies):
        stages.append(stage(update, policy))
        if stages[-1]["finished"]:
            break
    else:
        raise SystemExit("no policy of this run finishes a lap")
    stages += [stage(update, policies[update]) for update in (*args.updates, len(policies) - 1)]
    for each in stages:
        print({key: value for key, value in each.items() if key != "policy"})

    about = {"sim_version": apex_sim.SIM_VERSION}
    write(ROOT / "web/public/learning.json", {**about, "cars": CROWD, "seed": SEED, "stages": stages})
    runs = [learned(run) for run in args.all]
    print({run["run"]: round(run["lap"] / apex_sim.TICKS_PER_SECOND, 2) for run in runs})
    write(ROOT / "fixtures/learned.json", {**about, "runs": runs})


if __name__ == "__main__":
    main()
