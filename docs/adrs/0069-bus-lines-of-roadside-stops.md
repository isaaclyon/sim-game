# 0069. Bus lines are roadside stops, and buses drive in the traffic

- Status: Accepted; implemented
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

## Consequences

Buses are only as fast as the streets they use, so one-way pairs and wide roads help them. A line
through a jam does little until enough drivers have left their cars at home.

There are no transfers: a trip uses one line. Children do not ride. Fares, bus lanes, and an order
of stops that can be edited in the middle wait until someone misses them. Trams and metro can use
the same lines and stops on their own tracks.
