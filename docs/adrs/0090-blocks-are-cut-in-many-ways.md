# 0090. Blocks are cut in many ways, each by its place

- Status: Accepted; implemented
- Date: 2026-12-23
- Supersedes: the even strips on two sides of a four-sided block in [0018](0018-lots-cut-along-roads.md), and the 40 m limit on home frontages in [0043](0043-residential-lot-variety.md)
- Extends: [0083](0083-zoning-follows-lots.md), [0086](0086-a-building-keeps-a-lot-that-still-fits.md)

## Context

Every four-sided block had 16 m strips along its two long streets and bare garden fences along the short ones. A
town looked planned by one hand. The owner asked for homes facing outwards on the short sides too, and for some randomness.

## Decision

- **Short ends.** Of four-sided blocks, 25% keep two sides, 35% get lots facing one short end and 40% both. An end is 32 to 46 m
  deep. At 45% of ends its lots take the corners; at the others corner lots 28 to 38 m deep face the long streets
  and the end's own lots lie between them. A block too small for an end goes without.
- **Widths.** Strips are about 17 or 22 m wide, give or take 8%: three or four townhouses. Two strips joined for homes are at most 42 m.
  A house on a wide lot may stand off its middle. Shops and offices use the same strips, because a side can be zoned
  before its use is known, and stay wall to wall and in line. Townhouse and dense rows stay in line too.
- **By place.** Everything is drawn from the city's seed and the block's corners, to 10 cm; a street's strips from the seed and where that
  side starts and ends. Nothing comes from the random stream, road IDs or the order of edits. A road edit recuts only blocks whose own streets it changes,
  so a street that meets a block's corner from outside, and its undo, leave every lot alone. A road joining a side from across the street
  moves only the strips beside the junction, and undo gives the same lots back. The exception is a block with pieces on it or painted in several
  uses: its lots remember what they were cut for (ADR 0075), a changed one is cut afresh, and undo may not restore the old shape.
  Where two pairs of sides are equally long, the more north-south pair is the short ends, and the westernmost corner settles a tie,
  so the order and direction streets are built in change nothing (`tests/blocks/order.rs`). House lines in a townhouse row may differ by up to 25 cm.
- **Zoning by side.** A short end with lots of its own is a side of its own. Without them its corner lots belong to the long
  sides, as before. A drag along a long street that crosses an end's corner lot picks that end too, and the preview shows it.
- **Older cities.** Nothing changes on load. A block whose lots fit the old even strips better than the new ones goes on being cut evenly,
  so new lots fit beside standing ones. Once nothing stands in it, not even a placed piece, the next edit that changes its streets or the last building to go cuts it the new way. Vacant lots that a
  fresh cut would make anyway stay, with what they remember (ADR 0075).
- **No leftovers.** Pieces under 100 m² that can't join a neighbour become no lot. Too little street at a river bank for a lot joins
  the lot beside it. Outlines lose thin tails and never cross themselves.
- The amounts are named constants at the top of `crates/sim/src/block/layout.rs`. Changing them recuts vacant blocks in existing cities.
- We rejected saving a layout per block: blocks have no lasting identity (ADR 0016), and it would need a save version.

## Consequences

- No save change. Every replay with zoning changed; the three without any did not.
- Ground in lots, over three seeds each: 100% against 99.6% in an uneven town, 100% both ways on a square grid.
- More street frontage means more, smaller lots. On a square grid of 120 m blocks there are about 10% more house lots and 27%
  more townhouse lots, and after ten days 6,200 to 6,600 people against 5,300 to 5,500. The owner chose to keep that. In the uneven town: 7,200 to 7,800 against 7,100 to 7,200.
- The mean commute in the uneven town is 2 to 5 minutes longer on every seed (49 against 45); on the grid it is up to 1.5 minutes shorter or the same.
  The review found homes there 16 to 23 m further from work in a straight line on all three seeds (306 to 329 m against 299 to 306 m,
  before the last fixes). That points to jobs further away; whether routes add to it was not measured.
- Undoing a placed piece still leaves its ground unzoned (ADR 0051). Smaller lots lose half their zone to a piece sooner, and
  then stay empty until zoned again. Undo should put the zoning back; that is a separate change.
- Shops and stores stand on wider lots, so they are bigger: 28% more floor plan per small shop and 24% per store over the six towns.
  Stores have 2.8 times the jobs of small shops on the same land, where they had 3.1.
- `tests/blocks/layouts.rs` cuts 266 odd blocks: 9 have a lot under 200 m² or a corner under 5°, against 26 before.
