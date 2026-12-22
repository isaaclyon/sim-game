# 0072. People go whichever way gets them there soonest

- Status: Accepted; implemented
- Date: 2026-12-22
- Supersedes: how people choose a bus, and how long they expect to wait, in
  [0069](0069-bus-lines-of-roadside-stops.md)
- Amends: [0026](0026-walking-trips-and-household-cars.md) and
  [0070](0070-bikes-and-bike-lanes.md), in who leaves the car or bike at home

## Context

People compared a bus timetable with a drive at a fixed 8 m/s, and car owners accepted up to ten
minutes more by bus. Neither side was what the trip would take. Owners rode slow buses past empty
roads, filled them, and left people without a car standing at the stop. In a jam they drove on
although walking was quicker.

## Decision

- **One place compares times from door to door**, `world/modes.rs`, as things stand when someone
  sets out.
  - On foot or by bike: straight-line distance, a quarter more for the streets, at their own pace.
  - By car: the route they have just looked up, each lane at the speed its cars go now, plus
    turns, junctions and the cars already waiting to join the first road.
  - By bus: both walks, the wait, and the ride along the line's own route at the same lane speeds,
    with 9 seconds a stop.
- **The wait is what the buses offer now.** Uneven gaps make it longer, as more people arrive in
  the long ones. Each bus that will be full before it has room for them adds one gap, counting who
  is aboard, who gets off first and who is ahead in the queue. Nobody sets out for a bus they
  expect to give up on (15 minutes).
- **The quickest wins.** Someone without a car takes the bus just when it beats walking or their
  bike. An owner takes one that is quicker than driving, or slower by less than a taste of their
  own, 0 to 90 seconds, drawn from the seed and their ID. If walking or their bike beats the car,
  they leave it at home.
- **Short trips stay on foot or by bike** within the limits of ADR 0026 and 0070, unless a bus is
  quicker. A car is only weighed beyond them.
- **Unchanged:** children, lifts to school, and that a car or bike taken from home comes back.
- **Nothing is saved.** Times are worked out from where cars, buses and people are. The
  card's "6 min quicker than walking" is remembered only until the city is loaded again. Over
  driving it gives no number: a queue standing still is reckoned as if it stayed so, which can
  make a drive look hours long.
- **No search per way of going.** Owners' one car route is searched as before and then timed.
  Each line is timed at most once a tick.

## Consequences

Days of play in four kinds of town, before and after; the last two rows are means of three seeds.

| Town | Mean trip, s | Owners by bus | Others by bus | Gave up waiting |
|---|---|---|---|---|
| Small town, 3 buses | 143 to 120 | 16% to 4% | 33% to 32% | 0 to 0 |
| 13,000 people, 2 lines | 167 to 133 | 20% to 9% | 34% to 23% | 285 to 0 |
| Busy, 7,000 people | 374 to 332 | 28% to 2% | 50% to 53% | 442 to 1 |
| Jammed, 14,000 people | 1,173 to 638 | 7% to 1% | 15% to 9% | 2,398 to 157 |

**Far fewer owners ride.** A bus sits in the same traffic as the cars and has stops and a wait on
top, so it is rarely quicker. In a jam owners go by bike or on foot instead (car trips 75% to 41%).
A larger taste changed little: up to 300 seconds gave 7%, 9% and 4% in the first three towns.
For buses to win drivers they need a way past the queue, which makes bus lanes worth building.

Times are what the roads are like at the start. A jam that forms on the way is not foreseen: in
badly congested towns, drives still take longer than reckoned.

`traffic_bench` has no residents and is unchanged (within 0.1% of instructions, default and
`--scale la`). Whole towns take 6% fewer to 19% more, the most in the jammed one, which finishes
46% more trips.
