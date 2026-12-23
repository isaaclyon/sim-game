# 0085. Roads keep off placed pieces

- Status: Accepted; implemented
- Date: 2026-12-22
- Extends: [0079](0079-wider-roads.md), which refused only widenings, and [0049](0049-grid-tool.md)
- Amends: the last amendment of [0051](0051-road-edit-history-revised.md): a road does not come back under a piece

## Context

A piece could not be placed on a road, but a road could be drawn through a piece. The piece stayed on top and
the road vanished under it. Pieces stand 1 m from the sidewalk of the street they face, so a careless margin
would refuse ordinary building beside them.

## Decision

- No road may newly cover any of a placed piece's site: plants and batteries, pumps and towers, fire stations,
  schools, public spaces (0082). `World::sites` is the one list; a new kind of piece adds a line there and its name in `hints.ts`.
- What a road covers is its strip as drawn: `frontage::kerb` each side, cut off square at its ends, plus the
  round outside of a corner where it meets one other road. No margin. A road may touch a site, may join
  the street right in front of it, and may stop at its wall. 5 cm of overlap counts as touching, for rounding.
  0079's square caps would refuse a main road that joins a street opposite a fire station, so they now serve
  only buildings, and widening uses this test for pieces too.
- One check serves straight roads, curves, chained curves, draw-overs that run on, class changes and the alleys
  zoning cuts. Only new legs and widened roads count, not roads a draft follows or splits.
- The preview still draws a refused road, in red, with `clearance` naming the first piece in the way and
  outlining each. Previews and builds share the plan and the check.
- A grid leaves out each lattice edge that would cross a piece, as it does for the river (0074), and builds the rest.
- Undo and redo are refused, and say why, if a road they restore would cover a piece that the roads they
  remove did not already.
- Nothing is checked on load. A road already under a piece stays, and either can be bulldozed. Editing beside it
  works. Power lines cross roads as before, and bus stops follow their kerb.

## Consequences

- No save change. Command logs that drew roads through pieces replay differently.
- In a city from before this rule, bulldozing a road that lay under a piece cannot be undone, and the steps
  under it in the undo list stay out of reach. Before, 0051 put back whatever had stood together.
- Placing a piece still keeps 6 m from every centreline (0042), so one can take up to 2 m of the sidewalk of a
  main road it does not face.
