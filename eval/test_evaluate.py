import apex_sim
import numpy as np
from evaluate import evaluate, frozen_seeds


def test_the_rule_based_driver_laps_exactly_as_in_rust():
    seeds = frozen_seeds()
    assert len(seeds) == 100
    score = evaluate(apex_sim.rule_based, seeds)
    in_rust = [apex_sim.rule_lap(seed) or 0 for seed in seeds]
    assert score.ticks.tolist() == in_rust
    assert score.finished.sum() >= 95
    assert np.isnan(score.seconds[~score.finished]).all()
    assert score.lap_time_against(score) == 0


def test_a_driver_that_parks_or_never_steers_does_not_finish():
    seeds = list(range(1, 21))
    parked = evaluate(lambda seen: np.zeros((len(seen), 2)), seeds)
    assert not parked.finished.any()
    assert (parked.laps_driven == 0).all()

    straight = evaluate(lambda seen: np.tile([0.0, 1.0], (len(seen), 1)), seeds)
    assert not straight.finished.any()
    assert ((straight.laps_driven > 0) & (straight.laps_driven < 1)).all()
