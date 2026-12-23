# 0081. A shift belongs to the job, and outings go to venues

- Status: Accepted; implemented
- Date: 2026-12-22
- Amends: [0022](0022-citizen-inspection-from-snapshot-indices.md) (a new activity) and
  [0055](0055-schools-and-education-levels.md) (when the school day ends)

## Context

Every worker left home between 7 and 9 and stayed six to nine hours, and nobody left work before
the end. In a town of 21,000 people, 67 trips started between 12:00 and 13:00, against 7,564 between
8:00 and 9:00. School ran six and a half hours from each child's arrival, so late arrivals kept it
half full until 16:00 and it had no visible end.

## Decision

- **A shift is derived, never saved.** It follows from the seed, the workplace, the person and what
  is already stored for them (`departure` and `work_duration`). It is the same every day, and a new
  job brings a new one. Offices mostly start in the morning; shops cover their own opening hours with
  overlapping shifts; industry has early, day, late and night shifts, with 12% on nights; teachers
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
  person, over 9:00 to 22:00, and only in time free of their shift.
- **School ends by the clock**, at about 14:30 with a spread, whenever a child arrived. Some go to a
  venue nearby first. Lifts follow the adults' shifts.
- **Plans from older cities are checked when they fall due.** Someone whose saved plan no longer
  fits their shift plans again, so a city settles into its shifts without everyone leaving at once.

## Consequences

- No `SAVE_VERSION` bump: the layout is unchanged and older cities open. A city saved with someone
  on a break holds an activity value that builds from before this ADR refuse.
- Changing the shares, hours or salts moves people to other shifts in every existing city.
- There are more trips in a day, spread wider. Replays change once.
- Nobody has weekends or days off.
