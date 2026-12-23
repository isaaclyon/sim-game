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
  if a place is near and leave their car at work. Going back is not a commute, so it leaves the
  commute minutes alone.
- **Outings from home.** Whether and when an adult goes out is drawn from the seed, the day and the
  person, over 9:00 to 22:00, and only in time free of their shift. One in ten goes out later, between
  21:00 and 24:00.
- **Public spaces** count by kind, opening hours and appeal, up to their capacity. People go there on
  foot or by bike, except that a worker already out by car may take it to lunch.
- **School ends by the clock**, at about 14:30 with a spread, whenever a child arrived. Some go to a
  venue nearby first. Lifts follow the adults' shifts.
- **Drivers to work reckon with the whole day.** With shifts spread out, the morning looks clear to
  whoever leaves early, so more people drove and met in one evening jam. Someone choosing a car for
  work now counts the worst rush of the next six clock hours, as the car has to come home too.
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
