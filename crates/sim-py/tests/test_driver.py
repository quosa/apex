"""The driver the game uses must be good on tracks it has never seen."""

import json
import sys
from pathlib import Path

import apex_sim

ROOT = Path(__file__).parents[3]
sys.path.insert(0, str(ROOT / "eval"))
from evaluate import evaluate, frozen_seeds  # noqa: E402


def test_the_learned_driver_finishes_the_test_tracks_and_is_faster_than_the_rule():
    driver = json.loads((ROOT / "web/public/driver.json").read_text())
    assert driver["sim_version"] == apex_sim.SIM_VERSION, "train again"
    seeds = frozen_seeds()
    learned = evaluate(lambda seen: apex_sim.policy_mean(driver["policy"], seen), seeds)
    rule = evaluate(apex_sim.rule_based, seeds)
    assert learned.finished.sum() >= 98
    # The browser test compares its laps with the same file.
    laps = json.loads((ROOT / "fixtures/driver_laps.json").read_text())
    assert (laps["tracks"], laps["ticks"]) == (seeds, learned.ticks.tolist())
    assert learned.lap_time_against(rule) <= -0.15
