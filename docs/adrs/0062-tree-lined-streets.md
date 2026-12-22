# 0062. Tree-lined streets are a road class

- Status: Accepted; implemented
- Date: 2026-12-21
- Extends: [0017](0017-road-classes-and-main-road-routing.md) and
  [0060](0060-land-value-starts-halfway-and-sets-taxes.md)

## Context

Players choose between a street and a main road, and neither choice shapes what grows beside it.
More road types are planned: tree-lined streets, then four-lane main roads, then one-way streets.
This is the first, and it has to fit the land value ceiling of ADR 0060, whose amenities already
add up to full value.

## Decision

- **A fourth class**, `RoadClass::TreeLined` (3), `treelined` in command logs. It is a street in
  every way traffic can tell: speed, right of way, lanes, width and kerb.
- **Quieter:** its traffic makes half the noise. Air pollution is unchanged, since the cars are
  the same.
- **Worth more:** every lot facing it, built on or not, gains 5% of full land value. A pollution
  cell gains it once however many such lots it holds.
- **The bonus competes for the ADR 0060 ceiling.** The other amenities keep their weights, so
  existing towns keep their land value and taxes. A home with everything else nearby gains
  nothing more from trees.
- **Price:** $16 a metre and $0.16 an hour, against a street's $10 and $0.10, halved in a village.
  Villages can build it.
- A home's `SITE_TREES` bit (128) says its street has trees. This is the last bit of that byte.

## Consequences

- The save layout is unchanged, so older saves load and the save version stays 14. A build from
  before this change refuses a city with a tree-lined street in it.
- Streets and tree-lined streets are different classes, so two that meet in a line do not join
  (ADR 0040).
- Trees along these streets are drawn wherever the road runs. As with other scenery
  (ADR 0027), the sim knows only the class.
- The next cause of land value the inspector should name needs a wider `site` field.
