# Apex: a top-down racer that learns to drive


## Goal and stack

Build the simulation once in Rust, compile it to native code for training and to WebAssembly for the browser game. PyTorch learns the driving; the browser runs the result. The finish line is a web page where you race a grid of cars that taught themselves to drive.

| Part | Choice | Why |
| --- | --- | --- |
| Simulation | Rust library, no engine | Same code trains and plays, so what the car learned still holds in the game |
| Training bridge | PyO3 + maturin, batched NumPy arrays | One Python call steps hundreds of cars |
| Learning | Single-file PPO in PyTorch, CleanRL style | You can read every line of the algorithm |
| Game | TypeScript, Vite, Canvas 2D, wasm-bindgen | No install, easy to share, quick to iterate |
| Car brain in the browser | Hand-written forward pass in Rust | The network has about 5,000 weights; a runtime such as ONNX is unnecessary |

**Why not Unity.** ML-Agents would get you to a driving car sooner: ray sensors, PPO and self-play come built in, and it is [still being released](https://docs.unity3d.com/Packages/com.unity.ml-agents@4.0/changelog/CHANGELOG.html). But those are the parts this project is about building. Unity is the better pick if the goal becomes a polished 3D game.

## Architecture

```mermaid
flowchart TD
  sim["<b>crates/sim</b>: pure Rust, no I/O, no clock<br/>track, physics, rays, progress, collisions<br/>builds the observation, runs the policy forward pass"]
  py["<b>crates/sim-py</b>: native build<br/>PyO3, steps hundreds of cars per call"]
  wasm["<b>crates/sim-wasm</b>: browser build<br/>wasm-bindgen, steps one race at 60 Hz"]
  train["<b>train/</b>: Python<br/>PPO, league of past policies"]
  web["<b>web/</b>: TypeScript<br/>canvas, keyboard, race screens"]
  sim --> py --> train
  sim --> wasm --> web
  train -- policy.json --> web
```

Four rules keep the two sides identical. Break one and a car that drives well in training will drive badly in the game, with nothing in the logs to say why.

1. **The observation is built only in Rust.** Python and TypeScript never compute a ray or scale a value.
2. **Fixed time step.** Physics runs at 60 Hz and the driver decides every 4th step (15 Hz). The renderer interpolates between steps.
3. **All randomness comes from a seed passed in.** The core never reads a clock or a global generator.
4. **Use the `libm` crate for sin, cos and tan.** Standard-library versions can differ in the last digits between native and WebAssembly builds. A test replays the same inputs in both and compares state hashes.

The policy file carries a version, the ray angles and the scaling constants next to the weights. The game refuses a file that does not match its build.

## Simulation spec

These values were run in a throwaway Python prototype and give a car that must brake for corners. Units are metres, seconds and radians.

| Car | Value |
| --- | --- |
| Size | 4.5 × 2.0, wheelbase 2.6 |
| Acceleration, braking | 8 and 14 m/s² |
| Drag | 0.0032 × v², so top speed is 50 m/s |
| Steering | ±0.5 rad, moving at most 3 rad/s |
| Grip | 14 m/s² sideways |

**Physics.** Use a bicycle model with a grip limit: turn rate is `v × tan(steer) / wheelbase`, capped at `grip / v`. Above the cap the car runs wide. That single line is what makes racing lines and braking points matter. Sliding and drifting can come later, behind the same interface.

**Track.** A track is a closed centreline of 256 evenly spaced points and a half-width of 6 m. The generator places 9 to 14 points around a circle at radius 60 to 190 m and smooths them with a Catmull-Rom spline. It rejects corners tighter than 10 m radius and tracks that come too close to themselves. Laps come out around 700 to 1,200 m.

**Rays.** Cast 13 rays from the car against the left and right edges, up to 120 m, and return the nearest hit. Pack them tighter toward the front, where the car needs to see corners: 0, ±8, ±18, ±30, ±45, ±70 and ±100 degrees.

**Progress.** Project the car onto the centreline and measure metres gained since the last decision. Search only the few points around the previous position. A whole-track search can jump to a neighbouring stretch at a hairpin and pay out free progress.

**Crash.** The car is out when any of its four corners leaves the track.

**Speed.** Rays dominate the cost: testing every wall segment took about 97% of simulation time in the prototype. Start with that simple version, then add a grid lookup and check it returns the same distances.

## Learning spec

This recipe works at small scale. In the prototype, about 7 minutes of training on two CPU cores produced a driver that finished all 100 tracks it had never seen. Its laps were 24% shorter than the rule-based driver's. No GPU is needed.

**What the car sees (16 numbers).** The 13 ray distances divided by 120, speed divided by 50, steering angle divided by 0.5, and the share of grip in use.

**What it controls (2 numbers).** Steering from -1 to 1, and one pedal from full brake (-1) to full throttle (1).

**Reward.** Metres of progress since the last decision divided by 3.3, minus 5 for a crash. A crash ends the attempt; so does a 60-second time-out.

**Network.** Two separate networks, one for driving and one for estimating future reward. Each has two hidden layers of 64 with tanh.

| PPO setting | Value |
| --- | --- |
| Cars in parallel | 256 |
| Decisions per car per update | 128 |
| Passes over the data, minibatch | 6, 4,096 |
| Learning rate | 3e-4, falling linearly to 0 |
| Discount, GAE lambda | 0.99, 0.95 |
| Clip, entropy bonus | 0.2, 0.003 |
| Starting log standard deviation | -0.5 |

### Prototype results

Every driver was tested from a standing start on the same 100 unseen tracks.

| Driver | Training | Tracks finished | Lap time vs rule-based |
| --- | --- | --- | --- |
| Rule-based | None | 100 | 43.6 s average |
| 300 random tracks | 9M decisions, 1 run | 100 | 24% shorter |
| 300 random tracks | 3M decisions, 3 runs | 92, 92, 96 | 19% shorter |
| One track only | 3M decisions, 2 runs | 80, 82 | 20% shorter |
| Rewarded for speed, not progress | 3M decisions, 1 run | 89 | Not measured |
| Rewarded only for staying alive | 3M decisions, 1 run | 0 | It parks |

Lap times compare only the tracks each driver finished.

- **Expect a dead start.** In the 9M run almost nothing finished for the first million decisions. Then the finish rate went from 14% to 88% within the next 300,000. Do not tune anything before that point.
- **Track variety buys reliability, not pace.** Training on one track gave similar lap times but about twice the failures or more.
- **Handle time-outs separately from crashes.** On a time-out, add the estimated future reward; on a crash, do not. Mixing them up teaches the car that long, clean driving ends badly.

## Milestones

Ten steps, each ending in something you can see and a test that proves it. There are two good places to pause: after step 3 you have a game with bots, and after step 7 you can race a learned ghost.

### 0. Skeleton

Set up the Rust workspace, the Python binding, the WebAssembly binding and an empty web page. One command, `just test`, runs everything.

**Done when** the same Rust function returns the same value in cargo, pytest and a headless browser, in CI.

### 1. Drive it yourself

Add one fixed track, car physics, crash detection, a lap timer and arrow keys.

**Done when** you can finish a lap, and a recorded input replay ends in the same state hash in the native and browser builds.

### 2. See what the car sees

Add the 13 rays, progress along the track and the random track generator. Draw rays and progress as a debug overlay.

**Done when** rays match hand-calculated distances in a straight corridor, one lap of progress equals the track length within 1%, and 1,000 generated tracks pass the validity checks.

### 3. A driver with no learning

Steer toward the average ray direction, weighted by distance squared; the steering command is 2.5 × that angle. Brake for the shortest of the three front rays: target speed = √(18 × (distance - 6) + 64).

Freeze the 100 test-track seeds here. They judge every later driver and are never trained on.

**Done when** it finishes at least 95 of the 100 test tracks. The prototype finished 100.

### 4. The training gym

Expose a batched `reset`, `step` and `observe` to Python. Write the evaluation script before any learning code.

**Done when** the rule-based driver gets identical lap times through Python and in Rust, and 256 cars run at 50,000 decisions per second or more.

### 5. First learned lap

Add PPO and the reward, and train on a single track. Log finish rate, lap time and reward to a CSV file.

Add a screen that shows the progress: a crowd of cars drives with the policy from each stage of the training, from the first attempts to the first full lap, then a few stages that show the speed improving.

*Changed during the project:* the network's forward pass in Rust and the view of early and late checkpoints were planned for step 7. They moved here because the project owner wanted to see the cars' progress as they learn.

**Done when** three different seeds each finish the training track.

### 6. Drive any track

Train on 300 random tracks, about half of them reversed, for 9 million decisions.

**Done when** the policy finishes at least 98 of the 100 test tracks with laps at least 15% shorter than the rule-based driver.

### 7. The brain in the browser

Add a ghost race against the step 6 driver. The Rust forward pass and the view of the training stages already came in step 5, and watching the learned driver on any track in step 6.

**Done when** Rust and PyTorch outputs agree within 0.00001 on 1,000 recorded observations, and browser lap times match the evaluation script.

### 8. Racing in a pack

1. Add car-to-car contact, then let each ray also report the distance to the nearest car and its closing speed. The input grows from 16 to 42 numbers.
2. Start from the step 6 network with the new input weights at zero, so it already drives on the first update.
3. Add a small reward for gaining on rivals and a penalty for the car that causes contact.
4. Train against a mix of the current policy and saved older ones, so it does not learn to beat only itself.

**Done when** in 8-car races on the test tracks, it beats the step 6 policy in at least 70% of races and causes less contact. These are starting targets; this step was not prototyped.

**Result:** less contact by far, 3 bumps per race against 46, but it wins 65.5% of races, not 70%. The cars are equally fast, so the starting grid decides most races. Details are in `runs/LOG.md`.

### 9. The AI race

Add a starting grid, three laps, live standings, a spectator camera and a slot for you. Vary engine power and grip by ±20% during training, then use those same settings for difficulty and to give each car its own character.

**Done when** someone who has never seen it can open the link and finish a race without instructions.

## Working with Claude Code

Run one milestone per session, and have Claude Code write the "done when" test before the feature. The two prototype files in `docs/reference/` are for checking numbers, not for porting line by line.

From step 5 on, keep the judge out of the agent's reach. An agent asked to raise a finish rate can also do it by editing the evaluation or training on the test tracks. `.claude/settings.json` makes Claude Code ask before editing `eval/`. That covers its edit tools, not shell commands, so check diffs there.

### First prompt

```text
Read docs/PLAN.md and CLAUDE.md. We are doing milestone 0 only.
Plan first: list the files you will create and how the "done when" test will work
in cargo, pytest and a headless browser. Wait for my OK, then write that test,
then make it pass. Do not start on physics or tracks.
```

## Risks and open choices

Step 8 is the real unknown: single-car learning is proven by the prototype, but racing in a pack is not. If it stalls, step 9 still works with the step 6 driver plus a simple rule for avoiding other cars.

- **The native and browser builds could drift apart.** This was not tested in the prototype. The hash check in step 1 is there to catch it before any training depends on it.
- **Rust's WebAssembly tooling has moved.** The old rustwasm organisation was [closed in 2025](https://blog.rust-lang.org/inside-rust/2025/07/21/sunsetting-the-rustwasm-github-org) and wasm-bindgen moved to its own. Call `wasm-bindgen` directly from the `justfile` instead of relying on wasm-pack.
- **Softer walls change the reward.** Rewarding speed worked almost as well as rewarding progress, but only because leaving the track ended the attempt. If walls ever bounce the car back, keep the progress reward, or circling on the spot could start to pay.

### Your call

- [ ] Rust or C++ for the core. The plan works with either; Rust has the smoother path to both Python and the browser.
- [ ] After step 6, rewrite the trainer in MLX as a side exercise. The network is tiny, so the PyTorch results give you an exact target to match.
