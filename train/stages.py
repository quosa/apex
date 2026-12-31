"""Picks moments of a training run for the training screen.

  python train/stages.py runs/any-0 0 10 20 30 40 60 100 220

Each stage says what the policy achieves on 100 tracks that were not trained on. The screen
shows a crowd that drives with it on any track the player chooses. The result goes to
web/public/learning.json. It also holds what the crowd does on the circuit, so a test can
check that the browser gives the same.
"""

import argparse
import json
from pathlib import Path

import apex_sim
import numpy as np

from ppo import ANY, CARS, DECISIONS, ROOT, evaluate

CROWD = 64
SEED = 1
TRACKS = ANY.check[:100]


def numbers(policy: np.ndarray) -> list[float]:
    """The shortest text that gives back the same 32-bit numbers."""
    return [float(str(value)) for value in policy]


def stage(update: int, policy: np.ndarray, rule) -> dict:
    decisions = update * CARS * DECISIONS
    per_hour = 3600 * apex_sim.TICKS_PER_SECOND / apex_sim.TICKS_PER_DECISION
    reached, finished = [], 0
    for track in TRACKS:
        _, part, laps = apex_sim.drive_crowd(track, policy.tolist(), 16, SEED)
        reached += part
        finished += sum(lap > 0 for lap in laps)
    best = evaluate(lambda seen: apex_sim.policy_mean(policy.tolist(), seen), TRACKS)
    ticks, _, laps = apex_sim.drive_crowd(None, policy.tolist(), CROWD, SEED)
    laps = [lap for lap in laps if lap]
    return {
        "decisions": decisions,
        "hours": round(decisions / per_hour, 2),
        "reached": round(float(np.mean(reached)), 4),
        "finished": round(finished / len(reached), 4),
        # Meaningless while only the easiest tracks are finished.
        "against_rule": round(best.lap_time_against(rule), 4)
        if best.finished.mean() >= 0.5
        else None,
        "circuit": {"ticks": ticks, "finished": len(laps), "best_lap": min(laps, default=None)},
        "policy": numbers(policy),
    }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("run", type=Path)
    parser.add_argument("updates", type=int, nargs="+")
    args = parser.parse_args()

    policies = np.load(args.run / "policies.npy")
    rule = evaluate(apex_sim.rule_based, TRACKS)
    stages = []
    for update in args.updates:
        stages.append(stage(update, policies[update], rule))
        print(update, {k: v for k, v in stages[-1].items() if k != "policy"}, flush=True)
    content = {
        "sim_version": apex_sim.SIM_VERSION,
        "cars": CROWD,
        "seed": SEED,
        "stages": stages,
    }
    path = ROOT / "web/public/learning.json"
    path.write_text(json.dumps(content, separators=(",", ":")) + "\n")
    print(f"{path.relative_to(ROOT)}: {path.stat().st_size / 1000:.0f} kB")


if __name__ == "__main__":
    main()
