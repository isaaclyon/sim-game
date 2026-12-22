# 0075. Offices are a zone of their own, and stores are shops again

- Status: Accepted; implemented
- Date: 2026-12-22
- Extends: [0014](0014-zone-grid.md), [0025](0025-rci-demand-gates-growth.md),
  [0055](0055-schools-and-education-levels.md) and [0059](0059-eras-village-and-town.md)

## Context

Dense commerce was one zone of three to seven floors. A block of it had 27 times the jobs of small
shops, so one block of "stores" was a downtown, and every tower in town counted as somewhere to
shop.

## Decision

- **One new zone, `Office` = 10** (`offices` in command logs). It takes over the shape, jobs, water,
  power and fire risk that stores had. It is dense, so it waits for the town era. Jobs prefer people
  who finished high school. It sells nothing: no shopping trips, no dearer land nearby, and people
  beside it still count as having no shop to walk to.
- **Stores (`CommercialHigh` = 4) are one or two floors**, 5 or 9 m high, wall to wall along the
  street and 24 to 30 m deep with a yard behind. Their jobs prefer primary school.
- **Offices follow educated adults.** A town wants 75 office jobs per hundred adults who finished
  high school. A village wants none.
- **Office jobs stand in for others.** Half of them come off the jobs wanted from shops and half off
  industry, up to 40% of residents. The shares still add up to 100%, so a balanced town keeps
  growing. With no offices the sum is what it was, and a village grows exactly as before.
- **Offices have their own demand bar**, shown once the village is a town. A shared bar could not say
  "enough shops, too few offices", which is the usual state of a town.
- **Standing store towers stay stores**, with their jobs, staff and looks. Nothing closes on load. A
  tower whose lot is painted as offices becomes one at once and keeps its staff. One that burns
  down grows back as a tower of the same height, so an existing town holds its jobs. One the player
  bulldozes, builds over or repaints as anything but offices is gone for good: the next store there is
  a store of today.
- **The lot's last building is the memory.** Its record is already saved, so a burnt tower needs no new
  field. When the player clears or repaints the lot, the record of the lost tower is cut to the height of
  a store of today. A lot bulldozed in the older build and still empty on load counts as burnt.
- **The save layout is unchanged** (version 19). Office jobs and schooled adults are counted again on
  load. A build from before this change refuses a city with an office zone in it.

## Measurements

One 120 m block, mean of four seeds, demand ignored. Car trips are those to or from the block in a
day, mean of two seeds, in a small town around it.

| Zone | People | Jobs | Power | Water | Car trips a day |
|---|---|---|---|---|---|
| Houses | 66 | 0 | 66 | 0 | 12 |
| Apartments | 2,998 | 0 | 2,998 | 2,998 | 1,003 |
| Small shops | 0 | 76 | 76 | 0 | 89 |
| Stores, before | 0 | 2,110 | 2,110 | 2,110 | 2,184 |
| Stores, now | 0 | 295 | 295 | 295 | 329 |
| Flats over shops | 2,157 | 300 | 2,457 | 2,457 | 543 |
| Offices | 0 | 2,110 | 2,110 | 2,110 | 2,158 |
| Light industry | 0 | 129 | 259 | 0 | 120 |
| Heavy industry | 0 | 384 | 768 | 768 | 309 |

Only stores changed. In another run, over 40% of an office block's car trips started between 7 and
9 in the morning.

A town of 13 by 13 blocks after 12 days with real demand, mean of four seeds. "Same paint" zones it
as before. "With offices" adds offices, and more store blocks, on land the other two leave empty.

| | Before | Now, same paint | Now, with offices |
|---|---|---|---|
| Population | 29,093 | 19,391 | 28,636 |
| Jobs filled | 18,872 | 11,152 | 18,862 |
| Unemployment | 0.8% | 17.1% | 0.5% |
| Homes with a shop in reach | 99% | 99% | 99% |
| Income an hour | $70,766 | $52,066 | $68,889 |
| Balance gained | $17.3M | $11.3M | $17.2M |
| Happiness | 52 | 60 | 49 |
| Commute, minutes | 237 | 182 | 270 |

The "before" cities, saved by the last build without offices and played four more days:

| | Old build | This build | If burnt towers became small stores |
|---|---|---|---|
| Population | 28,448 | 28,877 | 28,340 |
| Jobs filled | 18,370 | 18,660 | 17,427 |
| Jobs in stores (9,929 at the start) | 9,840 | 9,790 | 8,124 |
| Unemployment | 0.2% | 0.3% | 4.8% |

The last column was tried first and dropped: it cost an untouched town 18% of its store jobs.

## Consequences

- A new town that relied on a few blocks of stores for work needs offices or more industry. Without
  them it stops about a third smaller. The sign asks for offices.
- An old city keeps store towers that a new one cannot build, until the player clears or repaints them.
- Offices bring the traffic that store towers did, and shops now need land of their own. The town with
  offices was slightly less happy, with longer commutes.
- Flats over shops give as many shop jobs as stores and homes too, so stores are the cheaper choice in
  power and water, and never the denser one.
