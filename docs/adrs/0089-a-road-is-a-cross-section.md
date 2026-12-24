# 0089. A road is a cross-section whose strips are obeyed

- Status: Proposed; the first four stages are built, and the rest follows the milestones of the
  [road builder spec](../ROAD-SPEC.md)
- Date: 2026-12-23
- Extends: [0066](0066-one-way-streets.md),
  [0069](0069-bus-lines-of-roadside-stops.md), [0070](0070-bikes-and-bike-lanes.md),
  [0077](0077-bus-lanes-are-a-main-road.md) and [0079](0079-wider-roads.md)
- Will supersede, as each stage lands: in [0084](0084-roads-of-your-own-design.md), medians and barriers only
  for looks, two lanes each way, 12 m, and bus and bike lanes only at the kerb; in
  [0064](0064-four-lane-main-roads.md), two tracks at most, and any turn from any track

## Context

The owner wants roads with three or more lanes each way, bike lanes between car lanes, wider sidewalks, side lanes
for local shops, turn lanes, bus stops inside the road, and later avenues and freeways. Today a strip
sets offsets and prices and little else. The sim knows a lane's two tracks as outer and inner, cars drive from
junction to junction, and walkers have no side of the road.

## Decision

- **A road stays one `RoadId` with lanes `2k` and `2k + 1`.** A design stays an ordered list of strips that is
  never altered. Sidewalks are strips and platforms will be; a layout without them keeps today's pavements.
- **A lane has numbered tracks, 0 nearest its kerb, counting inward.** Cars keep their track between junctions, and
  order is still by lane, then track.
- **One derived cross-section per road** gives each track's offset, kind and group, where riders and walkers
  go, and the widths. The sim and the page both read it. Nothing in it is saved.
- **Trees, a median or a barrier between two tracks of a lane part them into groups.** Vehicles change group only at
  junctions: they pick group and track as they enter a road. Which turns a group allows comes from a
  derived table. If no group allows a turn, all may make it, so routes stay lists of lanes and nobody is stranded.
- **Each later stage gets its own rules** when it is built: turn lanes that begin partway, cars that stop at a
  door, walkers with a side, stops that name their track, junctions sized from their arms. Freeways get their
  own ADR.

### Bike lanes anywhere and sidewalks with a width (stages 3 and 4)

- **A bike lane may stand anywhere among its direction's lanes**: at the kerb, between car lanes or beside
  the median. One each way. Riders ride down the middle of it.
- **Where a bike lane has car lanes outside it, right of way goes by paths, not by roads crossed.** A turning car
  waits for riders already crossing its way, whether their lane is on its right or its left. A rider at the line
  waits for a car that is already turning or due first. A right turn never meets a bike lane on its left. Cars from the
  side street follow the same rule. At a light riders go with the traffic beside them, and turn left in two steps by the
  far corner, as before. Roads with their bike lanes at the kerb keep the rules they had.
- **Riders keep such a lane all the way round a bend.** Where two roads simply meet and some car's way crosses the riders', because
  the bike lane lies elsewhere on the next road or cars can change track over it, cars that cross the bike
  lane and riders wait for each other there. Everyone else drives on. Cars mind other cars as at any joint, that is not
  at all: with a junction's right of way between them, towns full of such bends made about a third fewer trips with
  1,000 cars and jammed with 1,500.
- **A sidewalk is a strip**, 2 to 6 m, one at each end or none at all. Without them the road has the usual 2 m
  on both sides. People spread over a wider one. It does not make them faster yet.
- **The limits stay**: 12 m between the sidewalks, two lanes each way. The road's ground is the same on both sides and set by
  the wider sidewalk, so a street with one can take a main road's ground, and an upgrade to it can demolish buildings,
  with the usual warning. Beside the narrower one lies grass.
- **Saves are version 28**, laid out like 27, so that older builds refuse a city that may hold a sidewalk strip as
  newer than themselves. `tests/save/v27.city`, saved by the build before this, keeps older cities honest.

## Taken as recommended, unless the owner says otherwise

| Question | Decision |
|---|---|
| Do barriers already built start working? | Yes, without a "looks only" flag |
| Do cars drive to the door and stop there? | Only on roads with side lanes |
| How wide may a road be? | About 30 m between its outer edges, sidewalks included |
| What does a crowded sidewalk do? | Slows people down, with no hard limit |

## Consequences

- Numbered tracks and the cross-section change no town, replay, save or snapshot. Saves keep writing the
  second track as ADR 0064 laid it out; the layout changes with the first stage that saves more.
- More tracks and wider roads cost time at junctions. Each stage compares instruction counts on `traffic_bench`
  at the default size and at LA scale, and only towns that build such roads should pay.
  Stages 1 to 4 together cost 1.4% more instructions at the default size and 0.3% at LA scale than main before
  them, on roads without the new strips. That was accepted for bike lanes anywhere and wider sidewalks.

## Rejected

- **Each lane its own object with saved connectors.** It rewrites routes, saves and every use of `LaneId`, and makes
  the route graph two to three times larger, for freedom nobody has asked for.
- **A side street as a hidden parallel road.** Twice the junctions at every cross street, and each edit has to
  keep two roads together.
- **Turn bans in the route search.** Not needed while every road can be entered in any group.
