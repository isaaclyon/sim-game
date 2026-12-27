# City policy: spec

How the player makes policy as the town's mayor, and the order it is built in. It takes up "City policies" from the
later list in the [roadmap](ROADMAP.md).

Status: draft for the owner. Milestone 1, bus fares, is playable as a trial. Nothing else is begun. Each milestone that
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
way take it. People who have none pay, and are less happy. Parking charges, tolls and a charge for driving in the
center can reuse this. When wallets come, they replace the conversion from dollars to time and nothing else.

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

Later: parking charges, emission limits, power rates, tax rates by use, driving charges for the center.
Parking and freight traffic are not simulated, so policies on them wait for that.

## Milestones

1. **Bus fares.** Three levels, set from any bus line's card. Built as a trial; see below.
2. **Council sessions.** Sessions, terms and the library, with three citywide policies. Fares move here from the bus card.
3. **Districts.** Drawing one, and calm streets in it.
4. **Petitions**, brought by councilors.

## Milestone 1: what the fare trial showed

A ride is free, $8 or $16. The rider pays on getting on. $8 feels like 12 more minutes on the clock to someone who
finished primary school, twice that to someone with no schooling and less than half to a graduate. A citizen's card says when they
would have taken a free bus.

Measured in one test town of about 12,500 people, three seeds, 15 buses on three lines. Cars are those on the bus
corridor from 7:00 to 10:00.

| Road | Fare | Boardings a day | Buses cost the city a day | Cars on the corridor |
|---|---|---|---|---|
| Bus lanes | Free | 2,845 to 3,011 | $32,400 | 140 to 155 |
| Bus lanes | $8 | 2,532 to 2,568 | about $12,000 | 157 to 169 |
| Bus lanes | $16 | 2,202 to 2,271 | earn about $3,500 | 149 to 169 |
| Main road | Free | 1,379 to 1,531 | $32,400 | 236 to 257 |
| Main road | $8 | 1,156 to 1,290 | about $22,500 | 210 to 247 |
| Main road | $16 | 936 to 1,012 | about $17,000 | 231 to 247 |

- **Money works.** With bus lanes, free buses cost the city 2.7 times what they do at $8, and a high fare turns a profit.
- **Traffic only partly works.** With bus lanes, going from $8 to free took 6 to 17% of the cars off the corridor. Cars
  moved no faster. On a plain main road there was no clear change, because buses sit in the same jam.
- So free buses are a good policy only beside a good bus. That is worth keeping, but the change is too small to be
  seen at a glance. Pairing it with a charge on driving is the likely way to a street that visibly clears.

Open for the owner:

- Is the fare a real choice when money is short, or is $16 always right?
- Should a new town start at $8? Today every town starts free.

Rough: the fare is not saved, so a reloaded town rides free again. Saving it needs a save version and an ADR.
