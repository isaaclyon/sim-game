# 0110. Work grows with the town, and builders take time

- Status: Accepted; implemented
- Date: 2027-01-01
- Supersedes in part: [0014](0014-zone-grid.md) (density of shops and industry is painted), [0075](0075-offices-and-stores.md) (offices are
  three to seven floors wherever they stand)
- Extends: [0109](0109-homes-grow-denser-by-themselves.md)

## Context

After ADR 0109 homes grew with the town, while stores, factories and office towers still stood wherever they were
painted. Two things were also off with homes. A test town went from about 4,400 to 11,200 people in under three days. And since a place
was measured against a fixed number of jobs, all of a large town's middle came to carry apartments.

## Decision

- **`Shops` = 16 and `Industry` = 17** replace the brushes for stores and heavy industry. `CommercialLow` and `IndustrialLow` stay, and
  mean small shops and workshops for good. Offices keep their one zone.
- **Stores want the middle**: small shops give way once their `lot_pressure` passes a threshold.
- **Factories want room and distance**: a lot of 1,100 m² or more, and a place that is *not* central.
- **Offices are as tall as their place**: two or three floors at the edge, six or seven in the middle. One gives way only to
  one at least two floors taller.
- **Each has a shortage of its own**, kept as that of homes is, so a lack of shops never builds factories. All need the town
  era, water and power, as before.
- **Workplaces give way at night**, from 21:00 to 5:00, when few are in. Their staff look for other work.
- **Builders add a limited amount of room in a day**: 35% of the town's people, at least 120, once for homes and once for work. Only
  what is larger than a house, small shop or workshop uses them up. At most a day and a half is owed, so one tower does not stop a town for long.
- **A place is measured against the town's best**: jobs in reach count half once they match 2,500 plus half of what the best connected corner
  has. So a town keeps an edge as its middle grows.
- **Save version 40** adds `Pace` after `Density`. Versions 38 and 39 open: land for stores and heavy industry becomes `Shops` and
  `Industry`, undo steps too, and what stands stays. Zones 4 and 6 still work in command logs and generated test towns.

## Consequences

- Nobody can order a store, a factory or an office tower. The card of each building says what it could become and what holds it back.
- In the test town of 90 blocks (`examples/density_town.rs`, seed 1) about 2,100 people became 8,500 in eight days. Before, 2,100 became 11,500 in three.
  Stores took the middle, factories the far side, and houses stayed at the edge.
- Most industry lots in that town were too small for a factory. Lots are still not merged, so long blocks with deep lots make factories likelier.
- Flats over shops stay a brush of their own, until [0111](0111-mixed-use-is-something-land-allows.md).
- `traffic_bench`, against the build before ADR 0109: 0.95 ms a tick before and 0.96 after at the default size (three runs each, p99 1.83 and
  2.08), and 10.1 before and 10.6 after with `--scale la` (one run each, so a few percent may be noise). Its towns do not grow. In the growing
  test town all of the sim took about 0.03 ms a tick.
