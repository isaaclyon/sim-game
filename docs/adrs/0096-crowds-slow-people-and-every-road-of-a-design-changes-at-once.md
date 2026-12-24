# 0096. Crowds slow people, and every road of a design changes at once

- Status: Accepted; implemented
- Date: 2026-12-24
- Extends: [0084](0084-roads-of-your-own-design.md), [0051](0051-road-edit-history-revised.md) and [0079](0079-wider-roads.md), as milestone 6 of the [road builder spec](../ROAD-SPEC.md)

## Context

A sidewalk could be 2 to 6 m wide, and the width changed nothing for the people on it. And a design never changes once roads are built
to it, so widening the sidewalks of a town meant one click per road.

## Decision

- **People per square metre slow everyone on a sidewalk.** Up to 0.1 nobody is slowed. Above that a metre
  takes 1 + 2 × (density − 0.1) times as long, and nobody goes slower than 35% of their own speed, so a crowd cannot stand still.
- **Counted for each side of each road**, over its length between junctions, and at least 10 m. On a pedestrian street people have half
  the road each way. Riders, people on a crossing or a platform, and people waiting at a corner count for nothing and are not slowed.
- **Never saved.** The count follows from where people are at the end of a tick, an edit or a load. The time lost, which the sign goes
  by, is added up over a day and starts again after a load.
- **Choosing how to travel** reckons with the crowd now on the streets of both doors, not on the way between them. Looking along
  the way would cost a route per person per choice.
- **The sign** points at the road where people lose the most, from 3,000 clock minutes a day.
- **One command changes every road of a class.** `RefitRoads` takes the class they have and the one they get. It pays for all or changes
  nothing. A road runs the way it did. It is one step in the history, of the kind an upgrade is, so the save layout stays.
- **A road that cannot take the new width keeps its own.** First those with a placed piece in the way. Then, while a road is too short
  for its junctions, that road if it was to change, else the one that meets it at the smallest angle.
- **It works from any kind of road, the presets included**, since most sidewalks in a town belong to plain streets.
- **The page sends what the player saw.** If the price has changed or another building would go, the worker changes nothing and shows the
  new preview.
- **Under the same name, the new design takes the old one's place** on the road board. Under another name both stay,
  and also when some roads keep the old one. Undo puts the old one back on the board. A layout the town has already keeps its own name.

## Consequences

- In a grid of 36 blocks with 72,000 people, those on the busiest sidewalk walked at 74% of their own speed. With 3 m on both sides
  it was 88%, and with 4 m 98%. Trips to work took 3% to 6% longer than without crowds.
- Three towns of 2,000 people stayed the same to the last bit: no sidewalk there reached 0.1. Of the replay logs, five small towns with
  dense zones do reach it for moments. The worst, 722 people with offices, loses 0.3% of its walking time.
- `traffic_bench` takes the same number of instructions within 0.2%, at the default size and at the scale of Los Angeles.
- Undo gives back the roads and the money. Buildings that went stay gone, as with every other road edit.
- More than 5,000 roads at once do not fit in the history (ADR 0051). They change, the history is lost, and the sign says so.

## Alternatives considered

- **People who step round each other.** It would cost far more for tens of thousands of walkers, for a look nobody sees from above.
- **A hard limit per sidewalk.** Someone would wait at a door for ever.
- **Changing a design in place.** Old saves, the history and command logs name designs by number and need them to stay what they were.
