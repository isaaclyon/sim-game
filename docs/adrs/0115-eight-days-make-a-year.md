# 0115. Eight days make a year, and weather is a picture of it

Status: Accepted; implemented
Date: 2027-01-01

## Context

The owner asked for seasons and weather: blossom, beach crowds, harvested fields, snow on roofs, rain that
mirrors streetlights, fog in river valleys. The game had a day clock but no calendar. Whether a day was warm
(ADR 0101, 0102) was drawn from the seed alone, and rain was only a sound, made up on the page from the clock.

A clock day takes 80 minutes at 1x and 8 at 10x, so a year of real length would never be seen.

## Decision

- **Eight days make a year, two to a season**, starting with spring on day 1. It follows from the clock, so
  nothing new is saved and towns saved before open in whatever season their day falls in. People do not age by
  this year; ages keep the pace of ADR 0054.
- **The sim knows the season and whether a day is warm, no more.** Warm days are likelier in summer and do not
  come in a temperate winter, and on one in summer the beach has four times its usual draw.
- **Weather is display and sound only.** The page works out rain, snow, lying snow, wet roads and fog from
  the sim's clock and the map's climate. It is the same each time a town is opened, and holds while paused. It
  stays dry by day when the sim says the day is warm, so that no crowd lies on the beach in the rain.
- **Materials learn the year as they are first drawn**, in one place, instead of each layer making its own
  winter look. Snow lies on whatever faces up.
- **Crops follow the same year.** The stage of the farms' fields ([0114](0114-agriculture.md)) comes from the calendar
  instead of a count of its own. It is still only for looks and says nothing about freight.
- The player can hold a season or a kind of weather in Settings. That changes what they see and hear, never
  the town, and a working farm's crops stay with the calendar.

## Consequences

- Beach visits change, so command logs with a beach have new hashes. Saves are unaffected.
- Rain that slows cars, heating in winter or harvests that pay would need weather in the sim: seeded, hashed
  and sent. The page's version could then only draw it. That takes a new ADR.
- Changing `SEASON_DAYS` moves every town to another time of year, and needs `YEAR_HOURS` on the page changed too.
- A new lit material gets snow without asking. What should not, such as water, people or smoke, says so.
- Dry, desert maps keep their greens and crops all year and get no fog unless the player holds it;
  hot ones keep their leaves and see no snow.
