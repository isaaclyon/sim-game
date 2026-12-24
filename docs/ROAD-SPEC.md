# Road builder: full spec

What the finished road builder does and the order it is built in. The model behind it is
[ADR 0089](adrs/0089-a-road-is-a-cross-section.md). What comes first is in the [roadmap](ROADMAP.md), M4.8.

Status: draft for the owner. Milestones 0 to 6 are in the game and wait for the owner's playtest: 1
([ADR 0091](adrs/0091-avenues-and-junctions-that-fit.md)), 2 ([ADR 0092](adrs/0092-dividers-part-lanes-into-groups.md)),
3 ([ADR 0093](adrs/0093-side-lanes-and-doors.md)), 4 ([ADR 0094](adrs/0094-crossings-in-stages-and-platforms.md)),
5 ([ADR 0095](adrs/0095-turn-lanes-in-the-median.md)) and 6
([ADR 0096](adrs/0096-crowds-slow-people-and-every-road-of-a-design-changes-at-once.md)). What each left open for the owner is
at its end. Milestone 7 is not begun.

**Keep going (owner, 2026-12-23).** Build milestones 1 to 6 one after another without waiting for the owner, who gives feedback
once, at the end. Stop before milestone 7: freeways wait for the owner's word.

## Goal

The player draws any city road from its parts, and **every part does what it looks like it does**. A
barrier stops cars, a side lane serves the shops beside it, a wide sidewalk moves more people, and a bus stop in the
middle of the road can be reached on foot. The same engine later carries freeways.

## The finished feature list

| # | Feature | What the player gets | Milestone |
|---|---|---|---|
| F1 | Bike lanes anywhere | At the kerb, between car lanes or by the median | 0, built |
| F2 | Sidewalk widths | 2 to 6 m, each side its own | 0, built |
| F3 | More lanes | Up to four each way, bus lanes included, and uneven roads such as three and one | 1, built |
| F4 | Wide roads | Up to 30 m between outer edges, sidewalks included | 1, built |
| F5 | Junctions that fit | Sized from the roads that meet, with stop lines, crossings and turns in the right places | 1, built |
| F6 | Working barriers | Vehicles never cross one. They choose their side at a junction | 2, built |
| F7 | Side lanes | Barriered lanes for local traffic, where cars stop at the door | 3, built |
| F8 | Crossings in stages | Walkers wait on a median halfway over | 4, built |
| F9 | Bus stops inside the road | A platform beside an inner bus lane, reached from the nearest crossing | 4, built |
| F10 | Turn lanes | Automatic first, then chosen in the builder, with bike lanes beside them | 5, built |
| F11 | Busy sidewalks | Crowds slow people down, and width fixes it | 6, built |
| F12 | Updating built roads | A paid change of every road that uses a design | 6, built |
| F13 | Freeways | No lots or walkers, ramps, merging, lane changes, roads that pass over others | 7 |

## Rules for every milestone

- **Old cities do not change on load.** No building, stop or road moves or is lost. The one exception is
  that barriers already built start working in milestone 2.
- **The preview tells the truth.** It lists every building a road would demolish and says why a road is refused.
- **Nobody is stranded.** If a road's lanes allow no way to make a turn, every lane may make it. The builder warns first.
- **Undo, redo, upgrading, bridges, curves, one-way roads and sharing work** with every new part.
- **Only towns that use a part pay for it.** On roads without the new parts, `traffic_bench` may cost at most 1% more
  instructions per milestone, at the default size and at LA scale.
- **The builder never promises what the sim does not do.** Each milestone changes the `+` and `−` lines with the rules.
- New parts need the town era, like designs today. A road costs the sum of its strips.

## Milestone 1: avenues (F3, F4, F5)

The player picks a ready-made **six-lane avenue**, or designs a road of up to four lanes each way, and draws it.

- **Limits:** 30 m in all, at most 15 m to either side of the middle, four tracks each way for cars and buses together,
  and 24 strips.
- **Choosing a lane.** A car picks its track as it enters a road, from its next turn and the queues, and keeps it
  to the next junction. Right turns use the kerb side, left turns the middle, straight on any track that leads there.
- **More lanes into fewer.** Lanes that end take turns with the ones beside them. None may starve.
- **Junctions.** Each arm's stop line and crossing sit clear of the widest road that crosses it. The size depends on the roads'
  widths and angles, not on a fixed 8 m. Roads within today's widths keep today's junctions.
- **Short blocks.** Where two junctions would overlap, the road is refused and the preview shows where.
- **Crossing on foot.** Until milestone 4 people cross in one go, so the light gives them time for the whole width.
- **Ready-made designs:** six-lane avenue, four lanes with bus lanes, and three lanes in with one out.

| Example, 27.2 m | Sidewalk | Cars | Median | Cars | Sidewalk |
|---|---|---|---|---|---|
| Six-lane avenue | 3 m | 3 × 3.2 m | 2 m | 3 × 3.2 m | 3 m |

**Rough version first:** draw the avenue on flat land, straight, crossing streets and other avenues, with traffic in
all six lanes. Curves, bridges, sharp angles and uneven merges follow.

**Done when**
- All six lanes carry cars, and an avenue moves at least 1.3 times as many cars an hour as a main road through the same
  lights with the same demand.
- Three lanes into two and three into one each run for a day at rush-hour demand without a lane starving.
- An avenue meets a street, a main road and an avenue at 45°, 90° and 135° with no lane, crossing or stop line overlapping.
- No walker is still on the crossing when cars across it get green.

## Milestone 2: barriers that work (F6)

- **Dividers are barriers, medians and rows of trees.** Between two lanes going the same way, a divider parts them into
  **groups**. A vehicle keeps to its group until the next junction.
- **Turns by group.** The group at the kerb goes right and straight on; the inner group goes straight on, left and round.
  A right turn from the inner group is allowed only where the kerb group cannot make it.
- **Between a car lane and a bike lane,** a divider changes nothing for cars. Between directions it already holds,
  as nobody turns round between junctions.
- **People do not cross a barrier between junctions.** This is built in milestone 4, where walkers first get a side.
- **Fire trucks** pick the group that reaches the fire.
- **The builder** draws arrows for the turns each group allows and warns when one has none of its own.
- **Barriers already built start working**, with one note the first time such a city is opened.

**Done when** no vehicle crosses a divider in a day of rush-hour traffic, every turn stays possible from every
road, and no more cars get stuck than on the same road without dividers, within the spread of three seeds.

## Milestone 3: side lanes (F7)

A **side lane** is a kerb group with one lane for cars, parted from the main lanes.

- **Stopping at the door.** A car bound for a building on such a road takes the side lane, stops outside for a few
  seconds, then parks and leaves the road. Cars behind it wait; the main lanes do not.
- **Setting off.** A car joins the side lane at its door when there is a gap. Until then it waits off the road.
- **The right side.** Drivers arrive on the building's own side. Coming the other way, they turn round at a junction or
  go round the block. If there is no such way, they arrive as they do today.
- **Through traffic stays out** unless it turns right at the next junction or the main lanes are blocked.
- **Slower by design.** Side lanes run at a street's speed, and noise at the lots follows the traffic nearest them.
- Other roads keep today's rule: cars arrive at the junction, not the door.

| Example, 29.6 m | Sidewalk | Side lane | Barrier | Cars | Median | Cars | Barrier | Side lane | Sidewalk |
|---|---|---|---|---|---|---|---|---|---|
| Boulevard | 3 m | 3.4 m | 0.8 m | 2 × 3.2 m | 2.4 m | 2 × 3.2 m | 0.8 m | 3.4 m | 3 m |

**Done when** a row of shops on a boulevard gets its visitors at the door, and cars in the main lanes pass it at least 10% faster
than on a four-lane main road where the same shops stand.

**For the owner:**
- Every visitor stops at the door. In a busy test town the main lanes pass the shops at 15.6 m/s, just under 10% faster than on a main
  road, where nobody stops at a door in the first place. A road just as wide without side lanes gets 14.9 m/s.
- Counting the wait at the lights, a boulevard is slower than a main road: people take longer to cross it. Milestone 4 should help.
- About one trip in fourteen from a door on a side lane starts at the junction as before, because it wants to go left or
  back at once and nothing leads round.
- Lots beside a side lane get 60% of the road's noise. The number is a guess.
- Roads from before this milestone with one car lane outside a barrier now have a side lane there, so cars stop on it and less gets
  through. In a town built only of these with far too much traffic, 25 cars gave up in a day, where 5 was the limit before.
- Found on the way and fixed: nothing could be placed beside a road wider than a main road (parks, schools, fire
  stations, plants, pumps), and a power line drawn to one did not join it.

## Milestone 4: crossings in stages and bus stops inside the road (F8, F9)

- **Walkers have a side.** They walk on one sidewalk and change sides only at a junction or a crosswalk. Where that would
  be a long way round on an ordinary street, they may still cross freely, as today.
- **Refuges.** A median or platform at least 1.2 m wide parts a crossing into stages. People may wait there, and each
  stage has its own light. Narrower ones make a single, longer stage.
- **Platforms** are a new strip, 2 to 4 m, beside an inner bus lane. A stop is placed on it with today's bus tool.
- **Reaching a stop.** People walk to the nearest crossing, over the lanes in between, and along the platform. The preview shows that
  way. A stop with no crossing within 100 m is refused, and the sign says to add one.
- **Buses inside the road** keep to their lane, and stop without holding up cars. At a junction where they must turn over the
  car lanes, they go on their own green.
- **Platforms fill.** Those who find no room wait at the crossing.
- Bus lines already built keep their kerb stops. A bus uses the lane its next stop is on.

| Example, 29.8 m | Sidewalk | Cars | Platform | Bus | Bus | Platform | Cars | Sidewalk |
|---|---|---|---|---|---|---|---|---|
| Busway | 2.6 m | 2 × 3 m | 3 m | 3.3 m | 3.3 m | 3 m | 2 × 3 m | 2.6 m |

**Done when** people ride from a stop inside the road and back without walking through a car, a barrier or a lane without a
crossing, and a busway carries buses past a jam that holds up the same line at the kerb.

**For the owner:**
- People keep to a side only on roads with something between their lanes. On every other road they walk as before, which keeps
  those towns exactly as they were. Say if everyone should.
- In older cities people stop walking through the barriers and medians they have. That is new behaviour on load, as with milestone 2.
- Cars turning left from beside a busway cross the bus lanes at the junction and give way to buses. They have no lane or light of
  their own yet; milestone 5 may give them one.
- Two stops of one line, and of two lines, still may not stand right across the road from each other. On a busway they would look right
  there; the rule is older than the busway.
- Bulldozing the only crossing near a platform leaves its stop, though nobody can reach it properly any more: people who get off there
  walk over the lanes, and others do without that bus for a day. Nothing warns of it yet.
- 32 people fit on each metre of a platform's width. The number is a guess, and no test town filled one by itself.

## Milestone 5: turn lanes (F10)

- **Automatic first.** Near a junction, a wide enough median gives way to a left-turn lane. The builder shows it.
- **Then chosen.** In a design, each end can have no turn lane, or one on the left, the right or both. Arrows show what each
  lane allows, and the player can change them.
- **Length** follows the block, up to 40 m. A block too short for 15 m gets none.
- **When it is full,** cars wait in the lane they came from.
- **Bike lanes** run between the turn lane and the lanes going straight on. A car entering the turn lane gives way to riders.
- **Lights** give a protected left when a left-turn lane has a queue.

**Done when** a busy junction with left-turn lanes clears more cars an hour than without, and a full turn lane never blocks a
junction behind it.

**For the owner:**
- Turn lanes help most where some cars turn left. With 1 in 10 turning left the same cars were through 17% sooner, with 1 in 4 13%, and
  with 3 in 7 only 3%. One of 18 cases tried, three lanes each way with 3 in 7 turning left, was 1% slower.
- Roads built before this keep their medians as they are. Save the design again with turn lanes and use Upgrade to change them.
- A median you make 2.8 m wide gets left-turn lanes by itself. Turn lanes on the right are only ever added by hand, and take the
  place of trees or a median beside the sidewalk.
- At a junction with a turn lane people cross that road in one go, since the island they would wait on is gone.
- Lefts from beside a busway still have no lane of their own: the platform stands where it would be.

## Milestone 6: busy sidewalks and updating roads (F11, F12)

- **Crowding.** Walking speed falls as people per square metre of sidewalk rise. There is no hard limit, so nobody gets
  stuck. An ordinary sidewalk in a village never slows anyone.
- **Seeing it.** A view colours sidewalks by crowding, and the sign suggests a wider one where it costs the most time.
- **It counts.** People choosing how to travel reckon with the slower walk.
- **Updating roads.** From a design, “Change the roads that use this” shows the price and every building lost, then changes
  all of them as one step that undo takes back. Roads that cannot take the new width are listed and left alone.

**Done when** widening the busiest sidewalk in a dense town makes walks along it measurably faster, and small towns keep their
trip times within the spread of three seeds.

**For the owner:**
- **Widening a built-up street clears it.** Buildings stand right at the sidewalk, so changing every street of a dense test town by 1.6 m
  took 194 buildings and most of its people. The sign says how many go, and that undo does not bring them back. Say if buildings
  should give up a strip of their lot instead of being demolished.
- A road counts as wide as its wider side, so a street that is widened on one side only takes the buildings on both.
- On the busiest sidewalk of a dense town people walked at 74% of their own speed; with 3 m sidewalks at 88%, with 4 m at 98%. Three small
  towns did not change at all. A small town with dense zones can lose up to 0.3% of its walking time. The numbers behind the slowdown are guesses.
- The button also works from the ready streets and main roads, so all streets can change at once.
- People choose how to travel by the crowd at both doors, not along the whole way.
- The sign about a crowded sidewalk starts counting afresh when a city is opened.

## Milestone 7: freeways (F13)

This gets its own ADR and spec before any code. It must cover:

- Roads with no lots, walkers, bikes or junctions with lights, and a higher speed limit.
- Ramps, and lanes that merge and part without a stop line.
- Lane changes between junctions, for these roads only.
- Roads at two heights, so one passes over another without joining it, with their ramps, supports and shadows.
- Drivers choosing a freeway for long trips, and the noise and dirty air beside it.
- Ready-made interchanges, and warnings for ramps too short to merge.

**Done when** a freeway across town takes long trips off the avenues, and a full interchange runs a rush hour without a jam
that starts inside it.

## Model

What ADR 0089 already settles stays: one road with two lanes in the sim, numbered tracks from the kerb inward, a cross-section that is
derived and never saved, and groups changed only at junctions. The rest of the work, by milestone:

| Milestone | Main changes | Save |
|---|---|---|
| 1 | Track numbers above 1 in choosing, queues, yielding and the hash; widths beyond 12.7 m in the types that hold them; a radius for each junction arm in place of `JUNCTION_RADIUS` and `SETBACK`, which bus routes and drawing also read; lots, bridges and placed pieces on the wider ground | New version, for tracks 2 and 3 |
| 2 | A table of the turns each group allows, derived from the strips | None expected |
| 3 | Trips that end and start at a door; parked cars leaving a queue from its middle | New version, for cars at a door |
| 4 | A side for each walker; crossings as a list of stages; a stop that knows its platform | New version |
| 5 | A queue that starts partway along a road; turn choices in the design | New version |
| 6 | A count of people per sidewalk; one history step over many roads | None expected |
| 7 | Height, merges and lane changes | Own ADR |

Two-track assumptions to remove first are listed in the roadmap. `web/src/ui/road-designer.ts` is split before milestone 1 adds to it.

## Order and size

They go one after another, because 1, 2, 3 and 5 change the same traffic code.

| Milestone | Size | Biggest risk | Find out early by |
|---|---|---|---|
| 1 Avenues | Large | Junction shapes, and jams where lanes end | One avenue crossing in the rough version |
| 2 Barriers | Medium | Gridlock from cars in the wrong group | A full town with every main road divided |
| 3 Side lanes | Large | Stopped cars backing up into the junction | One block of busy shops |
| 4 Crossings and stops | Large | Walkers who starve at lights or never arrive | One busway stop on an avenue |
| 5 Turn lanes | Medium | Full turn lanes blocking the road | One busy junction, with and without |
| 6 Sidewalks and updates | Medium | Dense towns slowing down all over | Two towns, three seeds |
| 7 Freeways | Very large | Two heights touch every tool | Its own spec |

**How each one is built:** a rough version first, looked at in the running game. Then the awkward cases, one review of the risky
rules, one full check, and it goes in. No milestone starts until the last one is in. The owner does not play each one before the
next starts: they give feedback after milestone 6. Whatever is left rough or undecided is written down here for them.

## Decisions

Taken as recommended unless the owner says otherwise.

| Question | Decision |
|---|---|
| Do barriers already built start working? | Yes |
| How wide may a road be? | 30 m, four lanes each way |
| Where do cars stop at the door? | Only on roads with side lanes |
| Can a car turn left over the median into a shop? | No, it arrives on the shop's side |
| Does a crowded sidewalk stop people? | No, it slows them |
| Are turn lanes automatic? | At first, then the player can choose |
| Do side lanes run both ways? | No, each goes the way of the lanes beside it |

## Not in this spec

Roundabouts, kerbside parking, trams, bike lanes against a one-way street, reversible lanes, tunnels, tolls, and naming roads. The
cross-section leaves room for parking, trams and bike lanes the other way, as further kinds of strip.
