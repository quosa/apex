# Training log

One entry per experiment, newest first. Lap times are from a standing start, driven by the Rust build without variation.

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
