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
