"""Teaches the driver for any track to race in a pack.

  python train/pack.py 0

It starts from the driver in web/public/driver.json, which sees only the road, and gives it
26 more inputs for the cars around it, with weights of zero. So it already drives well at
the first decision, and learns what the new inputs are good for.

64 packs of 8 cars race at the same time. The learner drives 4 cars in each pack, so it
meets itself. Rivals drive the others: the first driver and older policies of the learner,
so it does not learn to beat only itself.
"""

import argparse
import csv
import json
import time
from pathlib import Path

import apex_sim
import numpy as np
import torch

import ppo
from ppo import ANY, ROOT, SOLO, STEERING, Learner, advantages, improve

INPUTS = 42
PACKS = 64
LEARNERS = 4  # of the 8 cars in a pack
DECISIONS = 27_000_000
WARM_UP = 10  # updates in which only the value network learns; the driver has none
NEW_RIVAL_EVERY = 60  # updates
SCORE_EVERY = 75
FIRST_AGAIN = 0  # times the first driver is added with every new rival

PLACE_REWARD = 3.0  # for each car passed, and taken off for each that passes
BUMP_PENALTY = 3.0  # for the car that is to blame


def first_driver() -> list[float]:
    return json.loads((ROOT / "web/public/driver.json").read_text())["policy"]


def widened(policy: list[float]) -> Learner:
    """A learner that drives like `policy` until it finds a use for the new inputs."""
    solo, learner = Learner(SOLO), Learner(INPUTS)
    parameters = [*solo.drive.parameters(), solo.log_std]
    torch.nn.utils.vector_to_parameters(torch.tensor(policy), parameters)
    with torch.no_grad():
        for old, new in zip(parameters, [*learner.drive.parameters(), learner.log_std]):
            new.zero_()
            new[tuple(slice(size) for size in old.shape)] = old
    return learner


@torch.no_grad()
def drive(gym, learner):
    """The same as in ppo.py, with the rewards of a race."""
    steps = []
    seen = torch.from_numpy(gym.observe())
    for _ in range(ppo.DECISIONS):
        choice = learner.actions(seen)
        action = choice.sample()
        progress, crashed, timed_out, places, bumps = gym.step(action.numpy())
        reward = torch.from_numpy(
            progress / ppo.METRES_PER_REWARD
            - ppo.CRASH_PENALTY * crashed
            + PLACE_REWARD * places
            - BUMP_PENALTY * bumps
        ).float()
        reward -= ppo.STEERING_COST * (action[:, 0].clamp(-1, 1) - seen[:, STEERING]).square()
        if timed_out.any():
            expected = learner.values(torch.from_numpy(gym.observe()))
            reward += ppo.DISCOUNT * expected * torch.from_numpy(timed_out)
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


def races(policy: list[float], rival: list[float], tracks: list[int], laps: int = 3) -> dict:
    """4 against 4, twice on every track with the places on the grid swapped.

    A team wins a race if its average place is better. A tie counts as half.
    """
    grids = [[0, 1] * 4] * len(tracks) + [[1, 0] * 4] * len(tracks)
    places, ticks, crashed, bumps = apex_sim.drive_races(tracks * 2, grids, [policy, rival], laps)
    ours = np.array(grids) == 0
    mean = lambda values, who: values[who].reshape(len(grids), 4).mean(1)  # noqa: E731
    lead = mean(places, ~ours) - mean(places, ours)
    return {
        "won": round(float((lead > 0).mean() + 0.5 * (lead == 0).mean()), 3),
        "place": round(float(places[ours].mean()) + 1, 2),
        "bumps": round(4 * float(bumps[ours].mean()), 2),
        "rival_bumps": round(4 * float(bumps[~ours].mean()), 2),
        "crashed": round(float(crashed[ours].mean()), 3),
        "rival_crashed": round(float(crashed[~ours].mean()), 3),
    }


def train(seed: int, decisions: int, folder: Path):
    torch.manual_seed(seed)
    first = first_driver()
    learner = widened(first)
    gym = apex_sim.PackGym(ANY.train, PACKS, LEARNERS, [first], seed)
    optimiser = torch.optim.Adam(learner.parameters(), ppo.LEARNING_RATE, eps=1e-5)
    updates = decisions // (len(gym) * ppo.DECISIONS)

    folder.mkdir(parents=True, exist_ok=True)
    policies = [learner.policy()]
    started = time.perf_counter()
    with open(folder / "log.csv", "w", newline="") as file:
        log = None
        for update in range(updates + 1):
            row = {"update": update, "seconds": round(time.perf_counter() - started, 1)}
            row |= {"spread": round(learner.log_std.exp().mean().item(), 3), "reward": ""}
            scored = update % SCORE_EVERY == 0 or update == updates
            scores = races(policies[-1].tolist(), first, ANY.check[:30]) if scored else {}
            if update < updates:
                for group in optimiser.param_groups:
                    group["lr"] = ppo.LEARNING_RATE * (1 - update / updates)
                learner.drive.requires_grad_(update >= WARM_UP)
                learner.log_std.requires_grad_(update >= WARM_UP)
                batch, reward = drive(gym, learner)
                row["reward"] = round(reward, 4)
                improve(learner, optimiser, batch)
                policies.append(learner.policy())
                if update and update % NEW_RIVAL_EVERY == 0:
                    for rival in [policies[-1].tolist()] + [first] * FIRST_AGAIN:
                        gym.add_rival(rival)
            if log is None:
                log = csv.DictWriter(file, [*row, *scores])
                log.writeheader()
            log.writerow(row | scores)
            file.flush()
            if scored:
                print(f"seed {seed}", row | scores, flush=True)
    np.save(folder / "policies.npy", np.stack(policies))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("seed", type=int)
    parser.add_argument("--decisions", type=int, default=DECISIONS)
    parser.add_argument("--name", default="pack")
    args = parser.parse_args()
    torch.set_num_threads(1)
    train(args.seed, args.decisions, ROOT / "runs" / f"{args.name}-{args.seed}")
