# 0073. Each power plant has its moment, and batteries keep power for the night

- Status: Accepted; implemented
- Date: 2026-12-22
- Extends: [0041](0041-power-grids-follow-roads.md), [0042](0042-roadside-pieces-snap-to-roads.md),
  [0044](0044-coal-plants-pollute.md), [0052](0052-water-follows-roads-and-supplies-dense-buildings.md)
  and [0033](0033-single-city-state-saves.md)

## Context

Coal, solar and wind did not compete. One coal plant gave more than a town of thousands needs.
Solar cost $12,000 and $40 an hour for 1,600 at noon and nothing at night, so no number of solar
farms could light a town. The player had no reason to weigh one plant against another.

## Decision

**Seven things to build.** Prices are dollars, then dollars per clock hour.

| | Gives | Price | Build this when |
|---|---|---|---|
| Coal | 9,000, always | 20,000 / 120 | a big town has an empty edge to spare for its smoke |
| Solar | 2,000 at noon, 0 at night | 4,000 / 5 | you have land to spare, and batteries or gas for the night |
| Wind | 200 to 1,000 | 4,000 / 20 | you need a little power and have little money or land |
| Gas | up to 3,000, when the rest falls short | 6,000 / 10, fuel 8 cents a unit-hour | you need a lot of power now and cannot afford the plant you want |
| Geothermal | 1,500, always | 22,000 / 20 | a mid-size town needs steady power among its homes |
| Nuclear | 20,000, always | 100,000 / 160 | a city has homes on every side and wants one clean plant for good |
| Battery | holds 8,000 unit-hours | 3,000 / 5 | solar or wind gives more than you use by day and too little at night |

**Each wins somewhere and loses somewhere**, checked by `crates/sim/tests/power_balance`. It finds
the cheapest set of plants that keeps a steady demand lit through every night, counting build cost,
upkeep, fuel, the taxes its land would bring, and taxes lost to its dirt. "Edge" is open land,
"homes" is among them.

| | Wins at | Loses at |
|---|---|---|
| Coal | 9,000 at the edge, 10 and 30 days | 1,500 at the edge; 3,000 among homes |
| Solar with batteries | 500 and 1,000 at the edge, 30 days | the same over 10 days; 500 among homes |
| Wind | 200 at the edge, 10 days, and among homes | 3,000, over twice the cost of coal |
| Gas | 3,000 at the edge, 3 days | the same over 30 days, to coal |
| Geothermal | 1,500 and 3,000 among homes | 500 among homes; 9,000 at the edge |
| Nuclear | 18,000 among homes | 9,000 among homes; 18,000 at the edge over 10 days |
| Batteries | 1,000 from wind, with one battery | 3,000 beside coal, where they only cost |

The dirt was measured in the saved town `v19.city`: at its edge coal costs about $196 an hour in
taxes and gas $61; the clean ones cost nothing that shows. Gas gives 0.6 of a factory's air and
noise. Like coal's, it does not follow output.

**How a grid is served.** Each output step (ten clock minutes) a grid uses what its plants give
unasked, then its batteries, then gas. What is spare charges its batteries. Batteries share like
plants: every one on a grid serves all of it, the oldest first, and none serves another grid. They
lose nothing, and have no limit on how fast they fill or drain. Fuel is paid only for what is burned.

**A battery does not promise more than it can carry.** Where batteries stand, new buildings go up
only within what the grid gives on average, as far as its batteries last 14 hours. Otherwise a town
would grow by noon's sun and go dark at midnight. A grid without batteries grows as before.

**What the player sees**: a green strip on each battery as long as it is full; its card, with what
it holds, gives or takes, and when it will be empty or full; and the Power panel, which adds how
full all batteries are and what gas costs now.

**Contracts.** `PlantKind` 3 to 6 are gas, geothermal, nuclear and battery. The plant snapshot has
an eleventh float, `charge`, and `output` is below 0 for a battery that charges. `Sim.prices` lists
plants last, by kind. **Saves are version 20**, with each plant's battery level at the end; older
saves have none.

## Changes to existing plants, and what they do to an existing town

- **Solar**: $12,000 to $4,000, $40 to $5 an hour, 1,600 to 2,000 at noon. At the old price solar
  with batteries never won. A town with solar pays $35 an hour less for each and gets more by day.
- **Wind**: $15 to $20 an hour, output unchanged. At $15, wind with a battery beat geothermal
  among homes over 10 days. A town pays $5 an hour more for each turbine.
- **Coal** is unchanged.

`v19.city` (15 turbines, a coal plant, a solar farm) pays $40 an hour more on net, about 1% of its
taxes. Nobody loses power. Output of a plant never falls, so no saved town goes dark.

## Left out

Waste burning did nothing that gas and coal did not, and the town has no waste yet. Oil is a second
gas. Rooftop solar needs a policy, not a plant. Hydro belongs with the river.

## Consequences

Nuclear has no accidents and gas no fuel supply, so their price is their whole cost. If batteries
prove too easy, the levers are how much they hold and a limit on how fast they drain.
