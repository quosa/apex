# Apex

A top-down 2D racing game whose cars learn to drive. Each car sees the track through 13 distance rays, and reinforcement learning (PPO) teaches it the rest.

One Rust simulation is compiled twice: to native code for training in PyTorch, and to WebAssembly for the browser game.

**Status:** one learned driver laps tracks it has never seen, about 24% faster than the rule-based bot, and you can race its ghost on any track (milestone 7). Milestone 8, racing in a pack, is playable but misses one of its two targets, see [the log](runs/LOG.md). See [the plan](docs/PLAN.md) for the ten milestones and [the architecture](docs/ARCHITECTURE.md) for how the code is organised.

## Play

<https://quosa.github.io/apex/> lists every finished milestone, and each one stays playable. It works on iPhone, iPad and desktop.

| | Touch | Keyboard |
| --- | --- | --- |
| Steer | Slide your left thumb | ← → or A D |
| Gas and brake | Pedals on the right | ↑ ↓ or W S |
| Restart, change camera | Buttons | R, C |
| Show the car's rays | Rays button | V |
| Race the bot or the learned driver, as a ghost | Ghost button | G |
| Watch the learned driver | Watch AI button | I |
| Watch 8 learned drivers race | AI race button | |
| Watch the rule-based bot | | B |
| New random track | Button before the start or after a crash | N |

The address holds the track number (`#track=123`), so a link opens the same track for someone else.

The site is published from `main`. This needs one setting, once: **Settings → Pages → Source → GitHub Actions**.

## Develop

You need Rust (through rustup), Node 22, [uv](https://docs.astral.sh/uv/) and [just](https://just.systems/).

```sh
just setup
cd web && npx playwright install chromium && cd ..
just test
just eval   # scores the rule-based driver on the 100 test tracks
just train  # trains for any track with three seeds; downloads PyTorch the first time
just train-pack  # teaches that driver to race in a pack, about 20 minutes
just dev    # also prints an address to open on a phone on the same network
```

## Run the prototype

`docs/reference/` holds the small Python prototype behind the numbers in the plan. It needs `numpy`, `numba` and `torch`.

```sh
cd docs/reference
python ppo.py many 0   # about 7 minutes on two CPU cores
```

It trains on 300 random tracks and reports how many of 100 unseen tracks the driver finishes (`held_fin`).
