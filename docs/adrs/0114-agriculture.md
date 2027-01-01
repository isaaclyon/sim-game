# 0114. Fields are resources, farmyards face roads

- Status: Accepted; implemented
- Date: 2027-01-01
- Supersedes the purely decorative use of fields in [0113](0113-a-map-has-a-past.md).

## Context

A village should be able to employ people and supply shops without a factory. A field can
extend a farm even where it has no frontage. Giving every field a building or cutting it into
urban lots would require roads through the fields and more workers than the village has.

## Decision

Keep the historical lines for road prices and guides. Copy their fields once into a separate
list of plots with fertility, a preparation deadline, protection and, if worked, a barn ID.
Agriculture on the map picker controls how many estates the generator tries, not a fraction of
all ground guaranteed to be tillable. Zero leaves preparation to the player. Start the first
farm along a real street when possible, with its family already settled. This is not an undo step.

The zone board sends `Farm` actions on whole plots. A farm needs a gate on a street; neighbours
can share it, taking the first neighbouring farm in plot order when two meet. The gate has two
ordinary lots, a house and a low industrial employer with its own appearance and no factory
emissions. Family members prefer that job. Area and fertility determine the freight interval;
there is still just one kind of goods ([0106](0106-the-highway-brings-workers-and-goods.md)).
The three crops and their growth stages are for looks, not separate inventories.

Preparing land costs money and time. A drag takes up to 64 plots on an 80 m grid; preparing a
lost field restores its original boundaries and soil. Working, protecting and retiring are free.
Protection keeps out zoning and quarter plans, not a street or service placed by hand. Development
through a field takes it out of cultivation. Retiring the last field closes the farmyard.

## Consequences

Save 44 appends the fields and yards. Towns from version 43 use their original fields, not a
new starting settlement. Older towns can prepare new land. Replay headers without `farms N`
keep the old start. Farm actions aren't history steps: reversing a road or zoning edit doesn't
restore cultivation. Edited fields may be separated from a shared gate; there is no simulation
of travel between a barn and each of its plots.
