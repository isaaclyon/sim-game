# 0118. Trains cross the map, and their station is a second way in

- Status: Accepted; implemented
- Date: 2027-01-01
- Extends: [0085](0085-roads-keep-off-placed-pieces.md), [0104](0104-everyone-moves-in-by-a-road-from-outside.md),
  [0106](0106-the-highway-brings-workers-and-goods.md), [0112](0112-shops-gather-where-people-pass.md),
  [0113](0113-a-map-has-a-past.md), [0114](0114-agriculture.md)

## Context

Every town began at the same place, on the road from outside. The owner wants railways that shape where a town grows and
what divides it, and regional trains before a metro. The first step is a railway that is there before the town.

## Decision

- **The state's line.** The sim lays one double track from edge to edge, `Rail` in `crates/sim/src/rail/`, with one
  country station, 900 to 1,900 m from the suggested first street. Nobody in town can move it, pay for it or
  remove it. It is laid once from the seed and **saved as it lies**, like the past, so later changes to how it is laid leave
  saved towns alone. Land too rough or too wet for one gets none.
- **The station is a way in.** Once a street leads to its door, homes and workplaces within 600 m that can be reached on
  foot get newcomers and commuters from the trains. A town can start there with no road to the highway. Where both ways
  reach a home, people wait for a train only if one is nearly in: waiting for every train made such towns grow slower.
- **The station counts as a stop** in how busy a lot is (ADR 0112), which draws shops to it.
- **The line is an obstacle.** A road may cross it, fairly square, clear of the platforms and with no junction close by.
  It may not run along it. Every road keeps as far off as a main road must, so that it can be widened later.
  Lots, placed pieces and fields keep off.
- **Level crossings have barriers**, which hold cars, bikes and people on foot while a train goes by. They cost nothing.
- **Trains keep to a timetable**, one every 300 seconds (90 minutes on the clock) and fewer at night. Until a street
  leads to the station four times as many run, so that the first people of a new town are soon there. The tick from which
  they thin out is saved (version 48), late enough that no train on its way in vanishes. Where each is follows from the clock, so none
  is saved. Crossings and the station's door follow from the land and the roads. After that the timetable does not react to the town.
- People from a train are walkers without a citizen until they arrive, as the drivers from outside are.
- Only maps with the road from outside have a railway. Older saves go on without one.

## Consequences

- On three maps with the same streets and zones, 12 or 13 of 25 shops stood within 160 m of the station. With the station
  switched off it was 9 or 10. The towns grew to the same size.
- Command logs on a map with `outside` have new hashes, and change again whenever laying does.
- Roads and tracks are on one level. Bridges over and under the line need roads with heights of their own, which ADR 0100
  rules out.
- Residents do not take the train, and no goods come by it. Player-run trains, own track and freight are later steps
  in the [roadmap](../ROADMAP.md), each with its own ADR if it changes this one.
