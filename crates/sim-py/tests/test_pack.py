import apex_sim
import numpy as np
import pytest

SOLO_NUMBERS = 17 * 64 + 65 * 64 + 65 * 2 + 2
RIVAL = [0.0] * SOLO_NUMBERS  # neither steers nor drives


def gym(**changes):
    settings = dict(seeds=[1, 2, 3], packs=5, learners=3, rivals=[RIVAL], seed=0)
    return apex_sim.PackGym(**settings | changes)


def test_shapes_and_repeats():
    def run():
        packs = gym()
        rng = np.random.default_rng(1)
        rows = []
        for _ in range(60):
            seen = packs.observe()
            result = packs.step(rng.uniform(-0.3, 1, (15, 2)).astype(np.float32))
            packs.reset(result[1] | result[2])
            rows.append(np.column_stack([seen, *result]))
        return np.stack(rows)

    first = run()
    assert len(gym()) == 15
    assert first.shape == (60, 15, 42 + 5)
    assert (first == run()).all()
    assert first[..., 43].any(), "some cars crash"
    assert (first[..., 16:42] != 0).any(), "cars see each other"


def test_a_pack_starts_again_when_its_time_is_up():
    packs = gym(limit=3)
    still = np.zeros((15, 2), np.float32)
    times = []
    for _ in range(6):
        _, crashed, timed_out, _, _ = packs.step(still)
        packs.reset(crashed | timed_out)
        times.append(timed_out.reshape(5, 3))
    times = np.stack(times)
    assert (times.all(axis=2) == times.any(axis=2)).all(), "a pack starts again as a whole"
    assert (times.sum(axis=0) == 2).all(), "every third decision"
    assert not (times[0] == times[0, 0]).all(), "not all packs at once"


def test_places_are_won_and_lost_in_equal_number():
    packs = gym(learners=8)
    rng = np.random.default_rng(2)
    pedals = rng.uniform(0, 1, 40)  # so that some catch up with others
    changed = 0
    for _ in range(150):
        _, crashed, timed_out, places, _ = packs.step(
            np.column_stack([np.zeros(40), pedals]).astype(np.float32)
        )
        changed += np.abs(places).sum()
        # A crash takes a car out of the count, which is not the same as being passed.
        for pack, crash in zip(places.reshape(5, 8), crashed.reshape(5, 8)):
            if not crash.any():
                assert pack.sum() == 0
        packs.reset(crashed | timed_out)
    assert changed > 0


def test_packs_refuse_the_test_tracks():
    with pytest.raises(ValueError, match="never train"):
        gym(seeds=[1_000_042])


def test_a_race_gives_every_car_one_place():
    places, ticks, crashed, bumps = apex_sim.drive_races([1, 2], [[0] * 8] * 2, [RIVAL], 1)
    assert (np.sort(places, axis=1) == np.arange(8)).all()
    assert not (ticks.any() or crashed.any() or bumps.any())
