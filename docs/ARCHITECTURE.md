# Architecture

`PLAN.md` says what each milestone delivers. This file says where the code goes, so that milestone 9 is an extension of milestone 1 and not a rewrite.

## The core: one `World`, many kinds of driver

```text
             ┌────────────────────────── crates/sim (no_std) ──────────────────────────┐
 action ────▶│ World { track, cars[], tick }                                           │
 (per car)   │   set_action(car, action)   latched at the next decision tick (15 Hz)   │
             │   tick()                    one physics step (60 Hz), all cars          │
             │   hash()                    fingerprint of the full state               │
             └──────┬──────────────────────────────┬───────────────────────────────────┘
                sim-py: many Worlds            sim-wasm: one World
```

Whoever drives a car produces the same thing: an `Action { steer, pedal }`, both in -1..1, 15 times a second. A thumb, the rule-based driver, a neural network and a recorded replay all enter through `set_action`. Nothing else in the core knows who is driving.

- **`World` always holds a list of cars**, even when there is one. Milestone 8 adds contact between them and milestone 9 adds a grid.
- **`CarSpec` belongs to each car.** Power and grip are data, so the ±20% variation in milestone 9 needs no new physics.
- **A generated track is just its seed**, a 32-bit number. The page offers 1 to 9999, and the test tracks are 1000000 to 1000099. Corners are measured between neighbouring road segments; the prototype measured smoothed tangents, which let corners down to 6 m radius past its 10 m limit.
- **A replay is the track plus the actions.** Ghosts, regression tests and the native/wasm check all use it. It also lets milestones 4 to 6 show trained cars in the browser before the network itself runs there in milestone 7.

Positive steering is a left turn (counter-clockwise, y up), as in the prototype. The web page converts from "right is positive" in one place, `crates/sim/src/assist.rs`.

### The rules, enforced by the compiler

`crates/sim` is `#![no_std]`. There is no file, clock or global random generator to call by mistake, and `f64::sin` does not exist, so trigonometry has to come from `libm`.

State is `f64`. Actions, observations and network weights are `f32`, because that is what PyTorch and typed arrays use.

### Where later milestones go

| Milestone | Core | Outside the core |
| --- | --- | --- |
| 2 Rays | `observe.rs`, `rng.rs`, `track/generate.rs` | web: debug overlay layer |
| 3 Rule-based driver | `drivers.rs`: observation → action | `eval/` seeds, a "watch the bot" switch |
| 4 Gym | `track/grid.rs`: fast rays | `sim-py/src/gym.rs`: a batch of Worlds stepped in parallel, `eval/evaluate.py` |
| 5, 6 Learning | none | `train/`, a replay page for the results |
| 7 Policy | `policy.rs`: forward pass | web: generations and ghost screens |
| 8 Pack | `contact.rs`, 42-number observation | `train/`: league |
| 9 Race | `race.rs`: laps, standings, grid | web: race and spectator screens |

## The gym

`apex_sim.Gym` steps many cars with one call from Python, in parallel and without holding Python's lock.

```python
gym = apex_sim.Gym(seeds=range(1, 301), cars=256, seed=0)
seen = gym.observe()                               # float32 (256, 16)
progress, crashed, timed_out = gym.step(actions)   # actions: float32 (256, 2)
gym.reset(crashed | timed_out)
```

- **`step` does not reset by itself.** On a time-out the trainer needs the last observation, to estimate the reward that would still have come. A crash and a time-out are reported separately for the same reason.
- **The seed decides everything.** Each car has its own random generator, so the number of threads does not matter.
- **The reward belongs to `train/`.** The gym only reports metres of progress.
- **It refuses the test tracks.** Only `Gym.lineup`, which scoring uses, accepts them.

Rays were nearly all of the cost. `Track::cast` walks an 8 m grid and only tests the edges in the cells it passes. A test checks that it returns exactly the same distances as `Track::cast_all`, which tests every edge. On four cores, 256 cars make about 600,000 decisions a second.

## The web page

```text
web/src
  main.ts          starts the app, picks a screen
  sim.ts           the only file that touches the wasm module
  loop.ts          real time → fixed 60 Hz ticks, plus the interpolation fraction
  input/           keyboard and touch, both produce { stick, pedal }
  render/          camera and draw functions: track, car, marks, minimap, rays
  screens/         one file per screen; drive.ts is the first
```

TypeScript draws, reads input and shows text. It never computes physics or an observation. Adding a debug overlay means adding a draw function; adding a mode means adding a screen.

### Phones and tablets

- **Steering is a floating stick** on the left half: put a thumb anywhere and slide. **Gas and brake** are on the right, and a thumb can slide between them.
- The stick is scaled by speed. At 50 m/s the tyres saturate at under 1° of steering, so a raw mapping would make nearly all of the stick's travel useless. `assist.rs` maps full stick to a little more than the grip limit. The core records the resulting action, so replays do not depend on the assist.
- On a low screen, a phone held sideways, the camera shows less road ahead and draws it larger.
- The camera turns with the car, so "slide right" is always "turn right". A button switches to a fixed north-up view.
- The smallest supported screen is an iPhone 6: 375 × 667, less what Safari's bars take.
- Works in portrait and landscape, respects the notch and home bar, and pauses when the page is hidden. "Add to Home Screen" gives full screen, which iPhone Safari does not otherwise allow.

## Versions: every milestone stays playable

```text
crates/, web/, fixtures/, ...   the current work
versions/m0/                    frozen full source of milestone 0
versions/m1/                    frozen full source of milestone 1
```

| Address | Built from |
| --- | --- |
| `/apex/` | generated list of versions |
| `/apex/m0/`, `/apex/m1/`, ... | `versions/<id>/`, using only the files in that folder |
| `/apex/next/` | the current work on `main` |

- `just freeze` copies the tracked source into `versions/<id>/`; the id comes from `version.json`. It refuses to overwrite an existing version.
- Each version builds on its own, with its own lock files and Rust version. Physics can change in milestone 8 without changing how milestone 1 drives.
- A frozen version is not edited, except to fix something that stops it building.
- All versions share one web origin, so browser storage keys start with the version id.
- Pages are built with relative links, so they work under any path.

`.github/workflows/ci.yml` tests every push, builds the whole site, and publishes it from `main`.

## Tests

`fixtures/` holds JSON that cargo, pytest and the browser tests all read. Each runs the same input through its own build and must reach the same hash:

- `fingerprint.json`: a chain of sin, cos, tan and square roots. If this fails, the maths differs.
- `lap.json`: a recorded lap. If only this fails, the physics differs.
- `tracks.json`: generated tracks and what a car sees at the start of each. If this fails, the generator or the rays differ.

Record the last two again with `just record` after a deliberate change to the simulation, together with a new `SIM_VERSION`.

CI runs the browser tests in Chromium and in WebKit, the engine behind Safari on iPhone and iPad.

### The test tracks

`eval/test_tracks.json` lists the 100 tracks that judge every driver, each with a hash. A test fails if a change to the generator alters one of them. Nothing may train on them.

| Driver | Finished | Average lap |
| --- | --- | --- |
| Rule-based | 99 of 100 | 42.79 s |

The rule-based driver leaves track 1000065.
