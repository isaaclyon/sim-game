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

Before and after on the junction rules of ADR 0026 as amended the same day, same seeds. Small
networks: three seeds of 40 minutes each.

| Mean trip, seconds | Before | After | Driving on main roads |
|---|---|---|---|
| 20 x 20 grid, 800 cars | 129.0 | 126.6 | 82% to 81% |
| 20 x 20 grid, 4,500 cars | 318.1 | 285.2 | 62% to 57% |
| One main road and side streets | 113.4 | 91.3 | 29% to 22% |
| Streets only | 98.9 | 85.0 | none |
| Two halves joined by two bridges | 142.5 | 129.4 | 34% to 27% |
| Every other cross street an alley | 56.7 | 50.3 | 30% to 23% |
| Tree-lined streets between plain ones | 77.2 | 69.9 | 31% to 26% |

| | Before | After |
|---|---|---|
| 4,500-car grid: trips, stuck, detours | 53,601, 11, 13,367 | 60,124, 6, 7,794 |
| The same: trips that turn round | 2.8% | 0.8% |
| 50k grid: trips, stuck | 7,849, 8 | 8,525, 2 |
| `--scale la`: trips, stuck | 35,459, 22 | 39,213, 12 |

Ticks take about 2% longer at `--scale la`, and 15 to 20% longer in the 50k grid from a cold start,
where more cars are moving.

## Consequences

- **Lights on a main road are priced at 1 s though they cost about 3.** At 3 s trips are no faster
  and small towns use their main roads half as much (15% of driving in the third row, 5% in the
  sixth), which fills side streets and makes a main road a poor buy. At 0 s trips get slower.
  A left turn at lights is priced at 5 s for the same reason.
- Trips are shorter on every small network and the generated grid carries more. **The hand-drawn
  town of 50,000 cars, all streets and no main roads, completes 2% fewer.** It is full from end to
  end, so there is no better way to find, and turn costs spread its cars a little less.
- The figures were fitted to the junction rules as they are. A change to signal timing or right of
  way may need them measured again.
- Fire trucks pay the same waits when they choose a route, though they do not stop for lights, and going
  out each has a fixed taste for turns, as drivers do.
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
