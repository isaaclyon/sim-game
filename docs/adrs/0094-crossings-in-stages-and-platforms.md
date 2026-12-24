# 0094. Crossings in stages, and bus stops inside the road

- Status: Accepted; implemented
- Date: 2026-12-23
- Extends: [0092](0092-dividers-part-lanes-into-groups.md), as milestone 4 of the [road builder spec](../ROAD-SPEC.md)
- Supersedes in part: [0026](0026-walking-trips-and-household-cars.md) (people cross any road wherever they need to), [0069](0069-bus-lines-of-roadside-stops.md)
  (stops stand at the kerb) and [0088](0088-push-button-crosswalks.md) (a crosswalk is one stage)

## Context

People walked through barriers, and crossed an avenue in one go, so a wide road needed one long red. A bus lane in the middle of
the road was out of reach, though that is where buses get past a queue.

## Decision

- **A median or platform at least 1.2 m wide parts a road into stages** (`Layout::way_over`). It follows from the strips. A stage is
  the tracks between two places to stand, both ways. Trees, barriers and narrower medians make one longer stage.
- **People who walk on a road with something between its lanes have a side** (`strolls`). They change sides at a junction or a
  crosswalk, one stage at a time, and wait on the island between. On roads without, they walk as before, so towns of only
  those stay the same to the last bit of the state hash.
- **Junction arms and crosswalks have a light for each stage.** Cars turning over an arm wait only for people on the stage they cross.
- **`Platform` is a strip of 2 to 4 m, on the right of the innermost lane, which must be for buses.** The bus lane is
  a group of its own by ADR 0092.
- **A stop remembers whether it is on the platform**, by which edge the click was nearer. Buses reach it only on the lane beside it.
  A bus that turns over the lanes beside its own does so on a green of its own.
- **A stop on a platform needs a crossing within 100 m** along the road, or it is refused. The preview shows the way there on foot.
- **A platform holds 32 people for each metre of its width.** Those who find no room wait at the crossing.
- **Save version 30** adds which stops are on platforms, walks with sides, and the crosswalks' further lights. Older cities get none,
  and their crosswalks' further lights start afresh.

## Consequences

- In older cities, people no longer walk through the barriers and medians of the roads that have them.
- Lines already built keep their kerb stops. A line may use both kinds.
- Someone crossing a road with islands takes longer but holds up fewer cars.
- In a test town a line down a busway made 120 calls against 104 at the kerb of the same road, and over a quarter more with one
  street jammed from end to end. In an empty town they are even.

## Alternatives considered

- **Sides for every walk.** It would change every town and cost each walker a search, for streets people cross freely anyway.
- **A stop as a building in the road.** A strip bends, splits and upgrades with the road, and its width decides who fits.
