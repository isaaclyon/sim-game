# 0092. Dividers part a road's lanes into groups

- Status: Accepted; implemented
- Date: 2026-12-23
- Extends: [0089](0089-a-road-is-a-cross-section.md), as milestone 2 of the [road builder spec](../ROAD-SPEC.md)
- Supersedes in part: [0084](0084-roads-of-your-own-design.md) (dividers change only how a road looks)

## Context

A design could have a barrier between two lanes going the same way, and cars drove through it. The owner wants dividers obeyed.

## Decision

- **A barrier, median or row of trees between two lanes for cars or buses going the same way parts them.** What lies between them
  is a group: a run of track numbers with no divider inside. It follows from the strips and is not saved. A divider beside
  a bike lane or between the directions parts nothing.
- **A vehicle changes groups only at a junction.** Tracks were already kept between junctions, so a car picks its group as it
  enters the road, by its turn at the far end: right from the group nearest the kerb that cars may use, left and round
  from the innermost, straight on from any. `Junctions::aim` is the one place that decides it. Where two roads with the same
  tracks in the same groups simply meet, the group is kept and the turn looked for past the joint.
- **Cars turn right over a bus lane that is a group of its own**, as nothing else would let them turn right.
- **A car whose group is full ahead takes the other one if it is clear**, leaves by a turn allowed there and goes round to
  its old route. Without this, a town with far too much traffic lost 11 to 23 cars a day to its dividers; with it, none.
- **A car already in the wrong group turns anyway**, as after an edit to the road or its route. Nobody is stranded.
- **Dividers already built start working.** A city saved before this that has such roads says so once when opened.

## Consequences

- Cities whose roads are no wider than a main road and have no such divider behave as before, to the last bit of the state
  hash, but for one thing: a bus about to stop on the next road waits for its kerb track and never takes the inner one.
- On wider roads, divided or not, a queue behind a wide junction ends clear of it (ADR 0091).
- Where two divided roads simply meet, a car whose group is full waits for it, as any car does at such a joint.
- The road designer draws the turns of each group on its lanes; the sim answers them with the price (`Layout::turns`).
- People still step from the sidewalk to a door on either side, past any divider. That ends when walkers get a side
  (milestone 4).
- Turns the player picks per lane (milestone 5) will replace the rule inside a group, not the groups.

## Alternatives considered

- **Changing groups at gaps in the divider.** Needs lane changes between junctions, which ADR 0089 leaves out.
- **Choosing the route with the groups in mind.** Every group can go straight on and every turn has a group, so routes
  need no change.
