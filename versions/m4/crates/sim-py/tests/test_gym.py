import time

import apex_sim
import numpy as np
import pytest

SEEDS = list(range(20_000, 20_050))


def drive(gym, decisions, rng):
    """Drives by the rule with some noise, so that cars crash and are reset."""
    log = []
    for _ in range(decisions):
        actions = apex_sim.rule_based(gym.observe())
        actions += rng.normal(0, 0.6, actions.shape).astype(np.float32)
        progress, crashed, timed_out = gym.step(actions)
        log.append((progress, crashed, timed_out))
        gym.reset(crashed | timed_out)
    return [np.stack(column) for column in zip(*log)]


def test_shapes_and_types():
    gym = apex_sim.Gym(SEEDS, cars=7, seed=0)
    seen = gym.observe()
    assert len(gym) == 7
    assert (seen.shape, seen.dtype) == ((7, 16), np.float32)
    progress, crashed, timed_out = gym.step(np.zeros((7, 2), np.float32))
    assert (progress.shape, progress.dtype) == ((7,), np.float32)
    assert (crashed.dtype, timed_out.dtype) == (bool, bool)
    with pytest.raises(ValueError):
        gym.step(np.zeros((6, 2), np.float32))
    with pytest.raises(ValueError):
        gym.reset(np.zeros(8, bool))


def test_the_same_seed_repeats_exactly_and_another_does_not():
    def run(seed):
        gym = apex_sim.Gym(SEEDS, cars=64, seed=seed)
        log = drive(gym, 300, np.random.default_rng(1))
        return [*log, gym.observe()]

    first, second, other = run(5), run(5), run(6)
    assert all(np.array_equal(a, b) for a, b in zip(first, second))
    assert not np.array_equal(first[-1], other[-1])
    assert first[1].any(), "the noise should crash some cars"


def test_cars_start_at_random_places_and_speeds():
    seen = apex_sim.Gym(SEEDS, cars=2000, seed=0).observe()
    speed = seen[:, 13] * 50
    assert speed.min() >= 0 and speed.max() < 15 and 7 < speed.mean() < 8
    # 2,000 draws from 50 tracks x 256 points give about 1,850 different places.
    assert 1800 < len(np.unique(seen[:, :13], axis=0)) < 1900


def test_a_crash_ends_the_attempt_until_the_reset():
    gym = apex_sim.Gym(SEEDS, cars=32, seed=0)
    straight = np.tile(np.float32([0, 1]), (32, 1))
    for _ in range(200):
        _, crashed, _ = gym.step(straight)
    assert crashed.all()
    before = gym.observe()
    progress, crashed, timed_out = gym.step(straight)
    assert crashed.all() and not timed_out.any() and (progress == 0).all()
    assert np.array_equal(gym.observe(), before)

    half = np.arange(32) < 16
    gym.reset(half)
    changed = (gym.observe() != before).any(axis=1)
    assert np.array_equal(changed, half)
    _, crashed, _ = gym.step(np.zeros((32, 2), np.float32))
    assert np.array_equal(crashed, ~half)


def test_a_time_out_is_not_a_crash():
    gym = apex_sim.Gym(SEEDS, cars=4, seed=0, limit=10)
    brake = np.tile(np.float32([0, -1]), (4, 1))
    ended = [gym.step(brake)[1:] for _ in range(10)]
    assert not any(timed_out.any() for _, timed_out in ended[:9])
    crashed, timed_out = ended[9]
    assert np.array_equal(timed_out, ~crashed)
    assert timed_out.any()


def test_progress_adds_up_to_the_laps_driven():
    gym = apex_sim.Gym([20_000], cars=8, seed=0)
    metres = np.zeros(8)
    for _ in range(300):
        metres += gym.step(apex_sim.rule_based(gym.observe()))[0]
    laps = gym.laps_driven()
    assert (laps > 0.2).all()
    lengths = metres / laps
    assert np.allclose(lengths, lengths[0], rtol=1e-5)


def test_the_gym_refuses_to_train_on_a_test_track():
    with pytest.raises(ValueError, match="1000042"):
        apex_sim.Gym([1, 1_000_042], cars=4, seed=0)


def test_256_cars_make_at_least_50000_decisions_a_second():
    gym = apex_sim.Gym(SEEDS, cars=256, seed=0)
    best = 0.0
    for _ in range(5):
        start = time.perf_counter()
        for _ in range(100):
            _, crashed, timed_out = gym.step(apex_sim.rule_based(gym.observe()))
            gym.reset(crashed | timed_out)
        best = max(best, 100 * 256 / (time.perf_counter() - start))
    print(f"{best:,.0f} decisions a second")
    assert best >= 50_000
