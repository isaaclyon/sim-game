# 0078. Bus lines can pass through a road without stopping

- Status: Accepted; implemented
- Date: 2026-12-22
- Amends: [0069](0069-bus-lines-of-roadside-stops.md)
- Extends: [0033](0033-single-city-state-saves.md), [0034](0034-command-log-replay-tests.md)
  and [0051](0051-road-edit-history-revised.md)

## Context

A player could choose where passengers wait but could not send buses down a particular street
without paying for an extra stop. Even then they had to call at it on the return journey.

## Decision

- `PlaceVia { line, x, y }` (`via x y line` in logs) appends a free pass-through point to an
  existing line. It shares the stops' order and ID space, but has no sign, passengers or dwell.
  A line still needs two actual stops before buses run. Up to 64 vias in addition to 32 stops;
  place vias at least 6 m from other points so they can be picked separately.
- A line with vias visits its points once in order, then closes directly to the first stop.
  Without vias, keep 0069's out-and-back service. Every edit already includes the return leg;
  finishing just puts the line down. Refuse an addition if buses cannot get round.
- Use the same legal lane search and starting direction choice as 0069, including the quicker
  pace on bus lanes. The kerb sign faces the street; either legal direction can serve it.
  Join the legs at each via into a single drive. A jam detour must rejoin before a via road.
- A via stays on the centreline through road splits. Lose it with its road, when that road
  closes to buses, or with the last stop. If changes elsewhere disconnect the route, try the
  stops alone until the route opens again. Bulldozing a diamond removes just that point.
  Undo records its line, position in order and coordinates, not a road ID.
- Save version 22 appends a via flag per stop slot. Versions 12–21 load with all flags false.
  Only vias add to the hash. Routes, including the cursor preview, remain derived.

## Consequences

Old lines retain their service and their running costs. Adding the first via or removing the
last can change the return journey for every passenger. The preview therefore shows the whole
proposed round, with the leg to the cursor picked out and a thinner return.
