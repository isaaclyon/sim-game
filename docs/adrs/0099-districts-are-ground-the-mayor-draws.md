# 0099. Districts are ground the mayor draws

- Status: Accepted; implemented
- Date: 2026-12-27
- Extends: [0083](0083-zoning-follows-lots.md), [0098](0098-the-council-decides-policy-in-sessions.md)

## Context

Some policies belong to a part of town ([spec](../POLICY-SPEC.md)). Blocks and roads come and go as the player builds, so a
district kept as a list of either would lose pieces with every edit. Calm streets are the first rule for one.

## Decision

- **A district is a set of zone cells**, one byte per cell, 0 = none. The player draws it by whole blocks, by click or drag,
  with the same picking as zoning. A drag adds to the district it starts in, or makes a new one. Nothing is taken from another
  district. At most twelve, each with a name derived from the seed.
- **A road is inside a district** if the district lies on both its sides along more than half of it. Streets on the edge are
  outside, so whoever a rule sends away has a way round. This is worked out from the cells and never saved.
- **Decisions** use `Command::EnactIn { district, policy, level }`: the same session, count and term as the town's.
  `DistrictPolicy` is append-only. While a decision for a district holds, its borders cannot change. A district without ground
  is gone, and its number may be used again, so the page sends the `districtsVersion` it saw with a decision. Ground whose block
  is gone, as after a road round it was bulldozed, stays in the district and is erased piece by piece. Undo does not touch districts.
- **Calm streets** set 30 km/h on every street inside but main roads. Routes, trip times, buses and fire trucks follow from the
  lower speed. Right of way at junctions stays with the road's class. A car at 30 makes 0.6 of the noise of one at 50; without
  that, slower cars would raise noise, as they stay longer.
- Save version 34 appends the districts after the council.

## Consequences

- A new rule for a district adds a `DistrictPolicy` entry and a field in `Rules`, and so a save version.
- Two rules that need different borders need two districts, which cannot overlap.
- Between decisions a calm district can be enlarged without a new one. If that gets abused, enlarging can cost a decision.
- A single block has no street inside, so its rule does nothing; the card says so.
