# 0091. Avenues, and junctions sized from the roads that meet

- Status: Accepted; implemented
- Date: 2026-12-23
- Extends: [0089](0089-a-road-is-a-cross-section.md), as milestone 1 of the [road builder spec](../ROAD-SPEC.md)
- Supersedes in part: [0084](0084-roads-of-your-own-design.md) (12 m and two lanes each way),
  [0064](0064-four-lane-main-roads.md) (two tracks at most) and [0009](0009-intersection-rules.md) (one junction
  radius for every road)

## Context

The owner wants avenues of up to four lanes each way and 30 m. Every junction reached 8 m from its middle, which is
less than half of such a road, so stop lines and crossings would lie inside the road that crosses.

## Decision

- **A lane has up to four tracks**, numbered from the kerb inward, cars and buses together. A design may be 30 m between
  its outer edges, at most 15 m to either side of the middle.
- **Each arm of a junction has a mouth**: how far from the node people cross it, with cars stopping 3.8 m behind that. It is
  worked out from the widths and angles of the roads that meet (`road/mouth.rs`), derived with the adjacency and never saved.
  Where one of them bends, the mouth moves on along it until the two no longer overlap.
- **Only a road wider than a main road changes a junction.** Where none meets, every mouth is the 8 m it was, less on short roads.
  Towns without such a road behave as before, to the last bit of the state hash.
- **A block too short for its two junctions is refused**: both mouths, both setbacks and 7 m between them must fit. So is an
  angle so sharp that an arm would need 60 m. This covers new roads, upgrades, grids, alleys cut by zoning and redo. The
  preview outlines the short block with the refusal list of ADR 0079, code -6. Existing short blocks do not
  stop an edit that leaves them as they were.
- **A queue behind a wide junction starts farther back**, so a car waits until the one ahead leaves its tail clear.
- **Doors keep off a wide junction.** Someone whose door is beside the longer mouth joins the sidewalk where it ends.
  Otherwise they would start their walk on the crossing, whatever the light.
- **The light waits for people to clear**, as before, so a wider road holds it longer. Crossing in stages is milestone 4.
- **The page gets the mouths from the sim**, two per road segment, 0 where nothing changed. It never works them out.
- **Saves are version 29.** The tracks past the kerb's are saved with their numbers. Versions 16 to 28 are read as
  track 1. `tests/save/v28.city`, saved by the build before this, must play on exactly as it did there.

## Consequences

- An avenue needs longer blocks: about 42 m between two avenues that cross a third at right angles.
- An avenue takes 13.6 m on each side, so upgrading a main road to one often demolishes buildings. The preview says so.
- On roads without the new parts `traffic_bench` runs no more instructions than before, at the default size and at LA scale. Looking for
  cars on lost tracks only when the roads change paid for the wider tables.
- A design with more than two lanes each way cannot be opened by older builds.

## Rejected

- **One larger radius for the whole junction.** A street crossing an avenue would stop as far back as the avenue
  does, and short side streets would lose their room.
- **New junction sizes for every road.** Old cities would move their stop lines, bus stops and doors.
- **Saving the mouths.** They follow from the roads, and a saved copy could disagree with them.
