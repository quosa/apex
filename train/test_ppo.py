import csv
import json
import sys
from pathlib import Path

import pytest

torch = pytest.importorskip("torch", reason="PyTorch is only installed for training")
sys.path.insert(0, str(Path(__file__).parent))

import apex_sim  # noqa: E402
import numpy as np  # noqa: E402
import pack  # noqa: E402
import ppo  # noqa: E402


def test_advantages_match_a_calculation_by_hand():
    # One car, three decisions. The attempt ends after the second.
    column = lambda *numbers: torch.tensor(numbers)[:, None]  # noqa: E731
    result = ppo.advantages(
        column(1.0, 2.0, 3.0), column(0.5, 0.25, 1.0), column(0.0, 1.0, 0.0), torch.tensor([4.0])
    )
    third = 3 + 0.99 * 4 - 1
    second = 2 - 0.25  # nothing from the next attempt
    first = 1 + 0.99 * 0.25 - 0.5 + 0.99 * 0.95 * second
    assert result.flatten().tolist() == pytest.approx([first, second, third])


class ParkedGym:
    """One car that never moves. It crashes or times out at the first decision."""

    def __init__(self, crashed):
        self.crashed = np.array([crashed])

    def observe(self):
        return np.zeros((1, 16), np.float32)

    def step(self, _):
        return np.zeros(1, np.float32), self.crashed, ~self.crashed

    def reset(self, _):
        pass


def test_a_time_out_is_owed_the_expected_reward_and_a_crash_is_not(monkeypatch):
    torch.manual_seed(0)
    learner = ppo.Learner()
    with torch.no_grad():
        learner.value[-1].bias.fill_(2.0)  # with nothing in sight it expects 2
    monkeypatch.setattr(ppo, "STEERING_COST", 0)
    rewards = {crashed: ppo.drive(ParkedGym(crashed), learner)[1] for crashed in (True, False)}
    assert rewards[True] == pytest.approx(-5)
    assert rewards[False] == pytest.approx(0.99 * 2)


def test_steering_costs_what_it_moves():
    torch.manual_seed(0)
    learner = ppo.Learner()
    batch, reward = ppo.drive(ParkedGym(crashed=True), learner)
    actions = batch[1]
    cost = ppo.STEERING_COST * actions[:, 0].clamp(-1, 1).square().mean().item()
    assert cost > 0
    assert reward == pytest.approx(-5 - cost)


def test_the_tracks_for_training_and_checking_are_new_to_the_judge():
    test_tracks = set(range(1_000_000, 1_000_100))
    train, check = set(ppo.ANY.train), set(ppo.ANY.check)
    assert (len(train), len(check)) == (300, 1000)
    assert not (train & check or train & test_tracks or check & test_tracks)


@pytest.mark.parametrize("inputs", [ppo.SOLO, pack.INPUTS])
def test_rust_and_pytorch_drive_the_same(inputs):
    torch.manual_seed(1)
    learner = ppo.Learner(inputs)
    with torch.no_grad():
        learner.drive[-1].weight.mul_(100)  # a new network answers almost 0 to everything
    packs = [apex_sim.PackGym([None, 5], 60, 8, [learner.policy()], seed) for seed in range(2)]
    seen = np.concatenate([gym.observe() for gym in packs])
    ours = learner.actions(torch.from_numpy(seen)).mean.detach().numpy()
    assert np.abs(ours).max() > 0.3
    assert np.abs(apex_sim.policy_mean(learner.policy(), seen) - ours).max() < 1e-5


def test_a_short_training_repeats_exactly(tmp_path):
    torch.set_num_threads(1)
    for name in ("a", "b"):
        ppo.train(3, 2 * ppo.CARS * ppo.DECISIONS, tmp_path / name)
    first, second = (np.load(tmp_path / name / "policies.npy") for name in ("a", "b"))
    assert first.shape[0] == 3 and np.array_equal(first, second)
    assert not np.array_equal(first[0], first[-1])
    rows = list(csv.DictReader(open(tmp_path / "a" / "log.csv")))
    assert [int(row["decisions"]) for row in rows] == [0, 32768, 65536]


def test_the_driver_in_the_game_answers_the_same_in_pytorch_and_rust():
    """On 1,000 observations from its own laps on tracks that were not trained on."""
    policy = json.loads((ppo.ROOT / "web/public/driver.json").read_text())["policy"]
    gym = apex_sim.Gym.lineup(ppo.ANY.check[:10])
    recorded = []
    for _ in range(100):
        recorded.append(gym.observe())
        gym.step(apex_sim.policy_mean(policy, recorded[-1]))
    seen = np.concatenate(recorded)
    assert seen.shape == (1000, 42)

    learner = ppo.Learner()
    parameters = [*learner.drive.parameters(), learner.log_std]
    torch.nn.utils.vector_to_parameters(torch.tensor(policy), parameters)
    assert (learner.policy() == np.float32(policy)).all()
    with torch.no_grad():
        ours = learner.actions(torch.from_numpy(seen)).mean.numpy()
    assert np.abs(apex_sim.policy_mean(policy, seen) - ours).max() < 1e-5


def test_the_pack_driver_starts_as_the_driver_that_sees_only_the_road():
    first = pack.first_driver()
    learner = pack.widened(first)
    seen = apex_sim.PackGym([1, 2], 50, 8, [first], 0).observe()
    assert (seen[:, ppo.SOLO :] != 0).any()
    same = apex_sim.policy_mean(first, seen) == apex_sim.policy_mean(learner.policy(), seen)
    assert same.all()
    assert pack.races(learner.policy().tolist(), first, [30_001, 30_002], 1)["won"] == 0.5
