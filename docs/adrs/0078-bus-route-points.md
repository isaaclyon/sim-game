# 0078. New bus lines loop and can pass through a road without stopping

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
- The tool starts each line with `StartLoop` (`stop x y line loop`). Buses call once at each
  stop in order, then drive straight back to the first stop by the quickest legal route.
  Every edit includes that closing leg; finishing just puts the line down. Refuse additions
  that leave no way round. `PlaceStop` (`stop x y line`) extends either kind without changing
  it, or starts 0069's out-and-back service for old logs. Any line with a via runs as a loop.
- Use 0069's legal lane search and bus lane speeds. For a loop, keep the best time reaching
  each direction at every point, for each starting direction. Pick the cheapest round that
  returns to the starting lane. Picking a direction greedily can get buses stuck down a
  one-way street. The kerb sign faces the street; either legal direction can serve it.
  Join the legs at each via into a single drive. A jam detour must rejoin before a via road.
- A via stays on the centreline through road splits. Lose it with its road, when that road
  closes to buses, or with the last stop. If changes elsewhere disconnect the route, try the
  stops alone as a loop until the route opens again. Bulldozing a diamond removes just that point.
  Undo records its line, position in order and coordinates, not a road ID.
- Save version 22 appends a via flag per stop slot and a loop flag per line slot. Versions
  12–21 load with all flags false. Only true flags add to the hash. A loop stop has its own
  history record so undo restores its mode even after reusing a line number. Routes,
  including the cursor preview, remain derived.

## Consequences

A new line serves stops in one direction only. A passenger going back one stop may ride almost
all the way round. Passenger estimates and bus spacing use the same sequence of calls and
travel times as the service, not the old return calls. Older lines retain out-and-back service
even when extended; adding a via switches to a loop until the last via goes. The preview shows
the whole proposed round, with the leg to the cursor picked out and a thinner return.
