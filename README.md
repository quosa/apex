# Apex

A top-down 2D racing game whose cars learn to drive. Each car sees the track through 13 distance rays, and reinforcement learning (PPO) teaches it the rest.

One Rust simulation is compiled twice: to native code for training in PyTorch, and to WebAssembly for the browser game.

**Status:** planning done, milestone 0 (skeleton) is next. See [the plan](docs/PLAN.md) for the architecture, the specs and the ten milestones.

## Run the prototype

`docs/reference/` holds the small Python prototype behind the numbers in the plan. It needs `numpy`, `numba` and `torch`.

```sh
cd docs/reference
python ppo.py many 0   # about 7 minutes on two CPU cores
```

It trains on 300 random tracks and reports how many of 100 unseen tracks the driver finishes (`held_fin`).
