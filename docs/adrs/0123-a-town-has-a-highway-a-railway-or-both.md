# 0123. A town has a highway, a railway or both

- Status: Accepted; implemented
- Date: 2027-01-01
- Amends: [0104](0104-everyone-moves-in-by-a-road-from-outside.md), [0118](0118-trains-cross-the-map.md)

## Context

Every new map came with the road from outside, and with a railway where one fits. The owner wants to choose one or both
on the New town page. The sim took the road for granted: without one, people simply appeared in their homes.

## Decision

- **Chosen with the map**, as `Connections` in `world/outside/start.rs`: both (the default), highway or railway. There is no
  town with neither, so switching off the last one on the page switches the other on.
- **A railway lies in the same place** with a highway or without. The highway is still planned, then left out.
- **Without a highway everyone comes by train.** The suggested first street starts at the station's door, and farms and old lanes
  lie round it. Homes and workplaces within 600 m fill on foot, as before. Families whose home is farther off drive
  there from the nearest station with a way by road. Without that, only a strip along the line could ever fill.
- **Trains come often until such a town has 150 residents**, not only until a street reaches the station, as no cars bring
  the first families.
- **Goods need the highway.** A town without one has no trucks, and its shops and industry neither ask for goods nor lose
  tax for want of them, as in towns from before ADR 0106. Goods by rail stay a later step.
- **Land without room for a railway gets the highway**, whatever was asked, and the page says so.
- **Nothing new is saved.** The road's ends and the line in a save already say which ways in a town has. Command logs
  write `highway` or `railway` after `outside`; older logs read the same.

## Consequences

- With both, a town starts exactly as before.
- Over eight seeds of each map kind at the game's size, a railway always fits but on peninsulas, where it never does, and on
  three of eight hilly coasts.
- Commuters reach only workplaces within a walk of a station, so industry far from one relies on residents.
- People who leave a town without a highway go unseen.
