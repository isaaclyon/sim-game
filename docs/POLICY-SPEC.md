# City policy: spec

How the player makes policy as the town's mayor, and the order it is built in. It takes up "City policies" from the
later list in the [roadmap](ROADMAP.md).

Status: draft for the owner. Milestones 1 and 2, bus fares and council sessions, are playable. Each milestone that
changes the save layout or is hard to reverse gets an ADR before it merges.

## Goal

The player is the mayor. Every so often they choose a few policies, live with them for a while, and **see the town
change because of them**. Every policy is a trade: it helps some people or places and costs others something.

## Agreed with the owner

- A policy covers the whole city or a district the player draws.
- Every policy has a tradeoff. Where the game has none yet, one is introduced, as fares were for buses.
- Policies can cost money and make people unhappy.
- There is no cap on how many are in force. The limit is how many can be chosen in one session, and it grows with the eras.
- A policy stays for a fixed term once chosen.
- Citizens bring petitions.
- There are no pilots or trial periods for the player to manage.
- Charges are felt as extra time for now. Citizens get wallets at some later point.

## How it works

### Council sessions

- A session comes round every two game days. It never interrupts: a sign says it is open, and it waits.
- The player gets one decision in a village, two in a town and three in a city. Unused ones do not carry over.
- Enacting a policy, repealing one, or changing its level each takes one decision.
- A choice holds for two sessions. It cannot be broken early.

All these numbers are starting points for playtesting.

### The policy library

One card per policy: a picture, what it does, who gains, who loses, what it costs and today's facts ("1,406 people got
on this line yesterday"). A card never promises a result. The whole library is open in every session, but for policies whose era has not come.

There are two types:

- **Levels**, such as a fare or a tax rate: always at some level.
- **Rules**, such as calm streets: on or off, for the city or for a district.

### Charges

A charge makes a choice feel longer, and more so for people whose schooling earns them less. People who have another
way take it. People who have none pay, and are to be less happy for it (not built yet). Parking fees already work this way; tolls and a charge for driving in the
center can too. When wallets come, they replace the conversion from dollars to time and nothing else.

A price is added only where people can respond to it, and together with the policy that sets it.

### Petitions

A petition has a name, a place and a reason taken from real complaints there. It suggests one or two policies. Ignoring it
has no penalty beyond the complaint itself. Enacting a policy can bring a petition from those it hurts.

### Councilors

The roadmap's councilors and this council are the same people. A district's councilor brings its petitions, and can
also build there if asked. The player decides everything; councilors do not vote.

## First policies

| Policy | Scope | Helps | Costs |
|---|---|---|---|
| Bus fares: free, standard, high | City | Free: riders, and roads with a good bus | Free: the city pays for every bus. High: lower earners stop riding |
| Calm streets | District | Quiet, air and walking | Through traffic moves to the roads around it |
| Residents-only driving | District | Fewer cars and less noise | Shops there lose customers |
| Staggered work hours | City | A flatter rush hour | Parents cannot join the school run to the trip to work |
| Evening classes | City | Adults gain schooling | Money, and factories lose workers |
| Green building code | City or district | Less power used | Fewer new homes |
| Office tax breaks | City or district | More offices | Lost taxes, fewer jobs that need little schooling |

Taxes on homes, on shops and offices, and on industry are in, as three levels each
([ADR 0122](adrs/0122-the-council-sets-taxes-and-a-town-costs-money-to-run.md)).

Parking requirements and fees are policies too, as three levels each. The sliders they had are gone.

Later: emission limits, power rates, driving charges for the center. Freight traffic is not simulated,
so policies on it wait for that.

## Milestones

1. **Bus fares.** Three levels. Built; see below.
2. **Council sessions.** Sessions, terms and the library, with three citywide policies. Built; see below.
3. **Districts.** Drawing one, and calm streets in it. Built; see below.
4. **Petitions**, brought by councilors.

## Milestone 1: what the fare trial showed

A ride is free, $8 or $16, paid on getting on. A citizen's card says when they would have taken a free bus.

**What makes demand respond** (tuning in `crates/sim/src/citizen/traits.rs`):

- *A dollar is worth the same everywhere*, for a fare or for parking: 10 to 30 seconds of travel by how thrifty someone is,
  so $8 feels like 48 minutes on the clock to the middle person who finished primary school. It is twice that for someone with no schooling,
  two thirds for high school and 0.4 for a graduate.
- *Car owners differ in how slow a bus they take*: from no slower than the drive to 2.75 times as long, by patience and thrift.
  Before, nobody took one more than 90 seconds slower. A bus to work was typically 250 seconds slower along bus lanes, so
  hardly anyone was near enough to the line for a price to tip them.
- The slack grows with the drive. With a flat allowance, three in four car owners took the bus along empty streets in a small town,
  the mistake [ADR 0072](adrs/0072-people-go-the-quickest-way.md) was written to end. Now all of them drive there.

Measured in one test town of about 12,500 people, three seeds, 18 buses on three lines. Cars are those on the bus corridor from 7:00 to 10:00.

| Road | Fare | Boardings a day | Of them trips by car owners | Buses cost the city a day | Cars on the corridor |
|---|---|---|---|---|---|
| Bus lanes | Free | 4,247 to 4,409 | 2,258 to 2,381 | $38,880 | 112 to 130 |
| Bus lanes | $8 | 2,951 to 3,135 | 1,243 to 1,388 | $13,800 to $15,300 | 124 to 137 |
| Bus lanes | $16 | 1,852 to 2,150 | 595 to 842 | $4,500 to $9,200 | 136 to 152 |
| Main road | Free | 2,418 to 2,909 | 577 to 972 | $38,880 | 190 to 212 |
| Main road | $8 | 1,432 to 1,633 | 209 to 313 | $25,800 to $27,400 | 216 to 222 |
| Main road | $16 | 741 to 817 | 22 to 105 | $25,800 to $27,000 | 217 to 241 |

With bus lanes and free buses, by what the city does about parking:

| Required parking at work | Parking fee | Cars on the corridor |
|---|---|---|
| As a new town has it | None | 112 to 130 |
| As a new town has it | $8 | 118 to 130 |
| None | None | 97 to 101 |
| None | $8 | 64 to 72 |

- **Fares move people.** Going from $8 to free brings about 40% more boardings and 70 to 85% more bus trips by car owners. Free buses cost the
  city 2.5 to 2.8 times as much with bus lanes.
- **$16 is a real choice.** It loses about a third of the riders with bus lanes and half without. Without bus lanes it earns no more than $8.
- **Free buses alone clear 5 to 17% of the corridor.** Real, but hard to see.
- **Policies together clear the street.** Free buses, no required parking at work and an $8 parking fee leave about half the cars
  there are at an $8 fare and nothing else.
- A parking fee does nothing while every workplace has free stalls of its own, as in a new town. A card for it should say so.

## Milestone 2: council sessions

Built ([ADR 0098](adrs/0098-the-council-decides-policy-in-sessions.md)). The board opens from the town hall on the blue sign, which counts
the decisions left. It has three policies: bus fares, parking fees and required parking. A new town starts at an $8 fare; older saves stay free.

Rough: people who have no other way pay without being less happy for it. A third era would allow three decisions; it is not in the game yet.

## Milestone 3: districts and calm streets

Built ([ADR 0099](adrs/0099-districts-are-ground-the-mayor-draws.md)). A district is drawn by blocks, from the council board or the Zones
menu, and has a name and a card of its own. Calm streets set 30 km/h on the streets inside, not on main roads or along the edge.

Measured in one saved town of about 12,500 people, without and with the rule:

| District | Cars on its streets | Of them passing through | Cars on the roads around it | Noise at its homes | Cars driving in town |
|---|---|---|---|---|---|
| 14 streets, 650 residents | 39.5 to 18.4 | 21.0 to 8.3 | 46.7 to 48.4 | 0.53 to 0.36 | 241 to 236 |
| 24 streets, 8,400 residents | 32.8 to 19.5 | 4.2 to 0.8 | 25.1 to 26.6 | 0.19 to 0.10 | 241 to 228 |
| 24 streets, only workplaces | 19.5 to 12.8 | 4.2 to 1.1 | 15.0 to 23.4 | 0 to 0 | 241 to 258 |

- **It does what it says.** About half the cars go, most of them those only passing through, and homes get about a third to a half less noise.
- **Around homes the price is low**: the roads around it get 4 to 6% more cars. Where people only work it backfires: 56% more
  around it, 7% more in the whole town, and nobody there to enjoy the quiet.
- This is a single town, so read the figures as directions.

Rough: nobody complains about a longer way round. Petitions should bring that out.
