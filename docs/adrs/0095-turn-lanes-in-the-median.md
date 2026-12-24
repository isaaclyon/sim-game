# 0095. Turn lanes take the median's place near junctions

- Status: Accepted; implemented
- Date: 2026-12-24
- Extends: [0091](0091-avenues-and-junctions-that-fit.md) and [0092](0092-dividers-part-lanes-into-groups.md), as milestone 5 of the [road builder spec](../ROAD-SPEC.md)
- Supersedes in part: [0094](0094-crossings-in-stages-and-platforms.md) (an arm always has the stages its strips give it)

## Context

One car waiting to turn left holds up everyone behind it in its lane. Real roads give those cars a lane of their own, where the median would be.

## Decision

- **A turn lane belongs to a strip, and exists only near a junction.** A median or trees at least 2.8 m wide, beside the lanes of one
  way, can make room for one: on the left of cars, or on their right between the lanes and the sidewalk. The strip says so in its
  design (`BAY_*` bits). The rest of the block keeps its median.
- **It is one more track of its lane**, after the ones that run the whole block, so a lane has up to six. Cars go into it from the track
  beside it, over 8 m, and nowhere else.
- **Where it begins is derived and never saved** (`road/bays.rs`): 40 m back from the stop line, or half the block where the other end
  has one in the same median. Under 15 m there is none, nor where no road goes off that way, nor where only two roads meet.
- **A car waits in the lane it came from** when the turn lane is full, right where that begins. Cars already on their way over the
  junction do not count as filling it. The junction behind counts only the cars before the turn lane, so cars do not stop on it.
- **Cars give way to riders** when they cross a bike lane to a turn lane on the right.
- **The lights give left-turn lanes a green first**, before the straight lanes of the same road, once two cars wait in
  one. A lone car goes in a gap or as the light changes. A green is not extended past 20 s while a left-turn lane is full.
  Cars that turn left from a road opposite without such a lane get that first green too, once one has given way
  for 10 s of the last.
- **Arrows can be drawn on lanes** (`TURN_*` bits). Then cars must be in a lane that allows their turn. The sim refuses arrows
  that cross or that leave a turn to no lane. Without any, the outer lane turns right and the inner one left, as before.
- **People cross an arm with a turn lane in one stage**, where the island used to be. Crosswalks between junctions keep theirs.
- **The designer adds left-turn lanes to a median made wide enough**, until the player decides otherwise. Roads that were built keep
  what they had: a turn lane in every wide median would change old cities on load.
- **Save version 31.** A strip's direction and its bits share the byte that held the direction, so older cities read the same.

## Consequences

- With 1 in 10 cars turning each way, a junction cleared the same cars in 369 s instead of 443. With 2 in 8 turning left, 428 instead
  of 493. With 3 in 7, 500 instead of 517: then left turns need most of the green either way.
- Of 18 mixes and shapes of road, 17 were 1% to 17% faster. A road of three lanes each way with 3 in 7 turning left was 1% slower.
- `traffic_bench`, which has no such roads, takes 0.5% more instructions, and 0.7% at the scale of Los Angeles.

## Alternatives considered

- **Counting cars in a fixed time.** It favours the road without turn lanes, which leaves its left turns standing till the end.
- **Turn lanes as roads of their own.** Every edit would have to keep them joined to the block they belong to.
- **Widening the road near a junction.** It would demolish buildings at corners, and ADR 0089 has one width along a road.
