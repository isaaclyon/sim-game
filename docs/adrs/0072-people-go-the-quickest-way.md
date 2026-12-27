# 0072. People go whichever way gets them there soonest

- Status: Accepted; implemented; amended by [0081](0081-shifts-and-outings.md): drivers to work
  count the worst rush of the next six clock hours, a policy to hold cars back that overstates real drives three to
  four times, and riders not going to work with none; the 0 to 90 seconds of taste for a slower bus now grow with the drive, up to 2.75 times as long, and prices
  count as time ([policy spec](../POLICY-SPEC.md))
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
    A bike also pays for the junctions on the way, more when the traffic is heavy.
  - By car: the route they have just looked up, each lane at the speed its cars go now, plus
    turns, junctions and the cars already waiting to join the first road.
  - By bus: both walks, the wait, and the ride along the line's own route at the same lane speeds,
    with 9 seconds a stop.
- **The wait is what the buses offer now.** Uneven gaps make it longer, as more people arrive in
  the long ones. Each bus that will be full before it has room for them adds one gap, counting who
  is aboard, who gets off first and who is ahead in the queue. Nobody sets out for a bus they
  expect to give up on (15 minutes).
- **They reckon with the rush that is coming.** The first to leave see empty roads and have the
  jam form around them. So people ask those who leave when they do how long the drive to work took
  last time, against clear roads (`world/rush.rs`). No drive is reckoned quicker than that. A bus
  is judged by the worst of it over half a round, as its riders have yet to walk, wait and ride.
  Every worker's last trip to work is saved already (ADR 0058), so saves are unchanged.
- **The quickest wins.** Someone without a car takes the bus just when it beats walking or their
  bike. An owner takes one that is quicker than driving, or slower by less than a taste of their
  own, 0 to 90 seconds, drawn from the seed and their ID. If walking or their bike beats the car,
  they leave it at home. They ride only where the way feels no longer than twice their limit of
  ADR 0070, so bike lanes, which feel shorter, get more of them out of the car.
- **Short trips stay on foot or by bike** within the limits of ADR 0026 and 0070, unless a bus is
  quicker. A car is only weighed beyond them.
- **Unchanged:** children, lifts to school, and that a car or bike taken from home comes back.
- **Nothing is saved.** Times are worked out from where cars, buses and people are. The card
  says only "Should be quicker than walking": it is what they expected, and a jam can prove them
  wrong. It gives no minutes, goes once they are off the bus, and is forgotten on a load.
- **One search at most per way of going.** Owners' one car route is searched as before and then
  timed; one who would be quicker by bike has that way searched, within their limit.
  Each line is timed at most once a tick.

## Consequences

Measured over three days with each of three seeds. "Before" is `main`. Lines were laid as a
sensible player would, from homes to jobs with a stop about every 300 m, four with four buses each
in the bigger towns. The last two columns are people without a car going over 600 m.

| Town | Mean trip, s | Owners by bus | Boardings a day | Gave up a day | Others by bus | Their trip, s |
|---|---|---|---|---|---|---|
| Small, 400 people | 142 to 109 | 14% to 1% | 113 to 44 | 0 to 0 | 100% to 100% | 269 to 279 |
| Quiet, 3,000 | 180 to 148 | 11% to 0% | 581 to 181 | 0 to 0 | 65% to 57% | 582 to 594 |
| 15,000, 2 lines | 166 to 143 | 6% to 2% | 1,587 to 508 | 58 to 0 | 70% to 34% | 655 to 555 |
| Busy, 9,000 | 226 to 200 | 10% to 0% | 1,905 to 500 | 0 to 0 | 59% to 43% | 654 to 646 |
| Busy, 13,000 | 406 to 365 | 5% to 3% | 1,728 to 909 | 176 to 35 | 48% to 23% | 915 to 795 |
| Busy, 19,000 | 506 to 428 | 2% to 3% | 1,312 to 1,198 | 572 to 72 | 34% to 20% | 1,059 to 820 |
| Jammed, 33,000 | 496 to 385 | 1% to 2% | 1,285 to 1,414 | 662 to 2 | 22% to 17% | 1,005 to 794 |

**What people expect is close to what they get.** Medians of time taken over time reckoned, for
trips from home; the first figure of each pair is without the rush and the junctions for bikes.

| Town | Bus, no car | Slower than their walk | Drive | Bike |
|---|---|---|---|---|
| 15,000, 2 lines | 1.25 to 0.89 | 48% to 22% | 1.38 to 1.07 | 1.45 to 0.94 |
| Busy, 9,000 | 1.03 to 0.83 | 23% to 16% | 1.15 to 0.87 | 1.27 to 1.06 |
| Busy, 13,000 | 1.53 to 1.00 | 60% to 33% | 1.37 to 0.75 | 1.45 to 1.03 |
| Busy, 19,000 | 1.79 to 0.90 | 75% to 11% | 1.82 to 0.90 | 1.48 to 0.93 |
| Jammed, 33,000 | 1.88 to 1.20 | 87% to 71% | 1.76 to 1.05 | 1.56 to 0.98 |

In the jammed town most of the few who still ride in the morning (20 a day) would have been quicker
on foot. In the town of 19,000 only 3 a day do, so its figures for the bus rest on few trips.

**A line is worth building for the way home, and for the morning only where roads flow.** Against
the same towns without lines, people without a car going over 600 m take 0.59 to 0.66 of their
walking time home instead of 0.73 to 0.84 (busy and jammed towns), and a ride home saves 320 to 390
seconds. To work, 56% ride in the quiet town and 30% in the busy one of 9,000, but 3% or fewer in
the larger ones, where the lines make the way to work no shorter. A bus stands in the same queues as
the cars, and on foot people pass them: before the rush was reckoned with, morning riders in the town
of 19,000 spent more than half their trip on a bus in traffic. A ride is given no bonus for this. It
takes a way past the queue, which makes bus lanes worth building.

With lines, people without a car also go about 5 to 10% farther in the three largest towns, so
their mean trip is no shorter there: 795 seconds against 803, 820 against 797 and 794 against 785.

**Far fewer owners ride**, for the same reason. In a jam they go by bike or on foot instead.

**Bike lanes get owners out of the car.** With lanes on every street, 38%, 42% and 41% of their trips
in the three busy towns are by bike, against 23%, 28% and 27% without. With no limit on the ride
lanes added only 3 to 7 points in the two larger ones.

Rejected: the traffic flow that pollution saves as the forecast. It follows the cars three clock
hours behind, so at 7:00 it is near its lowest of the day and it peaks at 11:30, after the rush.
Also rejected: a fixed factor on the rush for buses. It did worse than looking ahead.

The rush is one figure for the whole town, and only the one to work: nobody foresees a jam at
another time of day, or that one road is worse than the rest.

`traffic_bench` has no residents and is unchanged (within 0.05% of instructions, default and
`--scale la`). A day in a whole town takes 27% more instructions than `main` in the busy one of
13,000 and 17% more in the jammed one. A second reviewer measured
9% and 16% on other days and towns of those sizes. In the jammed town more than half of it is people on foot and at crossings.
In the busy one it is reckoning how to go; asking about the rush was 8 to 9% of the day in both. People are now
asked only while someone leaves for work in the next six hours, which saves 1 to 2%. Keeping each
driver's answer until they move, change jobs or the roads change would save 2 to 3% more, if it is ever needed.
Early riders in the jammed town still take 1.4 times what they reckoned, about 20 people a day.
