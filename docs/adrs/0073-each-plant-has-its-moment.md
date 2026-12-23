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

**Output amendment, 2026-12-22.** A mixed town of about 6,000 could exceed one coal
plant and need eight pumps. Each plant now gives four times as much. Batteries hold four
times as much so they still carry the same share of a night. Gas fuel falls from 8 to 2 cents
per unit to keep a full plant at $250 an hour including upkeep, not $970. Build prices and
fixed upkeep stay put. Existing plants use the new ratings on load; stored units don't change.
The tables below use today's ratings; the play measurements below them are historical.

**Seven things to build.** Prices are dollars, then dollars per clock hour.

| | Gives | Price | Build this when |
|---|---|---|---|
| Coal | 36,000, always | 20,000 / 120 | a big town has an empty edge to spare for its smoke |
| Solar | 8,000 at noon, 0 at night | 4,000 / 5 | you have land to spare, and batteries or gas for the night |
| Wind | 800 to 4,000 | 4,000 / 20 | you need a little power and have little money or land |
| Gas | up to 12,000, when the rest falls short | 6,000 / 10, fuel 2 cents a unit-hour | you need a lot of power now and cannot afford the plant you want |
| Geothermal | 6,000, always | 22,000 / 20 | a mid-size town needs steady power among its homes |
| Nuclear | 80,000, always | 100,000 / 160 | a city has homes on every side and wants one clean plant for good |
| Battery | holds 32,000 unit-hours | 3,000 / 5 | solar or wind gives more than you use by day and too little at night |
| Power line | joins far plants to roads | 4 / 0.04 a metre | a plant must stand away from the homes, or two road networks should share |

**Each wins somewhere and loses somewhere**, checked by `crates/sim/tests/power_balance`. It finds
the cheapest set of plants that keeps a steady demand lit through every night, counting build cost,
upkeep, fuel, the taxes its land would bring, and taxes lost to its dirt. It runs 60 days in eight
towns' winds. "Edge" is open land beyond the dirt, joined by 500 m of line; "far" is 2 km out;
"homes" is among them.

| | Wins at | Loses at |
|---|---|---|
| Coal | 36,000 at the edge, 10 and 30 days | 6,000 at the edge; 12,000 among homes; 12,000 at the edge over 30 days, to geothermal |
| Solar with batteries | 2,000 and 4,000 at the edge, 10 and 30 days | 4,000 at the edge over 3 days, to gas; 4,000 among homes over 30, to geothermal |
| Wind | 800 at the edge, 10 days, and among homes | 12,000, over twice the cost of coal |
| Gas | 12,000 at the edge, 3 days | the same over 30 days, to coal head to head (geothermal is cheapest overall); never the cheapest beside solar or wind for a month |
| Geothermal | 6,000 and 12,000 among homes | 2,000 among homes; 36,000 at the edge |
| Nuclear | 72,000 among homes | 36,000 among homes; 72,000 at the edge over 10 days |
| Batteries | 4,000 from wind, with two batteries | 12,000 beside coal, where they only cost |

The dirt was measured in the saved town `v19-plants.city`: beside its homes coal costs about $196 an
hour in taxes and gas $61 (0 to 556 by spot for coal). At its four edges coal costs $0 to $28, and
beyond 150 m nothing that shows. The clean ones cost nothing anywhere. Gas gives 0.6 of a factory's air and
noise. Like coal's, it does not follow output.

**How a grid is served.** Each output step (ten clock minutes) a grid uses what its plants give
unasked, then its batteries, then gas. What is spare charges its batteries. A grid that uses more than its gas and
steady plants give needs its batteries every night: there they keep 14 hours of the difference back, and gas
not needed now fills them that far. At first batteries always went first, so by midnight gas was alone, and a town with
two farms, four batteries and a gas plant could grow no further (1,002 people) than on gas alone (1,001). Now the three
add up. Nothing is lost in a battery, so the town burns no more gas for it. Batteries share like
plants: every one on a grid serves all of it, the oldest first, and none serves another grid. They
lose nothing, and have no limit on how fast they fill or drain. Fuel is paid only for what is burned.

**New buildings fill only what lasts the night.** That is what the plants never fall below (wind 800,
solar nothing, gas its full 12,000), plus what solar and wind can fill batteries with, as far as the
batteries last 14 hours. This holds with or without batteries, so a town no longer grows by noon's
sun into dark nights, and its first battery lets it grow further once it has charged. One farm with two batteries
carries 2,560, a turbine with one carries 2,000. Solar counts just below its mean so that drained batteries refill.
Wind counts at 2,000 of 4,000, below its mean of 2,400: hourly wind is random, and at the mean
batteries of any size run empty in time. At the old ratings of 600, five turbines and six batteries were dark for 62
hours in 60 days. At 500, seven mixes in 30 towns' winds were never short in 120 days.

**Buildings draw half a unit for each place** (a resident place or a job; an industrial job counts as two),
rounded up per building. They drew a whole unit at first, by their room and not by who is in: a village house has
room for six or seven and holds two or three, so a small town drew 3 units for each resident, and 976 people
could barely live on two farms, four batteries and a gas plant. Now it is about 1.5 in a small town and 1 in a dense
city, workplaces included. Counting who is really in would make every move of a resident a change of power.
Halving the use kept the plants as they compare with each other in the tables above; each now carries twice the town.
Piped water still counts every place whole.

| 12 days in, two seeds, room to grow | People before | People now |
|---|---|---|
| 2 solar, 4 batteries | 512 to 627 | 930 to 1,001 |
| the same and gas, village | 1,002 to 1,010 | 1,624 to 1,747 (every lot built) |
| the same and gas, town | 1,025 to 1,027 | 2,800 to 2,808 |
| gas alone, town | 1,001 to 1,038 | 2,011 to 2,025 |
| 5 wind, 5 batteries | 992 to 1,008 | 1,462 to 1,674 |
| geothermal | 628 to 712 | 997 to 1,037 |
| coal, town | 3,039 to 3,162 | 4,603 to 5,183 (every lot built) |

The tips on the board say how many people each plant is enough for, at 1.5 units each.

**Batteries come empty, so growth also waits for them to charge.** The limit above is what a grid
carries once its batteries have settled. At first it was the only limit, and a town that built batteries
in the afternoon grew at once and was dark that night: 11 hours for four farms and four batteries
built at 15:00, 13 at 17:00. Now new buildings may also fill only what lasts through the next 48 hours, given what the batteries
hold and what sun and wind will bring (`power::forecast`). Both follow from the seed and the clock, so
the forecast is exact and nothing is saved for it. Built at 9:00, 12:00, 15:00, 17:00 or 21:00, over
five mixes and three seeds, batteries left no building dark in four days. Batteries that stand from the start
cost little growth: over six seeds, solar towns had the same people after ten days with and without the
forecast, and wind towns 2 to 3% fewer. Batteries added at 15:00 to a town on solar alone gave 7 to 10% fewer people after ten days than when the town
grew at once into the dark, and as many as batteries that stood from the start. A cap on stored
charge alone would also hold back a morning whose sun is sure to fill them.

**The sim says what is missing.** Per grid it knows whether more batteries, more plants or only time
would light the dark buildings or let the waiting lots build. It compares what the grid's buildings draw
from it, without starter power, so it never names a plant where a battery is the limit. The panel, the
sign on the left and the mark on the board follow it. `Need` 10 and 11 are batteries; 12 and 13 say
"Batteries are charging", and mark nothing to buy.

**Power lines cost $4 a metre and $0.04 a metre an hour**, in both eras. A bare road carries power
too: a town's street costs $10 and $0.10, a village's half that, so a line is always the cheaper way
to carry power alone, and a street is worth its price only if something will be built along it. A plant 200 m out
adds $800 and $8 an hour; one 1 km out adds $4,000 and $40, a fifth of a coal plant to build and a
third to keep. That is enough to decide by: for 18,000 over 30 days, coal 500 m out beats
geothermal among homes, and 2 km out it loses. At 36,000 coal is worth 2 km of line over nuclear
among homes. So upkeep was not raised. A line may cross the river and is charged by its length.
It is refused when the town cannot pay; undo refunds and redo charges the price paid; bulldozing
refunds nothing, as for a plant. Its upkeep is in the panel's utilities.

**Nuclear waits for the town era**, like main roads and dense zones (ADR 0059): a village has no use
for 80,000, and is spared the mistake.

**What the player sees**: a green strip on each battery as long as it is full; its card, with what
it holds, gives or takes, and when it will be empty or full; and the Power panel, which adds how
full all batteries are, how long until the first run out, and what gas costs now. Available counts what
batteries could give every hour until morning. The strip glows at night.

**Contracts.** `PlantKind` 3 to 6 are gas, geothermal, nuclear and battery. The plant snapshot has
an eleventh float, `charge`, and `output` is below 0 for a battery that charges. `Sim.prices` lists
plants last, by kind; `Sim.line_rates` prices lines. **Saves are version 21**, with each plant's
battery level at the end, after the land (ADR 0074); older saves have none. Undo steps already hold
the price paid, so lines needed no new field.

## Original changes to existing plants, and what they do to an existing town

- **Solar**: $12,000 to $4,000, $40 to $5 an hour, 1,600 to 2,000 at noon. At the old price solar
  with batteries never won. A town with solar pays $35 an hour less for each and gets more by day.
- **Wind**: $15 to $20 an hour, output unchanged. At $15, wind with a battery beat geothermal
  among homes over 10 days. A town pays $5 an hour more for each turbine.
- **Coal** is unchanged.
- **Lines** that stand stay, are never charged for, and give nothing back when undone. They pay upkeep
  from now on: a town with 2 km of line pays $80 an hour, against the $6,000 or so `v19-plants.city`
  earns. That town has no lines and pays nothing more.
- **Growth** on solar or wind without batteries stops until the grid can last a night. Nothing that
  stands goes dark for it.

`v19-plants.city` (15 turbines, a coal plant, a solar farm) pays $40 an hour more on net, about 1% of its
taxes. Nobody loses power. Output of a plant never falls, so no saved town goes dark.

Five replays with plants or lines in them were recorded again: their balances moved, and their people,
buildings and trips did not.

## Left out

Waste burning did nothing that gas and coal did not, and the town has no waste yet. Oil is a second
gas. Rooftop solar needs a policy, not a plant. Hydro belongs with the river.

## Consequences

Nuclear has no accidents and gas no fuel supply, so their price is their whole cost. If batteries
prove too easy, the levers are how much they hold and a limit on how fast they drain.
