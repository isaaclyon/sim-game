# 0088. Push-button crosswalks between junctions

- Status: Accepted; implemented
- Date: 2026-12-23

## Context

Someone walking to a shop across a long street should be able to ask traffic to stop.
The player picks the spot, independently of laying out the road. Making a junction there
would split lots, add turns to the road graph and change routes for every driver.

## Decision

`PlaceCrosswalk` puts one signal on a road at a projected point. Both directions and all
tracks share the call and clock. A press requests red after a delay and a minimum car green.
Drivers leave space beyond the stripes before entering, even on green. On red, wait for
vehicles already inside to leave, then invite walkers for a few seconds. Allow time to
cross the width of the road and wait for the last person to finish. A fire truck can pass
a draining red, but must wait once the walking invitation starts. Bikes obey the lights too.

Keep choosing travel modes and finding routes as before (ADRs 0026, 0070, 0072). On the
first and last road, compare the door or stop side with the sidewalk the route takes.
Use a crossing for a side change only if it beats going via a road end and adds less than
60 m across the whole walk, widths included. Otherwise keep the implicit access to the
sidewalk. Save the two sides and the selected crossing legs with their progress.

A crossing follows its point through road edits and takes the new width. It goes with a
removed road, conversion to a pedestrian street, or a split too close to it. Automatic alleys skip cuts that close. Preview
each loss as a one-point footprint so the same check as for buildings protects even a
crossing that was placed after the last preview. History (ADR 0051) restores the site with a fresh clock. A walker whose
crossing goes away resumes ordinary sidewalk access if the trip itself survives the edit.

## Consequences

The route graph and the prices of existing roads do not change. A crossing works in one
stage; a median does not yet provide a separate waiting place. There is no general
both-sidewalk path search. Walking routes already under way do not take up new crossings.

In `day_rhythm` (seed 2, day 4, loop), 16 crossings took stuck vehicles from 2 to 5 in about 49,000 trips.
Along the bus route they slowed the service and cost it riders: bus trip starts fell from 188 to 151.

Save 27 appends the sites, lights and active crossing plans after home condition. Older
cities through version 25 get none. Version 26 was an unshipped preview without the home
condition field; refuse it rather than guess which layout the bytes represent. Only cities
with crossings mix them into the state hash.
