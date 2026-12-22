# Things I will get to tonight

Overnight session, 22 December 2026, 00:20 to about 06:20. In order; each one is finished (tests,
`scripts/check.sh`, a look in the running game, merged to `main`) before the next starts, so
whatever is unfinished in the morning is at the bottom and not half in the game.

- [x] Four-lane main roads: merged, with bends, alleys and `?test`
- [x] **1. Driving that looks like driving.** Cars follow a curve through a junction, slow for it,
      brake for queues and lights at a believable rate, and pull away again
- [ ] **2. One-way streets** (town era), with a warning for buildings they cut off
- [ ] **3. Service budgets.** Pay more or less for each service and get more or less of it
- [ ] **4. Mixed-use zoning.** Shops on the ground floor, homes above
- [ ] **5. Walking and cycling.** Pedestrian streets, then bikes if there is time
- [ ] **6. Buses.** Stops and lines, people who ride them instead of driving
- [ ] **7. Speed.** Win back the time four-lane roads cost in huge cities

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
