# 0082. Public spaces are roadside destinations and neighbourhood amenities

- Status: Accepted; implemented
- Date: 2026-12-23

## Context

A park needs an address people can walk to, not only a patch of scenery. A painted zone
would depend on the lots cut by the surrounding roads. Changing those roads must not move,
split or close a paid-for park.

## Decision

- A pocket park, park, plaza or playground is a square roadside piece (ADR 0042). Like a
  school (ADR 0055), it clears buildings and zoning underneath and owns a lot-less service
  building, here `Zone::PublicSpace` (12). Its entrance is the middle of the edge facing the
  road. Like a school, it blocks a road widening (ADR 0079).
  No homes, jobs, power or water demand. Costs and hourly upkeep belong to the city.
- Each kind specifies hours, nominal capacity and relative appeal for lunch, errands, adult
  leisure and after-school trips. `World::park_kind` takes a building ID. These facts don't
  schedule visits or enforce an attendance limit.
- The strongest nearby space raises land value under the existing ceiling (ADRs 0037, 0060)
  and softens local noise sources. Both fade linearly from the centre. Overlap never stacks.
  The land value and happiness views show the results; a home's `Site` bit 1024 identifies
  a nearby public space.
- Mood uses walking distance along streets between access junctions, not straight-line
  distance. Within 320 metres residents gain three points once. A playground in reach adds
  three more for children and one for adults living with children. Two walks from sets of
  sources reuse the fire and school distance search, ignoring car restrictions.
- Save version 23 appends five parallel vectors after bus line modes: active flags, building
  IDs, kind, centre and front direction, including retired slots. Older saves open with none.
  Building records and park history steps live in the existing building and history tables.
  Access, walking distances and land bonuses are rebuilt, not saved. Undo and redo restore
  shapes as new pieces (ADR 0051), not the buildings cleared beneath them.

## Consequences

- A park cut off from roads can still shade and improve land, but loses its walking benefit.
  Dense areas stand to gain more in tax than sparse streets; many overlapping parks still cost
  the full upkeep of each.
- Fixed sites use the existing collision, picking, bulldoze and history conventions. Filling
  an odd-shaped gap would require keeping a polygon through later road edits and saves.
