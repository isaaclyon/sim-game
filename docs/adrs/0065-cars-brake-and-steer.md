# 0065: Cars brake, slow for turns and steer round them

Status: Accepted

## Context

Cars braked instantly, took every corner at full speed, and were drawn on their lane's straight
line until it ended, then on the next one's. At a junction they jumped several metres sideways
and spun on the spot. The player saw this as "janky turns".

## Decision

**A turn is a curve.** `junction/curve.rs` joins two lanes with a cubic Bézier, from the stop
line's distance before the node to the same distance past it. An agent leaves its lane where half
the curve is done and starts the next lane as far along as the rest, so a metre driven is a metre
moved on screen. Walkers use the same curves on the sidewalk. On hairpins (over about 103°) the
lanes overlap and no clean curve exists, so the heading comes round evenly.

**Drivers look ahead.** Acceleration is 3 m/s² and braking 3.5 m/s². Each car takes the highest
speed from which it could still stop behind the car ahead, at the stop line, or slow to the
curve's speed. That speed comes from 4 m/s² sideways, and is never under 2.5 m/s. Cars react to
the car ahead as it was at the start of the tick (Krauss's model), which cannot collide.

**Junctions reserve honest times.** A crossing is held for as long as the car needs to reach the
line, slow down and drive the curve.

**Jams sleep.** Cars standing still behind a car that may not go are skipped until it may.

**Pulling out needs as much room as driving on** (15 m). With less, trips starting at a bend
always took the gap, and cars on the road waited there until they were removed as stuck.

Turns are derived state: they are not saved, and are worked out again after a load or a road edit.
The save format does not change.

## Results

Seed 1, native, against `main` before this change.

| | Before | After |
| --- | --- | --- |
| 50k cars, trips in an hour | 102,317 | 94,905 |
| 50k cars, ms per tick | 0.76 | 0.84 |
| LA size, trips | 40,663 | 38,191 |
| LA size, ms per tick | 5.7 | 9.8 |
| Small town, 12 seeds, removed as stuck | 0 | 3 |
| Four lanes against one, straight on | 2.0x | 2.0x |

- Cities carry 6 to 7% fewer trips, because slowing down takes time.
- **LA size costs about 70% more per tick.** Ordinary towns barely notice. Winning it back is on
  the list in `docs/TONIGHT.md`.
- `world/tests/driving.rs` watches a busy town: nobody moves more than 1 m beyond what their speed
  allows in a tick, no car turns more than 0.5 radians in one, and under 0.2% of ticks brake
  harder than drivers choose to. The rest are cars that someone merged in front of.
