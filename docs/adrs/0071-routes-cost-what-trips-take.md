# 0071. Routes cost what trips really take

- Status: Accepted; implemented
- Date: 2026-12-22
- Extends: [0010](0010-congestion-aware-routing-and-detours.md),
  [0017](0017-road-classes-and-main-road-routing.md) and [0024](0024-per-driver-route-noise.md)

## Context

A route cost its free-flow time plus 1 s per car on it. We logged every trip on six small networks
against that figure. On a busy 20 x 20 grid it said 128 s and trips took 295 s; on empty roads it
said 97 s and they took 127 s. What it missed:

| | Really costs | Search thought |
|---|---|---|
| A turn at any junction | 1.5 to 2 s | 0 |
| A left turn from a main road at lights, over going straight | 6 s, 18 s when busy, 40 s in a jam | 0 |
| Coming to lights from a side street | 2 s, 10 to 20 s when busy | 0 |
| A car standing on the lane | about 5 s | 1 s |
| A car moving on the lane | 0 to 3 s | 1 s |

Drivers therefore zigzagged across grids and turned left at lights when a better way was as short.
A detour was taken however long it was, so in jams 2 to 3% of trips turned round or went in a
circle.

## Decision

- **Junctions and turns cost time.** `path/cost.rs` has a figure for the wait at each kind of
  junction, for a turn, for a left turn on top, and for turning round (30 s). They depend only on
  the roads, are kept until those change, and are never saved.
- **The search stays over junctions, not lanes.** The turn is taken from the best way found to each
  junction. That is not exact, but a test holds it to within 5% of the exact answer on average, and
  an exact search has a place to visit per lane instead of per junction.
- **Standing cars cost 3 s, moving ones 1 s**, shared between a main road's two tracks. 5 s is
  nearer the truth for one driver, but sends everyone off the same road at once and no trip is faster.
- **A queue counts for less the later the driver gets there**, down to nothing after 10 minutes.
- **A detour must be worth it.** It may cost at most 10 s more than staying for each second
  already waited. Rings of full lanes still break.
- **Drivers differ in how much they mind turning**, from 0 to 3 times what it takes, 1 on average,
  hashed as in ADR 0024. Without it, turn costs send everyone round the same two sides of a grid.
- **Alleys and tree-lined streets feel 20% longer** to drivers, so through traffic keeps out unless
  it saves real time.
- **Local streets may be used within 800 m of either end**, not 500 m (`MAIN_ROAD_REACH`). Drivers
  now know what a jammed main road costs, and can go round it.
- **The heuristic weight is 1.75**, not 1.5. Costs are higher, so the search needs the push to
  visit no more junctions than before.

## Results

Before and after, same seeds. Small networks: six seeds of 30 minutes each, trips begun after the
first five.

| Mean trip, seconds | Before | After |
|---|---|---|
| 20 x 20 grid, 800 cars | 126.2 | 122.9 |
| 20 x 20 grid, 4,500 cars | 277.0 | 251.0 |
| One main road and side streets | 106.3 | 88.3 |
| Streets only | 92.5 | 82.4 |
| Two halves joined by two bridges | 129.2 | 127.6 |
| Every other cross street an alley | 54.0 | 50.5 |
| Tree-lined streets between plain ones | 74.2 | 66.9 |

| | Before | After |
|---|---|---|
| 4,500-car grid: trips, stuck, detours | 85,532, 11, 17,533 | 97,978, 3, 8,228 |
| The same: trips that turn round | 2.1% | 0.4% |
| Bridges: trips that turn round | 2.7% | 0.7% |
| Through traffic on tree-lined streets | 35% | 24% |
| 50k grid, three seeds of 30 minutes: trips, stuck | 122,553, 37 | 133,402, 26 |
| 50k hand-drawn town, the same | 91,374, 0 | 89,221, 2 |
| `--scale la`: trips, stuck | 37,729, 13 | 42,104, 18 |
| `--scale la`: ms per tick, four alternating runs | 10.7 | 10.9 |
| 50k grid from a cold start: ms per tick | 0.95 | 1.13 |

## Consequences

- **Small towns use their main roads less.** Lights cost more than a main road's speed wins back
  over a few blocks, so in a 7 x 5 block town the share of driving done on main roads fell from
  47% to 32%, and side streets are busier. Trips there rose 3% (one seed).
- Trips are shorter on every small network and the generated grid carries more. **The hand-drawn
  town of 50,000 cars, all streets and no main roads, completes 2% fewer.** It is full from end to
  end, so there is no better way to find, and turn costs spread its cars a little less.
- The figures were fitted to the junction rules as they are. A change to signal timing or right of
  way may need them measured again.
- Fire trucks pay the same waits when they choose a route, though they do not stop for lights.
- Drivers still choose once, when they set off. Only a full lane makes them think again.

## Rejected

- **Measured times per lane.** Truer, but it is state that would have to be saved, and it lags
  behind a jam as it starts.
- **5 s per standing car.** No better on small networks, and about 1% fewer trips in the hand-drawn
  town.
- **Nothing for moving cars, and forgetting queues after 200 s.** The best on small networks, but
  together they cost the hand-drawn town 9% of its trips.
- **No limit on detours, or a tight one.** Without one, more cars circle. At 3 s per second waited,
  three times as many cars were removed as stuck in a small town filled with 4,000 cars.
