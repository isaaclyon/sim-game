# 0093. Cars stop at the door on side lanes

- Status: Accepted; implemented
- Date: 2026-12-23
- Extends: [0092](0092-dividers-part-lanes-into-groups.md), as milestone 3 of the [road builder spec](../ROAD-SPEC.md)
- Supersedes in part: [0021](0021-citizens-households-and-trips.md) (every drive runs from junction to junction)

## Context

Cars leave the road at a junction, so a lane for the shops beside it had nothing to do. Dividers now keep a kerb lane apart.

## Decision

- **A side lane is a kerb group with one track for cars**, by the groups of ADR 0092. Nothing marks it and nothing is saved.
- **A car bound for a building beside one ends its route on that lane, at the door**: it stands three seconds and leaves the road.
  It stops the way a bus does (`Agents::halt`). The position is kept in `walk_end`, which cars did not use, so the save
  layout stays. A road that loses its side lanes sends its cars on to the junction.
- **A car that sets off there joins the lane at its door** when nobody behind has to brake hard. After eight seconds the next
  driver who can stop lets it in.
- **The search runs between the far ends of the two doors' lanes**, counts the turns at both, and does not leave a side lane to the
  left or round. Where only one other road meets it, the side lane goes on into that one whichever way it bends. If the search
  finds no way, the trip starts or ends at the junction, as on other roads.
- **Drivers going straight on use the main tracks**, and the side lane only once they have waited ten seconds for room.
- **A driver held twenty seconds because the side lane is full parks at the junction.** Nobody is stranded.
- Side lanes run at a street's speed, and the lots beside one get 60% of the road's noise.

## Consequences

- A road with one lane each side of a barrier, going the same way, now has one lane to drive through on. In a town built
  only of these with far too much traffic, a day saw 25 cars given up and 15,700 trips, against 11,700 on plain streets.
- Towns without side lanes behave as before, to the last bit of the state hash.
- Cars and buses can stand anywhere on a lane, which paid parking or deliveries could use later.

## Alternatives considered

- **Stops at the door on every road.** They would block the only lane of a street, and change every town.
- **Lane changes from the main lanes beside the door.** ADR 0089 leaves out lane changes between junctions.
