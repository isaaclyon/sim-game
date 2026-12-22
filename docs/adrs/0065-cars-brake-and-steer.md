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
curve's speed or the next road's. The curve's speed comes from 4 m/s² sideways, and is never under 2.5 m/s. Cars react to
the car ahead as it was at the start of the tick (Krauss's model), which cannot collide.

**A reservation lasts until the car is through.** A crossing is held for as long as the car should
need to reach the line and drive the curve, and after that for as long as a car is still on it. One
held up by the car ahead therefore never drives through without a reservation. Fire trucks follow
the same rule. Cars making the same movement share one reservation.

**Jams sleep.** Cars standing still behind a car that may not go are skipped until it may.

**Pulling out needs as much room as driving on** (15 m). With less, trips starting at a bend
always took the gap, and cars on the road waited there until they were removed as stuck.

Turns are derived state: they are not saved, and are worked out again after a load or a road edit.
The save format does not
change. After a load, a car a few metres past a junction may be drawn as if it came from the other
lane of a main road.

## Results

Seed 1, native, against `main` before this change.

| | Before | After |
| --- | --- | --- |
| 50k cars, trips in an hour | 102,317 | 93,655 |
| 50k cars, ms per tick | 0.76 | 0.83 |
| LA size, trips | 40,663 | 37,625 |
| LA size, ms per tick | 5.7 | 9.7 |
| Small town, 12 seeds, removed as stuck | 0 | 6 |
| Four lanes against one, straight on | 2.0x | 2.0x |

- Cities carry 7 to 8% fewer trips, because slowing down takes time.
- **LA size costs about 70% more per tick.** Ordinary towns barely notice. Winning it back is on
  the list in `docs/TONIGHT.md`.
  Most of it is now back: see the amendment below.
- `world/tests/driving.rs` watches a busy town: nobody moves more than 1 m beyond what their speed
  allows in a tick, no car turns more than 0.5 radians in one, and under 0.2% of ticks brake
  harder than drivers choose to. The rest are cars that someone merged in front of.

## Amendment: lanes ahead are kept beside the car

The slow part was one memory read. Every car at the head of a queue is asked for its next lane
every tick, and finding it meant following a pointer to that car's own route, about 100 MB of
them at LA size. `Agents::next_lanes` now keeps the next two lanes in a flat array. It is derived:
`look_ahead` refreshes it whenever a route or the place on it changes, and debug builds check it
against the route at every use.

| LA size, 3,000 ticks after 6,000 | Before | After |
| --- | --- | --- |
| ms per tick, mean | 10.2 | 7.1 |
| ms per tick, 50k cars | 0.87 | 0.79 |

Trips, routes, detours and cars removed as stuck are the same to the last one. The next cost is
the car-following sums themselves, then route searches.

## Amendment (2026-12-22): drawing people apart, and cars that come, go and change track

What the sim keeps is one line per lane and one point per kerb. Drawn as it stands, people walked
and waited inside each other, a car going from one track of a main road to the other darted three
metres sideways within the junction, and cars popped in and out at full speed. All of this is
display only: `world/pose.rs` and the page, never the sim's state or its hash.

- **People** are drawn up to 4 m behind and 0.7 m beside where the sim has them, by amounts that
  come from their agent ID. They catch up over a crossing, so the light and the cars that wait for
  it still agree with what is seen. Riders waiting half way round a left turn spread over the corner.
- **Changing track** straight on takes 14 m of the next road as well as the junction.
- **Playback** (`web/src/agent-playback.ts`) follows sim ticks on a smooth clock one frame behind,
  instead of easing each frame over the usual gap. Pausing holds the picture where it is.
- **Trips** grow in over 0.35 s, and roll on and shrink out over 0.5 s of game time
  (`web/src/agent-motion.ts`). **Brake lights** come from the speed falling between snapshots.
  Indicators would need the next turn in the snapshot and are not drawn.

Staged town, 6,000 ticks: pairs of people standing within 35 cm fell from 350,364 to 24,144, and
moving from 193,418 to 50,397. On-screen speed of steady cars varied by 14% (1x), 11% (3x) and 11%
(10x), and now by 3%, 2% and 6%.
