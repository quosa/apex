import json
from pathlib import Path

import apex_sim

FIXTURES = Path(__file__).parents[3] / "fixtures"


def test_fingerprint_matches_the_shared_fixture():
    cases = json.loads((FIXTURES / "fingerprint.json").read_text())
    assert cases
    for case in cases:
        assert apex_sim.fingerprint(case["seed"], case["rounds"]) == case["hash"]
