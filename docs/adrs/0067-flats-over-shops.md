# 0067. Flats over shops are one zone, homes and a workplace at once

- Status: Accepted; implemented; painting them superseded by [0111](0111-mixed-use-is-something-land-allows.md)
- Date: 2026-12-22
- Extends: [0014](0014-zone-grid.md), [0041](0041-power-grids-follow-roads.md),
  [0059](0059-eras-village-and-town.md) and
  [0060](0060-land-value-starts-halfway-and-sets-taxes.md)

## Context

Every building has been either homes or a workplace, so a street is homes or shops and most
errands need a trip. A main street has shops below and flats above. The sim already keeps homes
and jobs per building in separate stores, so one building can have both.

## Decision

- **One new zone, `Mixed` = 9** (`mixed` in command logs), painted like any other. 7 and 8 were
  taken by placed schools. The save layout is unchanged; a build from before this change refuses
  a city with one in it.
- **It is a dense zone**: town era, needs water, and has the power use and fire risk of dense
  homes and shops.
- **Shape:** a 4 m shop storey, then three to six floors of flats at 3 m each, on the whole lot
  like stores.
- **It is a home and a shop everywhere either is asked for.** The flats fill like apartments. The
  shops give one job per 40 m² of ground floor (at least two), against one per 30 m² in small
  shops, since stairs and entrances take part of it. Anyone in town can work or shop there.
- **Living over the shop needs no trip outside.** Someone whose job or errand is in their own
  building arrives at once.
- **Homes decide when it grows.** It follows the demand for homes; its jobs then count as shop
  jobs, which lowers the demand for more shops.
- **Taxes:** adults pay by land value and jobs by schooling, as elsewhere. The city's two totals
  stay separate; the building's card and the tax view show the mean over both.

## Consequences

People can live near shops without giving a block to them, and some never need the road. A mixed
block does not give enough work for everyone in it, so a town still needs other jobs.

Demand for shops alone never builds a mixed building. A town full of homes that lacks shops has
to zone shops. There is no low-density version, so a village has none.
