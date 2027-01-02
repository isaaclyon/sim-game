# 0122. The council sets taxes, and a town costs money to run

- Status: Accepted; implemented
- Date: 2027-01-01
- Amends: [0056](0056-taxes-follow-city-quality-and-services-have-budgets.md) (slice 3)
- Extends: [0098](0098-the-council-decides-policy-in-sessions.md), [0058](0058-citizen-happiness-steers-demand-and-move-outs.md),
  [0025](0025-rci-demand-gates-growth.md), [0036](0036-money-build-costs-taxes-upkeep.md)

## Context

ADR 0056 left tax rates for when there was happiness to pay for them. Two test towns of 7,000 people with schools and fire
stations showed that money no longer mattered by then: about $24,000 an hour came in, $4,400 went out, and the town earned
back all it had cost in about 15 hours. With that much to spare, low taxes would always be right.

## Decision

- **A town costs money to run**: $2.50 an hour for each resident after the first 500, in every town, old ones too. It stands
  for waste, staff and public buildings. Derived from the population, so not saved.
- **Three rates, set by the council**: homes, shops and offices, and industry. Each is low, normal or high and a policy like any
  other, with its sessions and terms. Low asks a quarter less of everyone who pays, high a quarter more. Normal is what ADR 0060 set.
- **Home taxes cost happiness.** Adults lose 10 points of mood at the high rate, and gain 10 at the low one. Mood already moves
  demand for homes and makes people leave.
- **Taxes on work cost demand, not happiness** as ADR 0056 had it: nobody could see why workers should mind what their shop pays.
  Businesses want 15% fewer jobs in town at the high rate and 15% more at the low one. What stands stays.
- **Saves.** Version 52 appends the three levels. Older towns open at normal rates. Normal rates add nothing to the state hash.
- "High taxes" is a complaint of every adult while home taxes are high, so its count is worked out, not saved.

## Consequences

- Measured in one town over eight days, without buses or trains:

  | Rates | Left over an hour | Residents | Mood |
  |---|---|---|---|
  | All normal | $3,800 | 6,970 | 65 |
  | Home taxes low | -$200 | 6,960 | 72 |
  | Home taxes high | $7,800 | 6,670 | 59 |
  | Shops, offices and industry high | $4,900 | 6,570 | 65 |

- High taxes on work bring in little, since the town stays smaller. Low home taxes brought no more people where room and jobs were
  short. Both may need tuning once played.
- The surplus shrinks as a town ages: more of its people are children, who cost money and pay nothing.
- A saved town earns much less than before, and one with costly transit may start to lose money.
- Decisions stand for two sessions, so taxes cannot answer a sudden shortage of money. Budgets and fares are for that.
- Rejected: dearer roads and services (players would put off the schools they should build), and costs only in scenarios (rates
  would mean nothing in a sandbox).
