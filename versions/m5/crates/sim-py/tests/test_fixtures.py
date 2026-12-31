import json
from pathlib import Path

import apex_sim

FIXTURES = Path(__file__).parents[3] / "fixtures"


def test_fingerprint_matches_the_shared_fixture():
    cases = json.loads((FIXTURES / "fingerprint.json").read_text())
    assert cases
    for case in cases:
        assert apex_sim.fingerprint(case["seed"], case["rounds"]) == case["hash"]


def test_recorded_lap_ends_in_the_same_state():
    lap = json.loads((FIXTURES / "lap.json").read_text())
    assert lap["sim_version"] == apex_sim.SIM_VERSION
    assert apex_sim.replay(lap["actions"], lap["ticks"]) == (lap["hash"], lap["laps"])


def test_generated_tracks_and_observations_match_the_shared_fixture():
    fixture = json.loads((FIXTURES / "tracks.json").read_text())
    assert fixture["sim_version"] == apex_sim.SIM_VERSION
    for case in fixture["tracks"]:
        assert apex_sim.generated_track(case["seed"]) == (case["hash"], case["observation"])
        assert apex_sim.rule_lap(case["seed"]) == case["rule_lap"]
