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

### Goods

- **One kind, by the truckload.** Each shop (stores and shops under flats too) and each workshop or factory has one number, `due`:
  when its goods run out, or when its next load is ready. Ten jobs sell or make a load a day; no building has more than three
  trucks a day or fewer than one in three. Buildings open with half a day to a day and a half in hand.
- **Town first, then the highway.** A shop orders half a day ahead: from the nearest maker with a load ready, by the maker's own truck,
  else from out of town. A load nobody in town takes within half a day is fetched to be sold outside. Towns cut off still supply themselves.
- **Trucks are cars of the road from outside**: slower (80% of the limit), taller, and as long as the 7 m between cars allows. They
  stand 40 seconds at the kerb by the building, off the lanes, whether or not a stall is free, and the page leaves out the parked car
  there. No parked car is moved and no stall is taken in the sim. At a pedestrian street they stop at the nearest corner cars reach and are not drawn while
  they stand. At most 6 are under way, and one more per 80 residents. One in five cars passing by is a truck, for looks.
- **Going without costs tax, and nothing else.** A shop out of goods for a day, or industry with a load waiting for two and a half,
  pays no job tax until a truck gets there. Its card and a sign say so. Nobody loses their job and nothing closes. Goods are worth
  no money of their own, so a supplied town earns what it did before.
- **A drive that fails loses nothing, and is not tried again the same way.** The maker has its load back; the shop asks out of town next, then
  a maker farther off, and round again until a truck gets there. A shop and a maker on one junction trade with others: there is no street
  between them for a truck to drive.
- For looks only, cars are drawn pulling out round a standing truck, up to 1.2 m.

### Busy ways in

- **New families wait their turn.** While ten cars or more stand on the road from outside, no more set out. Commuters and trucks still
  do. Before, families setting out faster than a street lets them in (about 0.4 cars a second) jammed the road for days.
- **Cars look again on the way.** Drivers bound for town choose their way in anew every five seconds while on the road from outside, by the
  queues of the moment: those they saw on setting out are minutes old. So a second street into town takes its share.

## Consequences

- A town of mostly workplaces works, but a commuter pays about an eighth of what a resident with a job does, and drives in at rush hour.
- Saves are version 38; older ones are refused.
- Towns without a road from outside behave as before.
