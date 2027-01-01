# 0112. Shops gather where people pass

- Status: Accepted; implemented
- Date: 2027-01-01
- Extends: [0109](0109-homes-grow-denser-by-themselves.md), [0110](0110-work-grows-with-the-town-and-builders-take-time.md)
- See also: [0111](0111-mixed-use-is-something-land-allows.md), homes and shops in one building

## Context

Shops went up on whichever free lot came first, and on land for homes never. Stores stood where jobs were in reach by road. So the
middle of a town was where the player painted it, and the streets people used made no difference. The owner wants to shape the
middle by shaping how people move.

## Decision

- **Count who passes.** Each road counts the people who come onto it on foot or by bike, and the cars and buses. The counts fade with a
  time constant of a day. A road drawn on from another, or split off it, starts as busy as that one.
- **One score per lot, 0 to 1** (`World::footfall`): passers-by 0.45, homes within a short way by road 0.25, a corner 0.20 (0.14 where three streets
  meet), a bus stop within 120 m 0.10. A driver counts as a quarter of a walker. On a corner, half of the busiest street across counts too.
  Passers-by are measured against the town's busiest street, and squared, so that a few streets stand out.
- **Shops hold out for busy lots.** A lot for shops waits for more demand the further it is behind the busiest one that is free, up to 12% of
  the town's people. It is patience, not a refusal: shops still fill quiet land when the town lacks enough of them. Small-shop land does this too.
- **Corner shops open on land for homes of any size** (`Homes`) from a score of 0.60, or as low as 0.40 the more shops the town lacks. They open on free lots, or
  in place of a house or two to four homes once the families have somewhere to go. Land kept for houses never gets them.
- **Under 0.35 one makes way for a home again**, at night, if the town lacks homes and not shops.
- **Stores follow people too**: the score moves the pressure on a place for shops by up to 0.20 either way before it is held against the threshold of ADR 0110. Only
  `Shops` land carries stores, so density follows only where the player allows it.
- **A Busy places view** shows the score, and a shop's card says how many pass in a day and whether it is on a corner or by a stop.
- **Save version 41** adds `Bustle` after `Pace`. Versions 38 to 40 open and start counting from nothing.

## Consequences

Measured with `examples/density_town.rs`, a grid of 90 blocks:

- With `--no-shops`, where nobody zones a shop, 80 to 90 opened among homes in five days on each of two seeds, nearly all on corners, and none at the edge of town.
- **Where people must go matters most.** With one street joining the two halves of town (`--through 1` or `8`), the middle of the shops moved 3.6 blocks along with it.
- **The class of a road matters little in a full grid.** Moving the main road six streets over moved them by half a block, as people on foot take any street.
  Counting drivers double changed that by a fifth of a block, so it stayed at a quarter.
- With shops zoned, 2,100 people became 7,600 in eight days on seed 1, against 6,900 before, with 99 stores against 93. One run each, so not proof of faster growth.
- Painting `Homes` over small shops leaves them standing while they are busy.
- `density_town` took 0.028 ms a tick at its end against 0.020 before, one run each on a busy machine.
- Replays with land for shops reach other towns than before, so their expected outcomes were renewed.
