# 0060. Land value starts halfway, amenities raise it, and it sets home taxes

- Status: Accepted; implemented
- Date: 2026-12-21
- Amends: [0037](0037-pollution-and-land-value-steer-growth.md) (clean land no longer has full
  value) and [0056](0056-taxes-follow-city-quality-and-services-have-budgets.md) (slice 1)

## Context

ADR 0056 makes each home's tax follow its land value. Under ADR 0037 clean land already had
full value, so fire cover and schools added nothing to it. In a mixed test town of 3,000
people, nine adults in ten lived on 98 to 100% land value, with or without services, and
nearly every home would have paid the same.

## Decision

- **Land value starts at half.** Clean land with nothing nearby is worth 50%. A shop raises it
  most right beside it, fading over a short walk; fire cover, a primary school and a high
  school each add a step. Pollution lowers it as before, at half the old weights.
- **Growth measures from clean land.** The ADR 0037 threshold is the shortfall below 50%, so
  land without amenities grows exactly as it did. Amenities can offset pollution.
- **Home tax.** Each adult pays from $0.50 an hour on worthless land to $4 on the best, in a
  straight line; clean land with nothing nearby pays about $2.25. Children pay nothing.
- **Job tax.** Each filled job pays $0.50, $1, $1.50 or $2.50 by its worker's schooling: none,
  primary, high school or university.
- **Services still cost money.** Fire station and school upkeep triples, so one full set about
  pays for itself across a town of 3,000 and seats for every child cost more than they earn.
- **Taxes are not saved.** They are derived from the city whenever they are read, in cents.
  Save version 13 counts the treasury's remainder in cents; version 12 saves and links still
  open, converted. An older city's land value moves to the new scale at its next pollution
  update, 10 sim seconds in.

## Consequences

- The land value view now shows where shops and services are missing, not only pollution.
- Mixing shops into housing pays; districts of only housing pay less.
- Any later amenity (parks, transit) must fit under full value: adding one means lowering the
  weights of the others or letting them compete for the same ceiling.
- Reading taxes walks every citizen, once a clock minute and once per frame of statistics. At
  the ADR 0012 scale it may need a running total.
- Rejected: counting services in taxes but not land value (the tax map and land value view
  would disagree), and pollution alone (almost every home pays the same).
