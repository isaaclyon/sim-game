# 0070. People ride bikes, farther where the streets are calm

- Status: Accepted; implemented; amended by [0072](0072-people-go-the-quickest-way.md): a quicker bus
  wins over the bike, and the bike over a slower car
- Date: 2026-12-22
- Extends: [0026](0026-walking-trips-and-household-cars.md) and
  [0033](0033-single-city-state-saves.md)

## Context

A trip is on foot if it is short, and by car or bus if not. Between the two lies a distance people
commonly ride. Bikes should give the player another way to take cars off a jammed road, by what
they build, without a cycling policy or a second network to draw.

## Decision

- **A rider is a walker who goes faster.** Same agent state, same free movement past each other,
  along the edge of the asphalt, 4 to 5.3 m/s. Riders stop at red lights, one behind another. They
  and cars do not see each other, as with walkers. They never slow a car.
- **Roads differ in how long they feel**: a metre feels like 1 with bike lanes, 1.5 on an alley,
  tree-lined or pedestrian street, 2 on an ordinary or one-way street and 4 on a main road. Riders
  take the way that feels shortest, in either direction on any road.
- **Six adults in ten would ride**, each up to their own limit in felt metres: 500 to 3,000 for
  someone with a car, 1,500 to 7,500 without. Both are drawn from the seed and the citizen's ID, so
  they are not saved. Setting out from home for somewhere too far to walk, they ride if the way
  there feels short enough. Otherwise car and bus are weighed as before.
- **People without a car look for work and shops within a ride too**, by straight-line distance as
  over ordinary streets. With no bus either, they ride there whatever the way feels like.
- **The bike stays with its rider until home**, like the car. Riders do not take buses.
- **One more road class, `BikeLanes` = 7** (`bikelanes` in command logs): a street with a lane
  along each side. $14 a metre, $0.14 an hour, as wide as a street, town era. Cars keep closer to
  the middle on it. People ride from the village era on.
- **Saves are version 19**, with the list of who is out by bike at the end. Older saves have none.
  `tests/save/v18.city`, saved by the build before this, keeps that honest.

## Amendment: bike lanes inside the road (ADR 0089)

In a road of the player's own design the bike lane can have car lanes outside it. At junctions such riders and
turning cars do see each other, and one waits for the other. Along the road, and wherever riders keep to the kerb, nothing changes.

## Consequences

In a test town with work 600 to 700 m away, bike lanes everywhere give clearly more trips to work
by bike than ordinary streets do, and main roads fewer. One street of them helps the people whose
way it is on.

Every saved session with commuters plays out differently from before, because some of them ride.

On slow pedestrian streets riders go at little more than walking pace. Children do not ride, main
roads have no bike lanes, and nobody parks a bike at a bus stop.
