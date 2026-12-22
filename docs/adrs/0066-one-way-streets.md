# 0066. One-way streets are a road class with a direction

- Status: Accepted; implemented
- Date: 2026-12-22
- Extends: [0017](0017-road-classes-and-main-road-routing.md),
  [0049](0049-grid-tool.md) and [0064](0064-four-lane-main-roads.md)

## Context

A street that carries too much one way can only become a main road, which is wider, dearer and
noisier. One-way streets are the other usual answer. They are also the first roads where getting
there does not mean getting back, which the sim has assumed everywhere since ADR 0001: a home and
a job are connected if roads join them.

## Decision

- **Two class values, one road type.** `OneWay` (4) runs the way the road is stored and
  `OneWayBack` (5) against it. Commands ask only for `OneWay` (`oneway` in command logs); the sim
  picks the value from how the road is drawn. Nothing else is stored, so the save layout is
  unchanged. A build from before this change refuses a city with one in it.
- **The lane against traffic stays**, closed to cars. Roads keep two lane IDs each, walkers use
  both sides, and turning a street round moves no IDs.
- **Both of a street's lanes go the same way**, using the inner and outer tracks of ADR 0064. It
  is as wide as a street and as fast, and carries twice the cars that way. $12 a metre and
  $0.12 an hour, against a street's $10 and $0.10. Town era.
- **Drawing decides the way.** Drawing along an existing road again, or clicking it with the
  upgrade tool, turns it round for free. Undo turns it back.
- **Grids alternate**, and their outer four streets form a loop, so every corner of a new grid can
  be driven to and from.
- **Cars need a way there and back.** Homes, jobs and shops reached by car must share a component
  in which every node can drive to every other. Reached on foot, sharing a road network is enough,
  as before. School reach is measured on foot and fire cover along the traffic.
- **Cutting buildings off is allowed, with a warning.** The sim counts buildings outside the
  largest such component of their town. The preview says how many the draft would add and
  highlights their roads; afterwards a sign leads to them. People there keep walking.
- **Nobody is stuck with a car.** Someone whose job can no longer be driven to and back from looks
  for another. A driver caught away from home leaves the car and walks. Car owners also walk to
  jobs and shops within their walking reach that no car can get to.
- **Traffic already there** when a street closes to it: cars on the closed side are taken off and
  set out again, like cars on a bulldozed road; cars that meant to use it find another way.

## Consequences

- A town without one-way streets behaves exactly as it did: every older replay kept its hash.
- "Cut off" compares with the largest component, so a town split into two equal halves has one
  half, chosen by node order, reported as cut off.
- One-way previews copy the network and work out components twice, which only the previews of
  this class pay for.
- Fire trucks obey one-way streets.
