# Apex
Top-down racing game whose cars learn to drive with PPO.
Plan: `docs/PLAN.md`. Where code goes: `docs/ARCHITECTURE.md`. Work on one milestone at a time.

Status: milestones 0 to 3 done. Update this line when a milestone is done.

## Layout

```text
crates/sim       pure Rust core: track, physics, rays, observation, policy forward pass
crates/sim-py    PyO3 binding, batched
crates/sim-wasm  wasm-bindgen binding
train/           PPO in PyTorch, one readable file
eval/            frozen test tracks and scoring. Do not edit without asking.
web/             TypeScript, Vite, Canvas 2D
fixtures/        inputs and expected hashes shared by cargo, pytest and browser tests
versions/<id>/   frozen source of each finished milestone. Do not edit.
docs/reference/  Python prototype for checking numbers. Do not port or extend it.
```

## Rules
- crates/sim has no I/O, no clock, no global randomness. Seeds are passed in.
- Observations are built only in crates/sim. Never in Python or TypeScript.
- sin, cos and tan come from the libm crate.
- Physics 60 Hz, decisions 15 Hz. Both are constants in crates/sim.
- Changing the observation, the action or the physics bumps SIM_VERSION
  and makes existing policy files invalid.
- Never train on the test-track seeds, 1000000 to 1000099.
- The web page must work with touch on iPhone and iPad, in both orientations.
  The smallest supported screen is an iPhone 6 (375 x 667).
- When a milestone is done and committed, run `just freeze` and commit the copy.
  Set the next id in version.json when the next milestone starts.

## Commands
```text
just test    cargo, pytest and browser tests, including the native/wasm hash check
just dev     web page with live reload
just record  records the lap and track fixtures again after a deliberate simulation change
just freeze  copies the current source to versions/<id>
just site    builds the whole GitHub Pages site into dist/
```

Later milestones add:

```text
just train   writes runs/<name>/ with a CSV log and checkpoints
just eval    scores a policy or the rule-based driver on the 100 test tracks
```

## Training changes
Change one thing at a time, run 3 seeds, and record the result in runs/LOG.md.
A flat first million decisions is normal.
