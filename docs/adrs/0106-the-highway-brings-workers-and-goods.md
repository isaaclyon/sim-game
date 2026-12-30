# 0106. The highway brings workers and goods

- Status: Accepted; implemented
- Date: 2026-12-30
- Builds on: [0104](0104-everyone-moves-in-by-a-road-from-outside.md), [0097](0097-parking-and-parking-requirements.md), [0060](0060-land-value-starts-halfway-and-sets-taxes.md)

## Context

The road from outside mattered while a town filled up and little after that. The owner liked "people from outside taking jobs in your
town, and trucks supplying shops and industry". Neither may make homes pointless, be a chore, or break a town whose road jams.

## Decision

### Workers

- **A commuter is a seat, not a citizen**: a job, and what its holder is doing (away, coming, at work, going). Their car is a
  car of the road from outside with its own errand. A drive that fails costs that day's work; nobody can be lost or stuck.
- **Residents first.** A workplace that had jobs open at eight looks in a row, four clock hours, gets commuters, one or two at
  a look. They count in no search for work, so a resident who wants such a job takes it at once and the last commuter to come goes.
- **Limits.** At most half the jobs of one workplace, and in the whole town 10 and one more per six residents: the road has to
  carry them, all in one rush. None teach, and none come on the first day.
- **Homes stay worth more.** Demand counts a commuter's job as open, so the town still asks for homes for it. A commuter pays the
  least job tax there is, 50 cents an hour. A resident pays that or more, and tax on a home as well.
- **They park** by the rules and fees of ADR 0097. Nowhere to park, a cut road or a jam is a missed day. After three missed days
  they give the job up and nobody from outside asks there for a day. The workplace goes on as with any open job.

## Consequences

- A town of mostly workplaces works, but a commuter pays about an eighth of what a resident with a job does, and drives in at rush hour.
- Saves are version 38; older ones are refused.
- Towns without a road from outside behave as before.
