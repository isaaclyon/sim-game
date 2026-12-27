# 0064. Main roads have two lanes each way

- Status: Accepted; two tracks at most is superseded by
  [0091](0091-avenues-and-junctions-that-fit.md)
- Date: 2026-12-21
- Extends: [0006](0006-agents-pathfinding-and-traffic-model.md),
  [0009](0009-intersection-rules.md) and [0017](0017-road-classes-and-main-road-routing.md)

## Context

Every road has one lane each way. ADR 0017 sends the middle of long trips onto main roads, and at
Los Angeles scale that cut completed trips by about 30%, because those trips now share a single
lane. A left-turner waiting for a gap also holds up everyone behind it (ADR 0009). The road board
already draws main roads with two lanes each way.

Road `k` owns lanes `2k` and `2k + 1`. Routes, walkers, lots, power, fire cover and saves all
rely on that, so a `LaneId` in practice means "this road, in this direction".

Baselines on `846d92a` plus ADR 0062, seed 1, native, Apple Silicon:

| `traffic_bench` | Trips | Stuck despawns | Mean ms/tick |
|---|---|---|---|
| Grid, 50k agents, `--ticks 36000` | 81,397 | 1 | 0.54 |
| `--scale la` | 30,887 | 15 | 8.26 |

## Decision

- **Main becomes four-lane.** No new class. Price, speed and the 12 m of asphalt stay, so lots,
  buildings and sidewalks do not move. The four lanes are 3 m wide, with centres 1.5 m and
  4.5 m from the middle of the road.
- **A `LaneId` still means a direction.** A main road's direction holds two queues, called
  tracks: 0 beside the kerb, 1 beside the centre line. Routes do not mention tracks, so the route
  graph does not grow. Every other class has track 0 only.
- **A car picks its track as it enters a road**, by its next turn: left takes the inner track,
  right takes the outer, straight on or the end of its trip takes the one with fewer cars (the
  outer on a tie). It stays there to the end of the road. From one main road to the next it
  keeps its track unless the other has at least three cars fewer, since changing crosses the car
  beside it. A car pulling out waits for room on the track it needs.
  *Amended 2026-12-27:* a car that picks a track as it pulls out or turns in counts each one waiting to turn left
  as three, unless they have a turn lane. A junction of wide roads with 2 in 8 turning left clears 15% sooner.
- **The track is a preference.** If the wanted track has no room and the other does, a car
  held for 10 s takes the other. Any turn is allowed from either track, so a detour
  or a wrong track never strands a car; it only conflicts with more traffic.
- **Junctions work per track.** Each track has its own place on the junction circle, and a
  reservation names the track it leaves and the one it enters. The crossing test of ADR 0009 then
  covers the new cases:
  - Two cars side by side going straight on cross together.
  - Two cars entering the same road in different tracks do not conflict unless their paths cross.
  - Two cars from the same approach whose paths cross do conflict, and the one keeping its
    track goes first. Changing track happens only here.
- **Signals stay per approach.** Both tracks share a light. Right on red is from the outer track
  only. A protected left is earned by a starved left-turner at the front of either track, and
  lasts from 6 s up to 15 s while more left-turners keep coming.
- **Stuck means stuck.** A car's wait starts again once it is cleared to cross, and does not run
  while it queues at a plain join behind a road that is moving. Both used to remove cars that
  were about to go.
- **Order stays fixed:** by lane, then track, everywhere lanes are visited or ties are broken.
- **Routing counts queues per track**, so the delay of ADR 0010 is the cars on a lane divided by
  its tracks. The traffic view's jam is divided the same way.
- **Changing class keeps cars** (ADR 0048). A main road made into a street merges its two queues
  by position, cars already cleared to cross first. Cars that overlap wait until there is space.
- **Saves:** version 16 adds the inner queues, each car's track and each reservation's tracks as
  a section after the world, as the town name is (ADR 0061). Versions 12 to 15 still load, with
  every car in the outer track. The tracks are hashed.
- **Snapshots keep their format.** A car's position already includes its distance from the
  centreline. The page only paints the new lane lines.

## Results

One lane each way (`main` with ADR 0062) against this change: seed 1, native, Apple Silicon,
interleaved runs, times as the range over two or three runs.

| | One lane | Four-lane | Target | |
|---|---|---|---|---|
| Main-road cars through a signalled crossing in 5 min, straight on | 256 | 512 | 1.7 times | met, 2.0 |
| The same with one in five turning left | 194 | 318 | none set | 1.6 |
| Trips, `--scale la` | 30,887 | 40,663 | +25% | met, +32% |
| Trips, 50k grid, `--ticks 36000` | 81,397 | 102,317 | none set | +26% |
| Stuck despawns, `--scale la` | 15 | 8 | 15 or fewer | met |
| Stuck despawns, 50k grid | 1 | 4 | under 10 | met |
| Mean ms/tick, 50k grid | 0.53 to 0.54 | 0.65 | under 2 | met |
| Mean ms/tick, `--scale la` | 4.1 to 4.6 | 5.7 to 6.6 | +15% | **missed, about +40%** |

In the run with left turns, the two side streets got fewer cars across: 70, against 92 before.
Longer protected lefts take time from them.

Part of the drop in stuck despawns is the fairer count: one lane each way scores 6 at LA scale
under the same rule. The missed time has no single cause. A third more cars cross junctions, and
each decision weighs twice as many queues on a main road.

## Consequences

- Existing towns with main roads gain capacity as soon as they load. Replays with main roads end
  differently and need new expectations.
- A waiting left-turner no longer blocks cars going straight on or right, except where the inner
  track is full.
- Cars do not change track mid-road or overtake. On a long road without junctions one track can
  stay fuller than the other. Highways will need lane changes and their own ADR.
- Side streets cross more traffic at junctions without signals. The patience rules of ADR 0009
  still get them in, but a T-junction on a busy main road may need signals later.
- More cars on a road make more noise and dirtier air beside it, since both follow traffic flow.
- LA scale is already over its budget (ADR 0012), and this adds about 40% there. Ordinary towns
  are far below theirs.

## Rejected

- **Four `LaneId`s per main road.** It breaks the `2k` arithmetic throughout the sim and in every
  save, and grows the graph that routes search.
- **One queue with half the spacing, drawn as two lanes.** Much less work, and it doubles how many
  cars fit, but one waiting left-turner would still stop both lanes.
- **A separate avenue class above Main.** Main would then need a new picture, and existing towns
  would have to rebuild to get relief.
- **Lane changes mid-road.** All cars drive at the limit, so there is nothing to overtake. The
  gain is evening out the queues, which the choice at each junction mostly does.
