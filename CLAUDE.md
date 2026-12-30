# Apex
Top-down racing game whose cars learn to drive with PPO.
Plan: `docs/PLAN.md`. Work on one milestone at a time.

Status: milestone 0 not started. Update this line when a milestone is done.

## Layout

```text
crates/sim       pure Rust core: track, physics, rays, observation, policy forward pass
crates/sim-py    PyO3 binding, batched
crates/sim-wasm  wasm-bindgen binding
train/           PPO in PyTorch, one readable file
eval/            frozen test tracks and scoring. Do not edit without asking.
web/             TypeScript, Vite, Canvas 2D
docs/reference/  Python prototype for checking numbers. Do not port or extend it.
```

## Rules
- crates/sim has no I/O, no clock, no global randomness. Seeds are passed in.
- Observations are built only in crates/sim. Never in Python or TypeScript.
- sin, cos and tan come from the libm crate.
- Physics 60 Hz, decisions 15 Hz. Both are constants in crates/sim.
- Changing the observation, the action or the physics bumps SIM_VERSION
  and makes existing policy files invalid.
- Never train on the test-track seeds.

## Commands
These do not exist until milestone 0 creates the justfile.

```text
just test    cargo, pytest and browser tests, including the native/wasm hash check
just dev     web page with live reload
just train   writes runs/<name>/ with a CSV log and checkpoints
just eval    scores a policy or the rule-based driver on the 100 test tracks
```

## Training changes
Change one thing at a time, run 3 seeds, and record the result in runs/LOG.md.
A flat first million decisions is normal.
