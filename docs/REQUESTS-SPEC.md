# Residents' requests: spec

Residents ask for what would change their own days: a school, a park, a path where they already walk. It takes up
"Residents' requests" in the [roadmap](ROADMAP.md).

Status: stage 1, parks and schools, is built ([ADR 0116](adrs/0116-residents-ask-for-things.md)); the rest is a draft. Stages that
change the save layout or are hard to reverse get an ADR before code.

## Goal

The player discovers something true about their own town: how certain people live, and what is in their way. They can act
on it, and then see what changed. It must never feel like a checklist of missions.

## Agreed with the owner

- A request is a **discovery**, first of all. It is not mainly a dilemma or one person's story.
- People can ask for **many kinds of thing**. Parks and schools come first, then footpaths.
- Requests **replace some of today's signs**: schools, shops and crowded sidewalks. Power, water and the like stay signs.
- A request proposes **an exact spot, which the player can drag** and see live whom it helps and what it costs.
- **Ignoring one has no penalty.** People adapt.
- For footpaths, people **wear a track first**, on open ground only, and ask if it gets busy. Paving one makes it faster
  and protects the route.

Everything below is proposed.

## What a request is

Each kind answers the same five questions, so a new kind is mostly a new set of answers.

| | School | Park | Footpath |
|---|---|---|---|
| **Who asks** | Parents in one part of town | Homes in one part of town | Everyone who uses a track |
| **What in their days shows it** | Children with no seat, or driven because school is too far to walk | No public space within their own walk | A long way round, and the track |
| **What they propose** | A primary or high school at a spot | A public space of a fitting kind, at a spot | The track, paved |
| **Whom it would help** | Children who could walk there | People who could walk there | People whose way gets shorter |
| **What happened after** | How many walk now; who was driven before | How many of them visit | How many use it; who drove before |

The request has to be true of these people and this place. "The town needs more jobs" is neither, so it stays a sign.

## How it plays

1. A mark appears over a few streets at the edge of town. Nothing is interrupted.
2. Clicking it lights up 40 homes and opens the card: "Maria Costa and 61 others have no park they can walk to. There is
   room for one here."
3. A pale park stands on an empty lot. The player drags it along the street: "61 people" becomes "48 people".
4. They build it, or press **Not now**.
5. Two days after it opens the card says what happened: "35 of them have been. Maria goes most evenings."

## Rules

### What keeps it from being a mission list

- No rewards, deadlines, scores or badges.
- **At most two wishes are open at once.** A kind that has not been asked for lately goes first, then the one that helps most
  people.
- People ask only if a good spot exists. They never propose one that takes a building. The player may drag it onto one, and is
  then warned as when placing it by hand.
- A request goes away by itself once its cause does, however the player saw to it.
- After **Not now** the same people do not ask for the same thing again until twice as many are affected.

### Wishes and shortages

A request that replaces a sign must not hide a real shortage. So there are two sorts on one card:

- **A wish**: life would be better. "22 children are driven to school; they could walk to one here." Follows all the limits above.
- **A shortage**: something is missing. "60 children have no seat." It shows when its sign would today, does not count towards
  the two, and after **Not now** comes back in two days. Its mark is yellow, as a problem is now.

Ignoring a shortage adds no penalty, but what it causes already goes on: children without a seat do not learn.

If the town is short of seats, nobody wishes for a school as well.

### Signs that stay, and signs that go

| Sign today | Becomes |
|---|---|
| Primary school, high school | Request, in stage 1 |
| Shops | Request to allow shops at a busy spot nearby, in stage 4 |
| Crowded sidewalk | Request for a wider sidewalk on that road, in stage 4 |
| Power, water, batteries, fire cover, jobs, goods, roads cut off | Stay signs |

Each sign goes only when its request can be played. This departs from [ADR 0061](adrs/0061-town-names-and-problem-signs.md),
where a sign "states a fact and a place, never a plan": a request does state a plan. Stage 1 needs an ADR that says so.

### The card

- Signed by one of them, with up to five listed. Clicking one follows them.
- It states facts about today ("no park they can walk to"). What the proposal would do is worded as what people *could* do.
  Only the follow-up says what it did.
- While dragging, the card updates people helped, price and upkeep. The sim works all of it out, and finds the first spot.
- For a park the player can also change the kind. Families with children ask for a playground, others for a pocket park or a park.
- If the town cannot pay, the request can wait. It says what is missing.
- Petitions in the [policy spec](POLICY-SPEC.md) use the same card, and count as wishes.

## Footpaths and tracks

They are one thing in two states: a narrow way for walkers, unpaved or paved.

| | Track | Footpath |
|---|---|---|
| Comes from | The town, where people need it | The player, by paving a track or drawing one |
| Costs | Nothing | By the metre, less than a pedestrian street ($15) |
| Feels to walk | Half as long again as it is | As long as it is |
| When land is built on | Goes | Stays; lots leave room for it |
| Left unused | Fades in a few days | Stays |

- About 3 m wide, against 8 m for a [pedestrian street](adrs/0068-pedestrian-streets.md), and open to a village. For
  walkers only at first.
- No lot faces either, and neither cuts a block in two. Otherwise a track would change the lots around it.
- Both end on roads, and walkers can join or leave there even between junctions.
- The sim notes trips whose way on foot is far longer than the straight line, including those driven for that reason. Once
  a night it lays a track where at least 10 people a day would each save 150 m. From 30 a day, for two days, they ask.
- Tracks cross fields, unzoned land and empty lots. Parks come later, as nothing may cross a placed piece today
  ([ADR 0085](adrs/0085-roads-keep-off-placed-pieces.md)).

**Walks must count at their real length first.** People choose whether to walk by the straight line (`World::walkable`, and
`DETOUR` in `world/modes.rs`), so today a shortcut gets nobody out of a car. Changing that touches the whole town:

- Roundabout places send out more cars until paths are built. Dead ends and winding suburbs most.
- Walking limits go up by about a quarter, so that an ordinary grid behaves as it does now.
- It costs a search per choice. `traffic_bench` decides whether distances have to be remembered.
- Recorded outcomes of command logs change.

All numbers in this document are starting points for playtesting.

## Stages

1. **Parks and schools.** The mark, the card, dragging, **Not now** and the follow-up, for these two kinds. School signs go.
   **ADR**, with the save layout: what was asked, dismissed and built has to be saved. Done when: the owner plays an evening,
   learns something about their town from a request, and would miss them if they were gone.
2. **Walks at their real length, and footpaths to draw.** **ADR.** Done when: the player joins a dead end to a shop and sees
   people walk through, some of whom drove before.
3. **Tracks, and requests to pave them.** Done when: a player finds a track nobody told them about, and paves it because they
   want to.
4. **More kinds**, one at a time, in the order the owner misses them:
   - Shops and wider sidewalks, whose signs then go.
   - A bus stop where many drive to the same part of town.
   - A crosswalk where many go out of their way to cross.
   - [Calm streets](adrs/0099-districts-are-ground-the-mayor-draws.md) where drivers cut through.
   - A link between two dead ends, for cars too.
   - A path between two gardens in a block full of homes, whose owners lose a strip of land.
   - Objections to something just built.

## Risks

- **Nagging.** Nearly every home could want a park. The limit of two and **Not now** have to hold; if it still feels like a
  list, go down to one.
- **The town plays itself.** If every proposal is right, accepting is all there is to do. Proposals look only at the people
  asking, not at the town's plans, and dragging should often beat them.
- **Tracks are rare.** Most players build grids, where little is roundabout. Before stage 3, count on two or three real saves
  how many places would get one.

## Open questions

1. Should a school shortage look different from a wish, as proposed, or should all requests look alike?
2. Should the follow-up come as a message, or wait on the card of what was built until someone clicks it?
3. Is it right that people drive more at first, once walks count at their real length?
