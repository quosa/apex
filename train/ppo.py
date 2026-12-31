"""Teaches cars to drive with PPO (proximal policy optimisation).

  just train                       trains for any track with seeds 0, 1 and 2
  python train/ppo.py any 0        one seed
  python train/ppo.py circuit 0    the same on the circuit alone, with 3 million decisions

256 cars drive at the same time and share one network, the policy. In every update each
car makes 128 decisions. What led to more reward than expected becomes more likely, and
what led to less becomes less likely.

Everything goes to runs/<name>/: log.csv, one row per update, and policies.npy, the policy
before each update and after the last. The scoring comes from eval/, which knows nothing
about the training.
"""

import argparse
import csv
import sys
import time
from dataclasses import dataclass
from pathlib import Path

import apex_sim
import numpy as np
import torch
from torch import nn
from torch.distributions import Normal

ROOT = Path(__file__).parent.parent
sys.path.insert(0, str(ROOT / "eval"))
from evaluate import evaluate  # noqa: E402


@dataclass
class Course:
    """What to train on, and what to look at during the training."""

    train: list[int | None]  # seeds of tracks; None is the hand-drawn circuit
    check: list[int | None]
    decisions: int
    score_every: int  # updates


CIRCUIT = Course([None], [None], 3_000_000, 1)
# The generator turns half of its tracks around. The page offers tracks 1 to 9999, so all
# those are new to the driver, and so are the tracks it is checked on. The 100 test tracks
# are for train/judge.py alone.
ANY = Course(list(range(20_001, 20_301)), list(range(30_001, 31_001)), 9_000_000, 20)

CARS = 256
DECISIONS = 128  # per car and update
PASSES = 6
MINIBATCH = 4096
LEARNING_RATE = 3e-4  # falls in a straight line to 0
DISCOUNT = 0.99
GAE_LAMBDA = 0.95
CLIP = 0.2
ENTROPY_BONUS = 0.003
FIRST_LOG_STD = -0.5

METRES_PER_REWARD = 3.3
CRASH_PENALTY = 5.0
# Times the square of how far the requested steering is from the present steering, both on
# a scale from -1 to 1. Without it the cars jerk the wheel. With much more, such as 0.5, they
# hesitate between left and right in front of a sharp corner, and drive straight on.
STEERING_COST = 0.15
SCORED_CARS = 64
STEERING = 14  # its place in the observation


# A car alone on the road sees 16 numbers. The other 26 of the observation are about cars.
SOLO = 16


def network(inputs: int, outputs: int, last_gain: float) -> nn.Sequential:
    sizes = [(inputs, 64, 2**0.5), (64, 64, 2**0.5), (64, outputs, last_gain)]
    layers = []
    for ins, outs, gain in sizes:
        layer = nn.Linear(ins, outs)
        nn.init.orthogonal_(layer.weight, gain)
        nn.init.zeros_(layer.bias)
        layers += [layer, nn.Tanh()]
    return nn.Sequential(*layers[:-1])


class Learner(nn.Module):
    """Two separate networks: one drives, the other estimates the reward still to come."""

    def __init__(self, inputs: int = SOLO):
        super().__init__()
        self.inputs = inputs
        self.drive = network(inputs, 2, last_gain=0.01)
        self.value = network(inputs, 1, last_gain=1.0)
        self.log_std = nn.Parameter(torch.full((2,), FIRST_LOG_STD))

    def actions(self, seen: torch.Tensor) -> Normal:
        return Normal(self.drive(seen[:, : self.inputs]), self.log_std.exp())

    def values(self, seen: torch.Tensor) -> torch.Tensor:
        return self.value(seen[:, : self.inputs]).squeeze(-1)

    def policy(self) -> np.ndarray:
        """The driving part as one flat list, in the order crates/sim/src/policy.rs reads."""
        numbers = [p.detach().flatten() for p in (*self.drive.parameters(), self.log_std)]
        return torch.cat(numbers).numpy().copy()


def advantages(rewards, values, ended, last_value):
    """How much better each decision turned out than expected (GAE).

    All arguments have one row per decision and one column per car. Nothing flows back
    over the end of an attempt.
    """
    result = torch.zeros_like(rewards)
    following, after = last_value, torch.zeros_like(last_value)
    for t in reversed(range(len(rewards))):
        going_on = 1 - ended[t]
        surprise = rewards[t] + DISCOUNT * going_on * following - values[t]
        after = surprise + DISCOUNT * GAE_LAMBDA * going_on * after
        result[t], following = after, values[t]
    return result


@torch.no_grad()
def drive(gym, learner):
    """Lets every car make DECISIONS decisions. Returns the batch PPO learns from."""
    steps = []
    seen = torch.from_numpy(gym.observe())
    for _ in range(DECISIONS):
        choice = learner.actions(seen)
        action = choice.sample()
        progress, crashed, timed_out = gym.step(action.numpy())
        # The observation holds the steering angle, so a car can see what it will be charged.
        turn = action[:, 0].clamp(-1, 1) - seen[:, STEERING]
        reward = torch.from_numpy(progress / METRES_PER_REWARD - CRASH_PENALTY * crashed).float()
        reward -= STEERING_COST * turn.square()
        # A crash ends the reward. A time-out only ends the attempt: the car would have
        # driven on, so it is owed the reward that was still expected.
        if timed_out.any():
            expected = learner.values(torch.from_numpy(gym.observe()))
            reward += DISCOUNT * expected * torch.from_numpy(timed_out)
        ended = crashed | timed_out
        steps.append(
            (seen, action, choice.log_prob(action).sum(-1), learner.values(seen), reward,
             torch.from_numpy(ended).float())
        )  # fmt: skip
        gym.reset(ended)
        seen = torch.from_numpy(gym.observe())

    seen_all, actions, log_probs, values, rewards, ended = map(torch.stack, zip(*steps))
    better = advantages(rewards, values, ended, learner.values(seen))
    batch = [seen_all, actions, log_probs, better, better + values]
    return [part.flatten(0, 1) for part in batch], rewards.mean().item()


def improve(learner, optimiser, batch):
    """One PPO update: several passes over the same decisions, in random order."""
    seen, actions, old_log_probs, better, returns = batch
    for _ in range(PASSES):
        for pick in torch.randperm(len(seen)).split(MINIBATCH):
            choice = learner.actions(seen[pick])
            ratio = (choice.log_prob(actions[pick]).sum(-1) - old_log_probs[pick]).exp()
            gain = (better[pick] - better[pick].mean()) / (better[pick].std() + 1e-8)
            # The clip removes the reward for moving far from the policy that drove.
            drive_loss = -torch.min(ratio * gain, ratio.clamp(1 - CLIP, 1 + CLIP) * gain).mean()
            value_loss = 0.5 * (learner.values(seen[pick]) - returns[pick]).square().mean()
            entropy = choice.entropy().sum(-1).mean()

            optimiser.zero_grad()
            (drive_loss + value_loss - ENTROPY_BONUS * entropy).backward()
            nn.utils.clip_grad_norm_(learner.parameters(), 0.5)
            optimiser.step()


@torch.no_grad()
def score(learner, tracks, rule):
    """From a standing start: the driver at its best, and one that varies as in training.

    The answers come from Rust, as in the game. PyTorch's differ in the last digits, and at
    the limit that is enough for another lap time.
    """
    numbers = learner.policy().tolist()
    best = evaluate(lambda seen: apex_sim.policy_mean(numbers, seen), tracks)
    noise = np.random.default_rng(0)  # apart from the training's random numbers
    spread = learner.log_std.exp().numpy()

    def varied(seen):
        mean = apex_sim.policy_mean(numbers, seen)
        return mean + spread * noise.standard_normal(mean.shape, dtype=np.float32)

    crowd = evaluate(varied, tracks * -(-SCORED_CARS // len(tracks)))
    any_lap, both = best.finished.any(), (best.finished & rule.finished).any()
    return {
        "finished": round(float(best.finished.mean()), 3),
        "laps_driven": round(float(best.laps_driven.mean()), 3),
        "lap_time": round(float(np.nanmean(best.seconds)), 3) if any_lap else "",
        "against_rule": round(best.lap_time_against(rule), 4) if both else "",
        "crowd_finished": round(float(crowd.finished.mean()), 3),
        "crowd_laps_driven": round(float(crowd.laps_driven.mean()), 3),
    }


def train(seed: int, decisions: int, folder: Path, course: Course = CIRCUIT):
    torch.manual_seed(seed)
    gym = apex_sim.Gym(course.train, cars=CARS, seed=seed)
    learner = Learner()
    optimiser = torch.optim.Adam(learner.parameters(), LEARNING_RATE, eps=1e-5)
    updates = decisions // (CARS * DECISIONS)
    rule = evaluate(apex_sim.rule_based, course.check)

    folder.mkdir(parents=True, exist_ok=True)
    policies = [learner.policy()]
    started = time.perf_counter()
    with open(folder / "log.csv", "w", newline="") as file:
        log = None
        for update in range(updates + 1):
            row = {
                "update": update,
                "decisions": update * CARS * DECISIONS,
                "seconds": round(time.perf_counter() - started, 1),
                "spread": round(learner.log_std.exp().mean().item(), 3),
                "reward": "",
            }
            scored = update % course.score_every == 0 or update == updates
            scores = score(learner, course.check, rule) if scored else {}
            if update < updates:
                for group in optimiser.param_groups:
                    group["lr"] = LEARNING_RATE * (1 - update / updates)
                batch, reward = drive(gym, learner)
                row["reward"] = round(reward, 4)
                improve(learner, optimiser, batch)
                policies.append(learner.policy())
            if log is None:
                log = csv.DictWriter(file, [*row, *scores])
                log.writeheader()
            log.writerow(row | scores)
            file.flush()
            if scored and (update % 20 == 0 or update == updates):
                print(f"seed {seed}", row | scores, flush=True)
    np.save(folder / "policies.npy", np.stack(policies))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("course", choices=["any", "circuit"])
    parser.add_argument("seed", type=int)
    parser.add_argument("--decisions", type=int)
    parser.add_argument("--name")
    args = parser.parse_args()
    # The network is tiny. More threads only wait for each other.
    torch.set_num_threads(1)
    course = {"any": ANY, "circuit": CIRCUIT}[args.course]
    folder = ROOT / "runs" / f"{args.name or args.course}-{args.seed}"
    train(args.seed, args.decisions or course.decisions, folder, course)
