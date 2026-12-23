# 0069. Bus lines are roadside stops, and buses drive in the traffic

- Status: Accepted; routing amended by [0078](0078-bus-route-points.md); how people choose a bus superseded by
  [0072](0072-people-go-the-quickest-way.md)
- Date: 2026-12-22
- Extends: [0026](0026-walking-trips-and-household-cars.md),
  [0051](0051-road-edit-history-revised.md) and
  [0056](0056-taxes-follow-city-quality-and-services-have-budgets.md)

## Context

Everyone who cannot walk drives, or goes without. The town era needs a way to move many people
along one street, and people without a car need a way to jobs far from home.

## Decision

- **A line is an ordered list of stops.** One tool, one command: `PlaceStop { line, x, y }` adds a
  stop to the end of a line, or starts the next one (`stop x y line` in command logs). A stop
  stands on the pavement beside a road, at least 12 m from its ends, and costs $500. Town era.
- **The sim finds the way.** Buses call at every stop in order, then at every stop on the way
  back, by the quickest legal roads. They turn round only where there is no other way on. Routes
  are derived from stops and roads, never saved.
- **Buses are agents in ordinary traffic**, like fire trucks (ADR 0053). They queue, wait at
  lights, and hold up the lane while people get on. There is no depot: a bus starts and ends its
  service at a stop.
- **Buses per line is its budget.** 1 to 6 buses, two to begin with, $90 an hour each, set on the
  line's card with the command service budgets use (`SetUnits` at one of its stops). 40 seats.
- **People choose for themselves, trip by trip.** They compare walking to a stop (350 m at most),
  waiting, riding and walking on against their other way of going. The wait is half the time
  between buses, and one bus more for each busload already bound for that stop. Someone with a car
  accepts up to ten minutes more, an amount of their own, so a better line wins more drivers.
  Someone without one takes a bus wherever they could not walk.
- **Jobs and shops along a line are in reach** of people without a car.
- **Nobody waits for ever.** After 15 minutes at a stop they go another way and stay off buses for
  a day. Time on a bus or waiting counts half toward a long commute (ADR 0058).
- **Edits are gentle.** A new junction at a stop moves the stop along to where buses can stand
  clear of it. Bulldozing a stop or its road shortens the line; people bound for it choose
  again, and riders get off at the next stop. All of it can be undone.

Stops, lines, buses, riders and queues are saved and hashed. A city without lines hashes as before.
Save version 18; version 17 loads with none.

## Amendment, 2026-12-22: buses space themselves out

A late bus finds more people waiting, so it gets later and the one behind catches up. Left alone,
a line's buses ended up running in convoys.

- **A bus that is too close waits.** When it is ready to leave a stop, it compares the gap to the
  bus ahead, in timetable seconds round the loop, with an even share of the round. Under 90% of
  that, and with the bus behind further away than the one ahead, it stays. People who turn up
  get on.
- **The wait is short.** At most 20 seconds at a stop, falling to 10 with a full bus, and 10 when
  a car is close behind it. A bus alone on its line never waits.
- **New buses start in the widest gaps**, at the stop nearest to where they would split them
  evenly.
- **Nothing is added to saves.** Gaps come from where the buses are, and the wait so far from
  when the bus was ready to leave.
- **The card shows what a round really takes**, from the line's latest legs against the
  timetable. The timetable alone was up to 49% too long on quiet streets. These
  timings are not saved and nothing else reads them, so just after loading the card shows the
  timetable. People still choose by the timetable.

Measured on a 1,440 m town with a seven-stop line, days 3 to 6, mean of three seeds. Spread is
the coefficient of variation of the time between buses at a stop; 0 is perfectly even. Trips
are finished car trips.

| Town | Spread | Wait, s | Round trip, s | Car trips |
|---|---|---|---|---|
| Quiet, 3 buses | 1.30 to 0.08 | 173 to 61 | 372 to 367 | 2,530 to 2,498 |
| Quiet, 5 buses | 1.70 to 0.05 | 147 to 31 | 372 to 364 | 2,458 to 2,429 |
| Busy, 4 buses | 0.97 to 0.14 | 92 to 47 | 402 to 410 | 36,783 to 36,803 |
| Busy main road, 5 buses | 1.06 to 0.19 | 80 to 36 | 412 to 426 | 49,801 to 49,684 |
| Queues, 4 buses | 1.08 to 0.20 | 123 to 55 | 443 to 457 | 50,109 to 49,989 |
| Queues, main road, 4 buses | 0.83 to 0.20 | 94 to 54 | 450 to 466 | 72,013 to 71,946 |

In a gridlocked town (rounds of nearly an hour of play) waiting at stops cannot fix the spread:
1.45 to 1.35 over ten seeds, with no clear change in traffic.

## Consequences

Buses are only as fast as the streets they use, so one-way pairs and wide roads help them. A line
through a jam does little until enough drivers have left their cars at home.

There are no transfers: a trip uses one line. Children do not ride. Fares, bus lanes, and an order
of stops that can be edited in the middle wait until someone misses them. Trams and metro can use
the same lines and stops on their own tracks.
