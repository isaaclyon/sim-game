# 0104. Everyone moves in by a road from outside

- Status: Accepted; first version implemented
- Date: 2026-12-30
- Amends: [0021](0021-citizens-households-and-trips.md) (people appeared in vacant homes)

## Context

A town stood alone on its map and people appeared in their homes. The owner asked for a road that crosses near the outside of the
map or comes into it, "that all citizens move in from". They chose that homes stay empty until linked to it, that arrivals are real
cars, that people leave by it, and that some traffic only passes through. Older towns need not open.

## Decision

- **The map brings the road**, from its seed (`crates/sim/src/outside/`). A cheapest path over a grid weighs slope, water and nearness
  to a shore. It either crosses the map or comes in and ends some 400 m from the middle; land that allows only one kind gets
  that one. It uses only adds, multiplies, divides and square roots, so native and WASM builds agree. It reads the finished land and
  does not mind how that was made.
- **A class of its own**, `RoadClass::Outside`, four lanes and paved from the start. Players join streets to it. They cannot remove
  or change it, it costs nothing to keep, and no lot faces it.
- **Cars come and go 700 m past the map's edge.** The road is drawn on to 1,344 m and fades.
- **A family on its way is a car and a home kept for it.** They become residents at the door, so a failed drive loses nobody. A
  car whose way is cut or jammed tries again from the next junction three times, then is gone and the home asks for another
  family. If the home is gone they turn round and leave.
- **Pace.** One family every 1.5 seconds per end of the road, and at most 24 on the way plus one per 20 residents. The first 150
  residents set out about 1,200 m away, or a new player would wait minutes for anybody.
- **A home without a road** fills if people can walk to it from a place cars reach within 400 m. Otherwise it stays
  empty and a sign says so. Grown children who find a home in town need no road.
- **Leaving.** A household that leaves is no longer resident at once, and a car drives out for it. With no way out, or 60 such cars
  under way, it goes unseen.
- **Through traffic** runs only between two ends of the road, every 12 to 14 seconds by day and 70 at night, on its own lanes and
  never through town. A road that ends in town has none.
- **Opt in.** `World::with_outside_road` adds it: the game does, tests and benchmarks do not and keep the old rule.
  A command log asks with `outside` on its map line.
- **The road and its cars are saved.** The save version is 37 and all others are refused.

## Consequences

- The first street must meet the highway. The guide marks one that does, and the view opens there.
- On steep maps short stretches pass 8%, 21% at worst in the seeds looked at.
- Laying the road adds up to half a second to starting a town.
- Commuters and freight can use the same ends of the road later.
