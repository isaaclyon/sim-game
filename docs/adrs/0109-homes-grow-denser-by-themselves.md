# 0109. Homes grow denser by themselves

- Status: Accepted; implemented. Its pace, its measure of a place and the same for work are in [0110](0110-work-grows-with-the-town-and-builders-take-time.md)
- Date: 2026-12-31
- Supersedes in part: [0014](0014-zone-grid.md) (density is painted), [0076](0076-townhouses.md) (townhouses have a brush),
  [0023](0023-gradual-closure-of-rezoned-buildings.md) (any change of zone closes a building)
- Extends: [0025](0025-rci-demand-gates-growth.md), [0037](0037-pollution-and-land-value.md), [0108](0108-a-quarter-is-laid-out-by-one-seeded-command.md)

## Context

The player painted houses, townhouses or apartments, so a town was as dense as its paint. A block of apartments could
stand in a field the moment the town had 1,500 people. Real towns grow denser where many people want to live, one lot
at a time, and nobody can order it.

## Decision

- **Two zones for homes.** `ResidentialLow` is houses for good. `Homes` = 13 (`homes` in command logs) says homes of any
  size may stand there, never which. It is there from the start, in a village too. **Nothing lets a player force density.**
  They push it with jobs, shops, buses and land value, and hold it back by zoning for houses.
- **Two sizes of building between houses and apartments**: `Plex` = 14, two to four homes in one house, and `WalkUp` = 15,
  flats on three or four floors. A building's zone is what it is, a lot's zone is what may be there. 14 and 15 are never painted.
- **A place carries a size** by its `lot_pressure`: jobs in reach by road (shops count double), land value, and a bus stop
  close by. Roads, since distance over the ground would put a far river bank next to downtown.
- **The town decides when.** A home gives way only if the town has been short of homes for a while, its place carries the
  next size, it has stood for a while, there is water and power, and its people have somewhere in town to go. They move
  at once, to the nearest free home large enough. In a town without one for each of them, one house at a time may send its people away, or a full town
  could never grow. A few lots change at a time, more in a larger town.
- **One size at a time**, house, plex, then a row or a walk-up, then apartments. Empty land goes straight to what its
  place carries. About four stretches of street in ten turn to rows; those lots are cut into one per house. A row stays.
- **Some demand only houses answer.** A quarter of people want a house of their own. Those without one hold out, up to 6%
  of the town's people, and nothing denser counts that part of the demand.
- **Homes that stood before stay** when land is zoned for houses or for homes of any size. So painting houses protects a street.
- **Quarters zone `Homes`** where they zoned townhouses or apartments.
- **Save version 39** adds `Density` after the rest. Version 38 opens: its land for townhouses and apartments, in its undo steps too, becomes
  `Homes`, and what stands stays. Zones 2 and 11 still work in command logs and generated test towns.

## Consequences

- The player can no longer order a block of apartments. The card of a home says what it could become and what it waits
  for, and the Density view shows what each place carries.
- In a test town of 90 blocks (`examples/density_town.rs`, two seeds), homes near the shops became apartments and rows, and
  the edge stayed houses, without any paint asking for it.
- With more work than homes a town grows far quicker than before: 2,100 to 11,500 people in about three days there.
- What a place carries follows the jobs in reach, so as a town grows most of its middle could carry apartments. Demand is
  then what holds them back.
- Lots are not merged, so how large a building gets is still set by how the land was first cut.
