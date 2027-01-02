# 0121. A steady area builds without asking while the town can serve and pay for it

- Status: Accepted; implemented
- Date: 2027-01-01
- Extends: [0119](0119-developers-build-a-quarter-a-block-at-a-time.md), [0051](0051-road-edit-history-revised.md)

## Context

Areas ask before every block: about 25 times on the first day of a new town. The owner wants to trust them, and to choose
between growing fast and growing safely. In a measurement (two towns, eight days) the pace of answers hardly changed
how large a town got, as demand decides that. What differed was how often a block was built that the town could not serve.

## Decision

- **A mode says what developers may do unasked, not how fast they are.** *Ask me* is as before. *Steady* builds what it
  would have asked for if the strain is empty and the price leaves the reserve. Otherwise it asks, and the card says why.
- **One reserve for the town**, $20,000 until the player changes it, not a budget per area. The town still pays for the streets.
- **Developers only do what a yes does**: no main roads of their own, no bridges, no services, nothing demolished.
- **What they build unasked is no step of the history.** Undo and redo stay as they were, so a day of building does not push
  the player's own steps out. Such a street joins none of the player's roads into one, and a step that would put a road or
  a piece where developers have built since is forgotten, with the older ones behind it.
- **Taking a street away inside a steady area makes it ask again**, rather than put the street back.
- **Strain counts what is on its way.** Zoned lots that are still empty, in all areas, want power, water and seats too, so two areas
  do not count on the same spare capacity. What land comes to use was measured per zone. Lots no building fits on count for nothing:
  they used to hold up an area for good.

## Consequences

- Modes, the reserve and the last two days' building are saved (version 51). Older towns open with areas that all ask.
- Command logs need `let-grow` and `reserve` only: what follows from them is the sim's.
- Forecasts are guesses: a block may still run short, and more often be held back when it would have been fine.
- Not yet: *Boom*, several blocks at once ahead of demand and with shortages, still within the reserve.
