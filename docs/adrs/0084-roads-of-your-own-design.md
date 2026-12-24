# 0084. A player's road is a list of lanes the city keeps, and the road names it by number

- Status: Accepted; implemented; its limits on lanes and width are superseded by
  [0091](0091-avenues-and-junctions-that-fit.md)
- Date: 2026-12-22
- Extends: [0017](0017-road-classes-and-main-road-routing.md), [0048](0048-draw-over-roads-to-change-class.md),
  [0064](0064-four-lane-main-roads.md), [0066](0066-one-way-streets.md),
  [0070](0070-bikes-and-bike-lanes.md), [0077](0077-bus-lanes-are-a-main-road.md) and
  [0079](0079-wider-roads.md)

## Context

Every kind of road was a class written into the game. The owner wants players to put roads together
themselves: uneven lanes, a bus lane one way, trees or a barrier between the directions.

## Decision

- **A layout is a list of strips from the left pavement to the right one**, each a kind (car, bus, bike,
  trees, median, barrier), a direction and a width, plus whether it is a street or a main road. The city keeps its
  layouts in order and never changes or drops one. Editing a design makes another, so built roads stay as they are.
- **`RoadClass::Custom` holds a layout's number and which way the road runs.** What driving, lots, money and noise
  need is worked out from the strips once and travels in the class, so nothing reads strips while cars move.
- **The nine presets stay what they were**: same code paths, prices and replays. Designs may start from a preset's lanes.
- **At most two lanes for cars and buses each way, 12 m between the pavements.** Up to 8 m it takes a street's
  ground, above that a main road's (ADR 0079). Bus lanes stand outside the cars' lane and bike lanes outside
  both, as buses stop and riders turn off at the kerb.
- **Medians and barriers are only for looks**, and the screen says so. Trees halve noise and raise land value as
  on a tree-lined street: a row on its own does half of that.
- **Price is the sum of the strips**: $5 a car lane, $7.50 a bus lane, $2 a bike lane, $3 a row of trees, $1 a median or
  barrier, $5 for a main road, $2 for one-way signs. This gives the presets' own prices. Upkeep is a hundredth of it.
- **The way a road is drawn decides its sides.** Giving an uneven road the design it has turns it round, as with
  one-way streets. The preview shows the lanes.
- **Designs belong to the city**: town era, 200 at most, saved at the end of the save (version 24). `DefineRoad`
  (`design` in command logs) adds one; roads then ask for `design0`, `design1`. Names, and whether a design is on the road
  board, are saved but never hashed, like the town's name. A city without designs hashes as before.

## Amendment: bike lanes anywhere, and sidewalks (ADR 0089)

A bike lane may now stand inside the cars' lanes, and a layout may name its own sidewalks as its first and last
strips. A layout without them is the road it always was. Each half metre of sidewalk beyond 2 m costs $1.25 a metre of road.

## Consequences

Snapshots carry a design as class 16 + 2 × number, plus 1 if turned round, so every reader of `class` has to look it
up. An unused design stays in the save, about 3 bytes a strip. Turn lanes stay automatic: with one lane for cars, everyone waits behind
whoever turns.

## Rejected

- **Widths and lanes on every road.** Each road would carry its own list, and nothing would say which are the same.
- **Turning the presets into layouts.** Tidier, but every rule tuned for them would have to be proven again.
- **Updating built roads when a design changes.** It could demolish buildings all over town. To come as a paid tool.
