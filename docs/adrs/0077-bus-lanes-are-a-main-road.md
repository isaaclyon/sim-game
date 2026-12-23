# 0077. A road with bus lanes is a main road whose kerb lanes cars keep out of

- Status: Accepted; implemented
- Date: 2026-12-22
- Extends: [0064](0064-four-lane-main-roads.md), [0069](0069-bus-lines-of-roadside-stops.md) and
  [0072](0072-people-go-the-quickest-way.md)

## Context

People take the quickest way (ADR 0072), and a bus stands in the same queue as the cars. Above about
9,000 people, only one or two in a hundred trips to work went by bus, however good the line.

## Decision

- **One more road class, `BusLanes` = 8** (`buslanes` in command logs): as wide, as fast and with the
  same lights and right of way as a main road. $30 a metre, $0.30 an hour, town era. Upgrading a main road
  is one click.
- **The outer track is for buses and fire trucks, the inner one for cars.** Cars turn either way from the
  inner track, and never take the outer one because theirs is full. Cars on the road when it changes
  drive on to the next junction.
- **Two lanes into one take turns.** Where both tracks of a main road lead into the one lane for cars,
  the car that has waited longer goes first. The rule of ADR 0064, that whoever keeps their track goes first, let
  63 cars in from one lane for 11 from the other, with the buses behind those.
- **People reckon with it.** A ride is timed by the buses' own lane, and the coming rush slows only the part of the
  way that is shared with cars. Drivers and the traffic view count only the cars' lane.
- **Saves do not change.** Which vehicles may use the lane is worked out on load.

## Results

Towns with three lines, days 3 and 4, mean of three seeds. The roads the lines run on are main roads, or have
bus lanes; everything else is a street.

| People | Trips to work by bus | By car | Seconds by bus | Seconds by car | Seconds, all trips to work |
|---|---|---|---|---|---|
| 9,400 | 2% to 13% | 32% to 27% | 591 to 476 | 315 to 320 | 321 to 311 |
| 21,000 | 1% to 13% | 30% to 26% | 1,007 to 949 | 525 to 599 | 481 to 513 |
| 34,000, jammed | 1% to 11% | 29% to 25% | 808 to 638 | 631 to 861 | 475 to 522 |

## Consequences

Bus lanes make buses worth taking, but they take a lane from cars, and in a big town the drivers lose more
than the riders gain. In a jammed town of 65,000, cars given up as stuck went from 1,010 to 1,863, nearly all
on side streets that the queues backed up into (one seed, before lanes took turns; not run again since). The player has to choose where a bus lane goes.

Bikes share the road's edge with buses, as on main roads. Buses get no lights of their own.

## Rejected

- **Cars turning right may use the bus lane.** A car keeps its track for the whole road, so it would be in
  the buses' way from one junction to the next.
- **A bus lane on an ordinary street.** There is no room for one beside two lanes.
