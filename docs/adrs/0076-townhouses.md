# 0076. Townhouses are a zone of narrow lots, one house to each

- Status: Accepted; implemented
- Date: 2026-12-22
- Extends: [0014](0014-zone-grid.md), [0018](0018-lots-cut-along-roads.md),
  [0025](0025-rci-demand-gates-growth.md) and [0059](0059-eras-village-and-town.md)

## Context

A block of houses holds 66 people and a block of apartments about 2,700, with nothing between. The
owner asked for brownstones: narrow houses, wall to wall along the street.

## Decision

- **One new zone, `Townhouse` = 11** (`townhouses` in command logs). Bytes 7 and 8 are placed schools.
- **Each house has a lot of its own**, about 5.6 m wide. The usual strip of land along a street is cut
  first, as for any zone, then split by lines square to the road. Neighbours share a side line and each
  footprint touches both, so a row has no gaps on curves or slanted roads. One lot with many doors was
  the other choice. It would have been one building to inspect, burn and close.
- **Lots are cut again when their use changes.** Only townhouses want narrow lots. Once land is empty and
  due to build, lots that do not suit their zone are replaced by ones that do. Standing buildings keep
  their lots, and a strip keeps its narrow lots while any house in it stands.
  Nothing but a townhouse builds on such a lot: it would be a tower one window wide. So painting part of a
  row for another use leaves up to one strip of it empty.
- **Three or four floors.** Three are one home. Four are two homes of two floors. A person has 30 m².
- **No piped water**, like houses. Power is one unit a person, like every home.
- **They fill last on dull land.** Clean, empty land is worth 128 of 255, and that is enough for houses and
  apartments. Townhouses wait there for 8 people more of demand, falling to none at 166, which takes
  shops, a school or trees nearby. It stays under 10, the demand at which the page says the town wants
  homes. A first version waited for 34, and a town could ask for homes for good while painted
  townhouse lots stood empty.
- **They wait for the town era**, like dense zones, so a village stays houses.
- **They share the homes demand** with the other home zones. The paint decides what grows where.
- **The save layout is unchanged** (version 20). Existing cities have no such zone and play on as they
  were. A build from before this change refuses a city with townhouses in it.

## Measurements

One 120 m block, mean of four seeds, demand ignored, after 60,000 ticks. Power and water are what the full
block asks for. Car trips are a day's, to or from the block, in a separate run with slightly
different numbers of people.

| Zone | Buildings | Room for | People | Power | Water | Car trips a day |
|---|---|---|---|---|---|---|
| Houses | 10 | 66 | 24 | 66 | 0 | 20 |
| Townhouses | 38 | 322 | 153 | 322 | 0 | 101 |
| Apartments | 9 | 2,748 | 1,851 | 2,748 | 2,748 | 1,240 |
| Flats over shops | 12.5 | 1,898 | 1,297 | 2,166 | 2,166 | 927 |

Townhouses have room for 4.9 times as many people as houses. Trips per person are about the same in all four.

A town of 8 by 8 blocks after 12 days with real demand, mean of four seeds:

| | Apartments and houses | Houses as townhouses | Half the apartments as townhouses | All the apartments as townhouses |
|---|---|---|---|---|
| Population | 9,547 | 9,305 | 9,640 | 5,563 |
| Unemployment | 9.5% | 10.6% | 10.8% | 0% |
| Happiness | 57.0 | 57.3 | 56.5 | 58.5 |
| Balance gained | $5.18M | $5.21M | $5.00M | $2.29M |
| Water asked for | 19,402 | 18,180 | 18,230 | 6,110 |
| Homes with a shop in reach | 100% | 100% | 100% | 100% |

The table is from the first version, which asked for more demand on dull land (above). A smaller town with
five blocks of homes, light industry and coal power, 48,000 ticks, three seeds: 372 to 398 people live in
townhouses there without shops and 599 to 663 with one block of them, against 119 to 153 in houses. Homes demand
ends under 10 each time, so the page does not ask for more.

Between the first three columns, differences are no larger than those between seeds. The same town with
only houses holds about 1,150 people, is happier (64) and slowly loses money.

Drawing at 1300 by 850 on one machine, median frame, seen from above: 16 blocks of townhouses (608 buildings,
1.46M triangles) take 2.5 ms, and 16 of apartments (164 buildings, 0.90M triangles) 1.6 ms. 144 blocks of
townhouses (5,472 buildings, 8.5M triangles) take 4.5 ms. Page memory was 63 to 86 MB for 16 blocks of
townhouses and 40 to 65 MB for apartments. The city's save is far smaller, 0.35 MB against 2.7 MB, because
it holds fewer people.

## Consequences

- A town can grow to about five times the size of one built from houses before it needs pumps for its homes.
- A town built from townhouses alone holds fewer people and earns less than half as much as one with
  apartments, on the same land. Where demand for homes is already met, townhouses add no people.
- A district has four times as many buildings as other homes, which costs triangles and lots.
- The strip-splitting rule is now part of what a saved city's lots depend on, so changing the width of a house
  affects new rows only while old ones keep their lots.
- Rarely, a sliver of land at the end of a strip stays empty.
