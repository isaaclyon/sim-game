# 0119. Developers build a quarter a block at a time, and ask first

- Status: Accepted; first version implemented
- Date: 2027-01-01
- Extends: [0108](0108-a-quarter-is-laid-out-by-one-seeded-command.md), [0110](0110-work-grows-with-the-town-and-builders-take-time.md),
  [0116](0116-residents-ask-for-things.md), [0117](0117-buildings-take-time-to-build.md)

## Context

A quarter lays out a whole neighborhood in one click. The owner wants to watch a town build itself: mark the land, say what
kind of place it should be, and let it grow as people need it, while the player still decides where the town goes.

## Decision

- **A growth area keeps a quarter's plan that is not built yet.** `GrowArea` takes what `LayOut` takes. The same planner
  answers, and the player sees the whole plan as faint streets. Marking land costs nothing and changes nothing on it.
- **The plan is cut into its blocks.** A phase is the block that needs the least new street, of those holding something the
  town wants now, with the streets that lead to it. Small blocks come two at a time. Squares and greens come last.
- **Developers ask; the player answers.** `AnswerArea` says yes, not now, or stop. It names the phase on screen, so a
  proposal that changed meanwhile is never built by mistake. A yes is one all-or-nothing edit and one undo step.
- **They ask when there is a reason**: demand for what would stand there, and few empty lots left in the area. The card
  gives the reason, the price and what the town would be short of: power, water, school seats, fire cover.
- **The plan goes round what the player does.** It is made again with the same seed when roads or pieces near it, or the era,
  change. What is built stays.
- **The plan is saved as it lies**, so later changes to the planner leave saved areas alone until something near them changes.
- At most eight areas, which may not overlap, and each needs a street that leads to it.

## Consequences

- An area answered yes throughout has the same zoning as the quarter built at once, and streets within 2 m in total length.
- Command logs hold answers with phase numbers, so a change to planning or demand can make a recorded answer miss.
- The town pays for the streets, as for any other. Whether developers should is still open in the [roadmap](../ROADMAP.md).
- Not yet: trusting an area to go on without asking, and how neighbors take it.
