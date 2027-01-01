# Training log

One entry per experiment, newest first. Lap times are from a standing start, driven by the Rust build without variation.

## Milestone 8: racing in a pack

`just train-pack`: the driver of milestone 6 with 26 new inputs, 27M decisions, 3 points for each car passed, 3 off for each bump it is to blame for. Half of the packs start from the grid. In a race 4 cars of one driver meet 4 of the other over 3 laps, twice on each track with the grid swapped. The better average place wins. The opponent is the driver of milestone 6.

The moment of each run was chosen on 100 check tracks. Then 200 other check tracks, and one look at the 100 test tracks:

| Seed | Update | Won when chosen | Won, other check tracks | Won, test tracks | Bumps caused per race | Out of the race |
| --- | --- | --- | --- | --- | --- | --- |
| **0** | 636 | 71.8% | 64.4% | 65.5% | 3.1, rivals 46.3 | 2%, rivals 28% |
| 1 | 823 | 65.7% | 63.6% | 70.3% | 3.6, rivals 48.9 | 2%, rivals 27% |
| 2 | 748 | 71.5% | 64.9% | 67.7% | 4.2, rivals 42.9 | 3%, rivals 30% |

**The target of 70% of races is missed.** Seed 0 was best when choosing, so it is the driver in the game, with 65.5%. Seed 1 passes on the test tracks, but picking it for that would be choosing by the test tracks. The other target, less contact, is met by a wide margin.

- **The grid decides most races.** With the better places on the grid (1, 3, 5, 7) the new driver wins 92 to 99% of races, from the others 30 to 38%. The cars are equally fast and the road is narrow: in races of three earlier runs there were 0.1 to 0.6 passes per race.
- **It wins by staying on the road.** Rivals bump into others and leave the track, and the new driver does not. When no rival goes out, it wins 45 to 52%.

What was tried, 3 seeds each. All are the last policy, without choosing a moment. The first block was judged on 60 check tracks, where chance is worth about 5 points, the second on 200 others:

| Experiment | Decisions | Won | Bumps caused |
| --- | --- | --- | --- |
| Bump 3, place 0.5 | 9M | 60, 50, 57% | 13 to 14 |
| Bump 3, place 3 | 9M | 58, 58, 53% | 12 to 13 |
| The same, a crash costs 20, not 5 | 9M | 48, 46, 41% | 9 to 14 |
| Bump 3, place 3 | 27M | 54, 66, 63% | 3 to 6 |
| The same, bump 1 | 27M | 59, 59, 69% | 10 to 21 |
| Bump 3, more rivals from milestone 6 | 27M | 66, 59, 55% | 3 to 5 |
| | | | |
| **Bump 3, place 3, half start from the grid** | 27M | 59, 64, 67% | 2 to 4 |
| The same, bump 1 | 27M | 49, 66, 66% | 5 to 6 |
| The same, place 10 | 27M | 60, 59, 62% | 2 to 4 |
| The same, twice as long | 54M | 55, 49, 61% | 1 to 3 |

- The row with a costly crash also had place 0.5.
- **Starting from the grid cut crashes** from 3 to 10% to 1 to 2%, because most cars went out in the first lap. Those runs also restart every 30 s instead of 60 s.
- **Training longer made it too careful.** It caused fewer bumps, and passed less.
- The chosen recipe is ahead of the next by about 3 points on average, which is within chance.

**The contact rule was changed on the way.** At first both cars shared the hit. Then a penalty for bumps gave careful drivers who lost: they were pushed off the road by those who did not care.

| Shared hit, 9M decisions | Won | Bumps caused, rivals |
| --- | --- | --- |
| Bump 0.5, place 0.5 | 59, 50, 51% | 36, 40 |
| Bump 3, place 0.5 | 24, 22, 25% | 14 to 19, 48 |
| Bump 3, place 3 | 16, 40, 31% | not noted |

Now the car that did more to close the gap takes the whole hit, and the other drives on. The same bump 3 drivers then won 50, 58 and 57% without any new training.

```text
python train/judge_pack.py runs/pack-0 runs/pack-1 runs/pack-2
```

## Milestone 6: any track, 9 million decisions

`just train`: 300 random tracks, 9M decisions, steering cost 0.15. The moment is the fastest that finishes at least 99.5% of 1,000 check tracks. Then one look at the 100 test tracks:

| Seed | Update | Check tracks finished | Test tracks finished | Laps against the rule | Failed |
| --- | --- | --- | --- | --- | --- |
| **0** | 220 | 99.9% | 98 | -24.1% | 1000000, 1000096 |
| 1 | 260 | 99.5% | 97 | -24.0% | 1000000, 1000013, 1000096 |
| 2 | 260 | 99.5% | 98 | -23.9% | 1000000, 1000096 |

Seed 0 is the best on the check tracks and is the driver in the game. The target was 98 and 15%, so it passes with nothing to spare on reliability. All seeds fail the same two tracks.

**The test tracks were looked at twice.** The first recipe (steering cost 0.5, moment chosen on 100 check tracks) finished 97, 96 and 97. The recipe was then changed on the 1,000 check tracks alone, so this result can still be a little lucky.

What was tried, one change at a time, 3 seeds each. The numbers are the last policy on the 1,000 check tracks:

| Experiment | Finished | Laps against the rule |
| --- | --- | --- |
| Steering cost 0.5 | 99.1, 97.9, 99.0% | -24.3, -24.1, -24.2% |
| 3,000 training tracks | 97.8, 94.0, 98.9% | -24.2, -23.9, -24.4% |
| A crash costs 20, not 5 | 97.5, 99.4, 99.3% | -24.1, -24.3, -24.0% |
| Spread falls to 0.1 | 97.9, 97.5, 99.2% | -23.8, -23.6, -23.2% |
| **Steering cost 0.15** | 99.2, 99.8, 99.1% | -24.5, -24.5, -24.3% |
| No steering cost | 99.7, 100, 100% | -24.1, -24.1, -24.5% |

- **The drivers sometimes hesitate.** In about half of the failures looked at, the car brakes for a sharp corner, straightens the wheel and rolls off the road. In the others it runs wide.
- A little noise on the actions cures most of it: on 400 other tracks seed 0 went from 97% to 99.75% with noise of 0.1. The game does not use this.
- **The steering cost buys smoothness with reliability.** With 0.5 the wheel changes direction 0.7 to 0.9 times a second on the circuit, with 0.15 it is 0.9 to 2.0, with none 2.2 to 4.4. No cost is the most reliable. 0.15 is the compromise, because jerky driving was the complaint.

- On the circuit, which it never trained on, the chosen driver laps in 35.45 s.

```text
python train/judge.py runs/any-0 runs/any-1 runs/any-2
python train/stages.py runs/any-0 0 4 10 20 28 40 60 100 220
```

## Smoother steering and the racing line, on the circuit

Question from the project owner: the cars are jerky in tight corners and hug the inside. Would more training find the racing line? Each row changes the settings of milestone 5 as named, with seeds 0, 1 and 2. Lap times and steering are from the driver without variation, in the Rust build.

| Experiment | Decisions | Laps, s | Steering reversals a second | Varied cars finished |
| --- | --- | --- | --- | --- |
| Milestone 5 | 3M | 36.40, 36.13, 36.23 | 7.4, 5.5, 4.9 | 98 to 100% |
| Longer | 9M | 36.33, 36.18, 36.20 | 10.6, 12.3, 12.0 | 94 to 98% |
| Discount 0.995 instead of 0.99 | 3M | failed, 38.15, 37.38 | 4.2, 4.9 | 94 to 95% |
| Spread falls to 0.1 | 3M | 37.52, 36.98, 36.83 | 4.1, 6.3, 4.8 | 100% |
| Steering cost | 3M | 36.00, 36.32, 35.97 | 1.4, 1.3, 1.3 | 89 to 95% |
| **Steering cost, longer** | 9M | failed, 34.88, failed | 1.7 | 98 to 100% |
| Steering cost, longer, spread falls to 0.1 | 9M | 34.90, failed, 35.05 | 3.0, 1.9 | 97 to 100% |

The steering cost is `0.5 * (requested steering - steering angle)^2` per decision, taken off the reward. Both are on the observation's scale, -1 to 1, so a car is only charged for what it can see. Neither the observation nor the physics changes.

- **The steering cost cures the jerks** without costing time. Before it, jerking was free.
- **More training moves the slowest point to the apex.** After 3M decisions the cars were slowest about 10 m past it. With 9M they brake earlier and pass within 1 m of the inner limit in three of the five tight corners. With the steering cost the slowest point is still up to 10 m past the apex in some corners.
- **Only both together are faster**, by about 1.3 s. The cars also run wide on the exit. They still do not start all corners wide.
- **They leave little margin.** In three of the six long runs with the steering cost, the last policy without variation leaves the track, at about 85% of the lap, while nearly all varied cars finish. Over the last 20 updates it finished 7, 20 and 13 times, and 16, 6 and 20 times with the falling spread. Do not judge a run by its last policy alone.
- Braking uses no grip in this model, so braking deep into a corner is right here and the ideal line differs from the textbook one.

## Milestone 5: the circuit, 3 million decisions

`just train` with the settings from `docs/PLAN.md`, on the hand-drawn circuit only. For comparison, the rule-based driver needs 44.78 s.

| Seed | First lap after | First lap | Last policy | Of 64 cars that vary, finished |
| --- | --- | --- | --- | --- |
| 0 | 197,000 decisions | 47.15 s | 36.40 s | 63 |
| 1 | 164,000 decisions | 53.92 s | 36.13 s | 64 |
| 2 | 164,000 decisions | 53.78 s | 36.23 s | 64 |

- Each seed took about 90 seconds with all three running side by side on four cores.
- The first lap is slow and careful. After it the cars get faster, and for the next half a million decisions or so the driver without variation leaves the track at the first tight corner, at 24% of the lap. It laps reliably from about 1.3 million decisions.
- No sign of the dead start in `PLAN.md`: one track is easier than 300.
- These drivers know one track. How they do on others is a question for milestone 6.

The training screen shows seed 2: updates 0 to 5, 19, 40 and 91.

```text
python train/stages.py runs/circuit-2 19 40 --all runs/circuit-0 runs/circuit-1 runs/circuit-2
```
