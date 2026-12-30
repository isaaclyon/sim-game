# 0104. Everyone moves in by a road from outside

- Status: Accepted; implemented
- Date: 2026-12-30
- Amends: [0021](0021-citizens-households-and-trips.md) (people appeared in vacant homes)

## Context

A town stood alone on its map and people appeared in their homes. The owner asked for a road that crosses near the outside of the
map or comes into it, "that all citizens move in from". They chose that homes stay empty until linked to it, that arrivals are real
cars, that people leave by it, and that some traffic only passes through. Older towns need not open.

## Decision

- **The map brings the road**, from its seed (`crates/sim/src/outside/`). A cheapest path over a grid weighs slope, water and nearness
  to a shore. It either crosses the map or comes in and ends some 400 m from the middle; land that allows only one kind gets
  that one. Ground over 6% costs so much that the road goes round it, and it stays near level ground for a first town. It uses only adds, multiplies, divides and square roots, so native and WASM builds agree. It reads the finished land and
  does not mind how that was made.
- **A class of its own**, `RoadClass::Outside`, four lanes and paved from the start. Players join streets to it. They cannot remove
  or change it, it costs nothing to keep, and no lot faces it.
- **Cars come and go 700 m past the map's edge.** The road is drawn on to 1,344 m and fades,
  in woods that the page plants round each end, so that nobody sees it stop.
- **A family on its way is a car and a home kept for it.** They become residents at the door, so a failed drive loses nobody. A
  car whose way is cut or jammed tries again from the next junction three times, then is gone and the home asks for another
  family. If the home is gone they turn round and leave.
- **Pace.** One family every 1.5 seconds per end of the road, and at most 24 on the way plus one per 20 residents.
- **The first 150 residents come out of the traffic.** From the edge a new player would wait minutes for anybody, and nobody
  may appear on the open road. So a town starts with cars already along the road, and a car on its way past turns in as the first
  family for a home. Where the road ends in town, people come to look, turn at its end and drive back.
  Homes wait 45 seconds for such a car. After that families set out from the edge as well, until every home has one coming: a
  home may be too far off, or on no passing car's way. So any home with a way in fills, though one 4 km down a street
  waits ten minutes.
- **Edits under traffic.** Every street joined to the road splits it, and elsewhere a split takes the cars off a road. Cars on
  this one stay where they are and find their way again. One that cannot reach town any more drives on past it.
- **A home without a road** fills if people can walk to it from a place cars reach within 400 m. Otherwise it stays
  empty and a sign says so. Grown children who find a home in town need no road.
- **Leaving.** A household that leaves is no longer resident at once, and a car drives out for it. With no way out, or 60 such cars
  under way, it goes unseen.
- **Through traffic** runs only between two ends of the road, every 12 to 14 seconds by day and 70 at night, on its own lanes and
  never through town. A road that ends in town has none.
  The road is busier while the town is young.
- **Opt in.** `World::with_outside_road` adds it: the game does, tests and benchmarks do not and keep the old rule.
  A command log asks with `outside` on its map line.
- **The road and its cars are saved.** The save version is 37 and all others are refused. So is a save whose road from
  outside is not one line from its gates, since cars follow it to its end.

## Consequences

- The first street must meet the highway. The guide marks one that does, and the view opens there.
- Over 24 seeds of every map kind, hills and coasts have a few metres over 8%, 11% at worst. Only the highest and wettest slider
  settings pass 12%, on 13 of 48 maps, for about a hundred metres each and 20% at worst.
- The first family moves in about 50 seconds after the first houses are zoned at normal speed, 72 at most over 72 maps, whether the
  road is 400 m from the middle or 1,200. The street suggested to them is the nearest that needs no bridge.
- Laying the road takes 0.3 to 0.6 seconds on flat land and coasts and 0.1 to 0.15 on hills. A whole start, land included, takes
  0.3 to 0.6 seconds, 0.9 on a hilly coast and 1.1 on hills (WASM in Node, mean of four seeds). The New town page shows the road once the
  full picture is made; a rough one would show it in the wrong place.
- Bus stops and crosswalks are refused on the stretch past the map.
- Commuters and freight can use the same ends of the road later.
