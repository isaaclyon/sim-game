# 0081. A shift belongs to the job, and outings go to venues

- Status: Accepted; implemented
- Date: 2026-12-22
- Amends: [0022](0022-citizen-inspection-from-snapshot-indices.md) (a new activity),
  [0055](0055-schools-and-education-levels.md) (when the school day ends),
  [0072](0072-people-go-the-quickest-way.md) (who reckons with which rush) and
  [0037](0037-pollution-and-land-value-steer-growth.md) (what a car emits)

## Context

Every worker left home between 7 and 9 and stayed six to nine hours, and nobody left work before
the end. In a town of 21,000 people, 67 trips started between 12:00 and 13:00, against 7,564 between
8:00 and 9:00. School ran six and a half hours from each child's arrival, so late arrivals kept it
half full until 16:00 and it had no visible end.

## Decision

- **A shift is derived, never saved.** It follows from the seed, the workplace, the person and what
  is already stored for them (`departure` and `work_duration`). It is the same every day, and a new
  job brings a new one. Offices mostly start in the morning; shops cover their own opening hours with
  overlapping shifts; industry has early, day, late and night shifts, with 20% on nights; teachers
  are in around the children. `world/residents/shift.rs` holds the shares and hours.
- **Outings go to a venue.** `World::venue(building)` answers opening hours and an appeal for each
  `Purpose` (lunch, errand, leisure, after school), or nothing. Choosing a place, opening hours and
  shop shifts know no more than that. A new kind of place is a building record with an arm in
  `venue`; parks are the first (ADR 0082).
- **Breaks.** On a given day 45% of workers whose shift allows it go out around noon, and 25% of
  later ones in the evening, then return to work. `Activity::Break` (5) marks the outing. They walk
  if a place is near and leave their car at work. `trip_start` is
  set only for the day's own trip to work, so going back is no commute from wherever they had their break.
- **Outings from home.** Whether and when an adult goes out is drawn from the seed, the day and the
  person, over 9:00 to 22:00, and only in time free of their shift. One in ten goes out later, between
  21:00 and 24:00.
- **Public spaces** count by kind, opening hours and appeal, up to their capacity. People go there on
  foot or by bike, except that a worker already out by car may take it to lunch.
- **School ends by the clock**, at about 14:30 with a spread, whenever a child arrived. Some go to a
  venue nearby first. Lifts follow the adults' shifts.
- **Drivers to work reckon with the worst of the day. This is a policy, and no forecast.** With shifts spread
  out, the morning looks clear to whoever leaves early, so more people drove and met in one evening jam.
  Someone choosing a car for work now counts the worst rush of the next six clock hours. That overstates
  the drive on purpose: real drives took 0.25 to 0.33 of what they were reckoned at. In three test towns over three
  days it cut drives to work by 6% and the time cars stand still by 28%, and the number of drivers stayed within a
  quarter from day to day. `transit/tests/rush.rs` checks two of them. Its other test, of how long drives take, covers only the
  rush of the moment.
- **Only the way to work reckons with the rush to work.** ADR 0072 judged every bus by how long those
  leaving for work now took last time. In the evening nobody left, so riders home went by the traffic
  there was. Now a few evening workers do leave, and their slow drives spoke for the whole town: a
  round was reckoned at about 1,000 seconds that took about 600. Everyone else goes by the
  traffic as it stands.
- **Who leaves when is kept in order**, so asking about the rush reads only those who leave then and not
  every citizen.
- **Plans from older cities are checked when they fall due.** Someone whose saved plan no longer
  fits their shift plans again, so a city settles into its shifts without everyone leaving at once.

## Consequences

- No `SAVE_VERSION` bump: the layout is unchanged and older cities open. A city saved with someone
  on a break holds an activity value that builds from before this ADR refuse.
- Changing the shares, hours or salts moves people to other shifts in every existing city.
- There are more trips in a day, spread wider. Replays change once.
- Nobody has weekends or days off.

## Cars are a quarter quieter and cleaner

More trips means more cars in a day. With what a car emitted before, whole-day mood in towns of 20,000 fell
by 3 to 4 points and taxes by 5 to 7%, as land value follows noise and air. A car now puts
out 0.375 noise and 0.075 air per unit of flow, down from 0.5 and 0.1. That also makes existing towns
cleaner. Averages over the whole of day 4, `main` to this ADR with the change:

| | 8,500 people | 20,500, seed 1 | 20,700, seed 2 |
|---|---|---|---|
| Mood | 33.6 to 38.1 | 30.2 to 30.0 | 29.5 to 30.2 |
| Bothered by noise | 4,357 to 3,861 | 11,942 to 13,828 | 12,364 to 13,641 |
| Bothered by dirty air | 2,566 to 1,849 | 7,770 to 9,423 | 8,236 to 9,233 |
| Commute too long | 3,554 to 2,814 | 9,158 to 7,982 | 9,441 to 8,335 |
| Median commute, minutes | 73 to 54 | 77 to 63 | 78 to 64 |
| Home and job taxes an hour | 24,752 to 24,956 | 56,295 to 54,710 | 55,637 to 55,370 |
| Trips a day | 15,697 to 21,104 | 35,588 to 49,085 | 35,967 to 49,573 |

## Buses

People reckon with the rush half a round ahead. A bus caught in the first jam still makes nearly everyone on it later
than on foot: that decided single mornings in the tests, 0 to 23 riders at a time. Looking ahead for three
quarters of a round or a whole one was no better over 13 towns.

Riders spread over the day instead of filling an evening rush. Boardings a day, `main` to now, seeds 1 and 2:

| Line | Seed 1 | Seed 2 |
|---|---|---|
| Four buses on a one-way loop, homes 700 m from work | 132 to 183 | 125 to 163 |
| One bus along a dense town of short walks | 234 to 152 | 121 to 153 |
