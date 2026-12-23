# Things I will get to tonight

Overnight session, 22 December 2026, 00:20 to about 06:20. In order; each one is finished (tests,
`scripts/check.sh`, a look in the running game, merged to `main`) before the next starts, so
whatever is unfinished in the morning is at the bottom and not half in the game.

- [x] Four-lane main roads: merged, with bends, alleys and `?test`
- [x] **1. Driving that looks like driving.** Cars follow a curve through a junction, slow for it,
      brake for queues and lights at a believable rate, and pull away again
- [x] **2. One-way streets** (town era), with a warning for buildings they cut off
- [x] **3. Service budgets.** Pay more or less for each service and get more or less of it
- [x] **4. Mixed-use zoning.** Shops on the ground floor, homes above
- [x] **5. Walking.** Pedestrian streets. Cycling moved to the end
- [x] **6. Buses.** Stops and lines, people who ride them instead of driving
- [x] **7. Speed.** Win back the time four-lane roads cost in huge cities
- [x] **8. Cycling.** Bikes for trips too far to walk

## Log

Newest last. What was built, what was checked, what surprised me, what is left.

**1. Driving.** Built, [ADR 0065](adrs/0065-cars-brake-and-steer.md).
- Cars brake for queues and lights, slow for corners and follow a curve round them. Walkers do too.
- Checked in the game frame by frame at a bend and at a crossing, plus a new test that fails if
  anything jumps, spins or stops dead.
- Surprise: my first version stranded cars at bends, because cars pulling out always took the gap
  first. The old gridlock test caught it. 23 removed as stuck became 6, over 12 test towns
  (it was 0 before tonight, out of 48,000 cars).
- Costs: 7 to 8% fewer trips, as cars slow down now. LA-size cities take about 70% longer per
  tick; item 7 has to win that back.
- A review found cars and fire trucks could still be in a junction after their reservation ran
  out, and that cars braked instantly onto slower roads. Both fixed, with tests.
- The reviewer read code and ran tests but did not look at the game; only I did that. Worth your own look.

**2. One-way streets.** Built, [ADR 0066](adrs/0066-one-way-streets.md).
- A street with both lanes going the way you draw it, $12 a metre, from the town era. Click it with
  Upgrade to turn it round, for free. The grid tool alternates directions like Manhattan.
- If it would leave buildings with no way in or out by car, the preview says how many and paints
  their roads yellow. You can build it anyway; a "Cut off by car" sign then points to them.
- Checked in the game: lane arrows, cars using both lanes, a curve, turning a street round,
  stranding nine houses on purpose. Older saved sessions replay exactly as before.
- Left for you to judge: the price, and whether the arrows are too many or too few.
- A review found drivers could be stuck for good behind a street turned one-way, and parents set
  off for schools no car could reach. Now they find other work or walk. Tested both ways round. The
  reviewer read code only and did not look at the game.

**3. Service budgets.** Built, as [ADR 0056](adrs/0056-taxes-follow-city-quality-and-services-have-budgets.md)
planned them.
- Click a fire station or a school: its card has a minus and a plus. A station runs 1 to 6 trucks
  at $180 an hour each, a school 1 to 6 classes at $60 (primary) or $105 (high). Jobs follow.
- Cuts are gentle to people using it: children keep their seats, a truck out on a call finishes it.
  Teachers over the budget lose their jobs at once.
- Fire stations had no card before; now they show which trucks are in and how many buildings are
  nearest to them.
- Checked in the game: both cards, up to the limit. Old saves and saved sessions are unaffected.
- Left: power and water have no budget, and there are no city-wide sliders.
- A review opened the game this time, and found that clicking a station's or school's roof or tower
  did nothing. Fixed: any part of the model opens its card.

**4. Mixed-use zoning.** Built, [ADR 0067](adrs/0067-flats-over-shops.md).
- "Flats over shops", under Zones, or press X three times. Shops with awnings at street level, three
  to six floors of flats above, in five designs. Town era.
- One building is a home, a workplace and a shop. Its card shows the residents and the shop jobs.
  Someone who works in their own building never goes outside to get there.
- It grows when people want homes. It never grows just because the town wants shops.
- Checked in the game at noon and at night. That caught one bug the tests had missed: the buildings
  stood there but were not drawn. Fixed, with a test.
- Left for you to judge: whether they are too deep (they fill the lot, as stores do), and that a
  corner building has shop windows on one street only.
- A review that opened the game found planters standing at the flats' front doors and a plain white
  zone outline. Both fixed.

**5. Pedestrian streets.** Built, [ADR 0068](adrs/0068-pedestrian-streets.md). Cycling is not.
- In the roads board, $15 a metre, town era. Paved, with trees down the middle. Draw one, or click
  a street with Upgrade to close it to cars; it can be opened again.
- Cars stop at its ends. People walk half as far again to reach a home, job, shop or school on it,
  and lots there gain more land value than on a tree-lined street.
- A corner where every street is pedestrian has no way in by car. The preview warns, as for one-way
  streets.
- Checked in the game: a crossing of three pedestrian streets and one ordinary one, the board, and
  dense and low buildings beside it.
- Review found three small bugs, all fixed: children kept seats at a school they could no longer
  walk to once a street opened to cars again, a lot could get the smaller tree bonus instead of its
  own, and paving bands broke on curves.
- Left: fire engines cannot use them, so the middle of a large pedestrian area has no fire cover.
  Few people were about in my noon screenshots; worth a look at 8:00 or 17:00.

**6. Buses.** Built, [ADR 0069](adrs/0069-bus-lines-of-roadside-stops.md).
- Transit has its own board now (town era). Pick Bus line and click beside roads, stop after stop,
  $500 each; a right click ends the line. Two buses start by themselves and drive there and back.
- People walk to the stop, queue, ride and walk on. Those without a car take jobs along the line;
  those with one leave it at home if the bus is not much slower.
- Click a stop or a bus for its line's card: how many are aboard and waiting, how often it comes,
  and a plus and minus for its buses, 1 to 6 at $90 an hour each. The Buses view draws every line.
- Checked in the game with three lines in a town of 6,600. That showed 750 people queueing at one
  stop, so now people see a long queue coming and go another way.
- It also showed that garden fences and hedges have always stood at the kerb with the pavement
  inside the garden. They stand behind the pavement now, everywhere.
- Left: no transfers between lines, children do not ride, a line cannot be reordered in the
  middle, and there are no fares. Trams would build on the same lines.
- A review ran the busy town for longer and found a bus going round a jam sometimes called at its
  stop from the wrong street. It also found stops left standing in a junction built on top of
  them, and stops at a bend turned the wrong way. All three fixed, with tests.

**7. Speed (merged)**
- The largest city takes 7.1 ms a tick instead of 10.2, 30% less, and does exactly the same
  thing: same trips, same routes. Before the new driving it was 5.7, so most of that is back.
- Nearly all of it was one slow memory read, asking each car at the head of a queue where it goes
  next. My earlier guess (the sums for braking) was wrong; timing each part showed it.
- Also smoothed the kerbs of curved roads. Round patches at every joint stuck out past the edge.
- Left: highways still need their own time budget.

**8. Cycling.** Built, [ADR 0070](adrs/0070-bikes-and-bike-lanes.md).
- About six adults in ten would ride a bike where it is too far to walk, each up to their own
  limit. They ride farther on calm streets and avoid main roads. Bikes come home with their riders.
- "Bike lane street" in the roads board, $14 a metre, town era. Upgrade an ordinary street to get
  more people out of their cars.
- People without a car now also take jobs and shops within a ride.
- Checked in the game: riders up close, on bike lanes and on a main road, a rider's card, the board.
- Saved sessions play out differently now, because some people ride instead of driving.
- A review found riders sometimes ran a red light, and rode to shops only a bus should reach. Both
  fixed, with tests. The population panel counts people cycling now.
- That new count nearly locked everyone out of their older cities, and every test passed. I only saw
  it because the page refused my test city. It never reached `main`. A real older city is now part
  of the tests, and I opened saves from ten builds back to v0.0.1 to be sure.
- Left: children do not ride, main roads have no bike lanes, and bikes and cars pass through each
  other at junctions, as walkers and cars do.

**After the playtest: lights and side streets**
- People crossed the main road while its cars had green. Two causes: the light could change with
  someone half way over, and anyone turning left walked diagonally over both roads on one light.
  Now the light waits for them to clear, and left turns cross one road at a time.
- Cars on a main road kept stopping where there is no light. A car on a side street was let in after
  20 seconds, whatever was coming. It is 40 now: 16% of passing cars stop in a busy test, was 23%.
- Cars now stop short of the crossing, and people and cars wait for each other there. A first version
  always let people go first, which jammed dense towns; whoever has waited longest goes first now.
  It costs 6 to 11% of car trips in a jammed town. In the densest towns a few people still wait
  over a minute at lights.
- People spread out at the kerb, cars change lanes smoothly, brake lights work, and cars no longer
  pop in and out.
- Buses of one line keep apart: one that has caught up waits up to 20 seconds at a stop. In a quiet
  town with three buses the wait for one fell from about 3 minutes to 1.
- Drivers now count turns, left turns, lights and standing cars when they pick a route, so they stop
  zigzagging and rarely turn round ([ADR 0071](adrs/0071-routes-cost-what-trips-take.md)). A busy
  test grid finishes 12% more trips. Main roads carry a little less of the driving than before.
- Lit junctions have crosswalks and stop lines where people really cross and cars really stop.
  Junctions are one clean shape with rounded kerbs, signals stand on posts at the kerb, and junctions
  are lit at night. Side streets into a main road get a dashed give-way line.
- Left: a waiting bus covers the stop line; at very sharp lit corners cars stop past the line; the
  traffic view still draws the old square junctions; no turn signals.

### 22 December, afternoon and evening

- Merged: quiet build strip, zone board, our own tooltips, bigger schools, offices and smaller stores, townhouses, a river,
  more power options (lines cost money, power use halved, batteries work with gas), people going the quickest
  way, and undo and redo that no longer get stuck.
- Then main roads with bus lanes (ADR 0077): in a town of 9,000, 13% go to work by bus instead of 2%.
- Left: hills, blocks beside the river between bridges 130 m apart, early bus riders in a jammed town.
