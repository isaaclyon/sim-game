# 0120. The town adds stations to the state's line and pays for trains of its own

- Status: Accepted; implemented
- Date: 2027-01-01
- Extends: [0118](0118-trains-cross-the-map.md), [0069](0069-bus-lines-of-roadside-stops.md),
  [0072](0072-people-go-the-quickest-way.md)

## Context

With ADR 0118 trains bring people to a town, but its residents cannot take them, and the one station stays the only one.
The second railway step lets a town use the line for itself, before it lays any track of its own. Trains block every level
crossing they pass, so more of them must cost the streets something without closing them for good.

## Decision

- **Stations are placed pieces.** From the town era one goes where the line passes nearest the cursor, its building on the
  cursor's side, at least a kilometre from the next and clear of the map's edge, roads, water and other pieces. It can be
  removed and undone. Every station, the town's or the state's, is a way in and a busy place as in ADR 0118 once a street leads
  to its door. The state's still cannot be removed.
- **All trains call at all stations**, the state's as well. Trains one way move alike, so none catches up with another and
  one track each way is enough.
- **The town buys trains by the timetable**, for the whole line: none to three of its own for each of the state's. The line has
  a fixed number of places in its timetable, which is the limit on trains, and level crossings open between any two.
  The town pays per train and hour, the state's fee included.
- **The timetable still follows from the clock.** What is saved is only what the player chose and when: each station with the
  ticks between which trains stop there, and the number of trains with the tick from which it holds. A train decides by
  the time it has to brake, so an edit never moves one that is under way and none vanishes. A station's number is never used
  again, and a town has 64 at most, those removed included.
- **Residents choose the train as they choose the bus**: by the time the whole trip takes, with the train they would catch.
  They walk up to 600 m to a station, pay the bus fare on boarding, and may take a job that only the train reaches. A trip is by
  bus or by train, never both.

## Consequences

- Saves are version 50; 49 opens with no stations of the town's. Snapshots carry a list of stations instead of one.
- Two parts of a town with no road between them can live off each other by train.
- A train that is late, full for long or held up cannot be told by this timetable. Own track (step 3) needs one per line, and
  junctions between lines will need trains that wait for each other.
- Changing between bus and train needs a planner of trips with more than one ride.
