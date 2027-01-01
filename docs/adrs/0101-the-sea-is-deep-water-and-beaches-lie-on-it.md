# 0101. The sea is deep water, and beaches lie on its shore

- Status: Accepted; implemented
- Date: 2026-12-29; amended the same day for rugged shores
- Amends: 0074, 0080, 0082

## Context

ADR 0080 left out a coast because the page drew land past the map, where the sea would have to go on. The owner
wants four coasts and beaches people visit. Saves hold heights and no kind of map, so whatever tells the sea from a
river has to follow from the heights.

## Decision

- **Four kinds of map**: coast (one long shore), bay (between two headlands, with an island and a river that comes out
  beside the town), hilly coast (a bay with the hills of ADR 0100 behind it) and peninsula (the sea on three sides and
  an island). They are drawn, checked and tried again as ADR 0080 has it. The sea may touch the corners of the map.
- **Shores are rugged in places** (`crates/sim/src/land/crags.rs`). A plan's smooth coast is moved out and in by
  points, coves, leaning headlands and inlets of several sizes. Rugged stretches of 0.9 to 2.1 km take turns with
  smooth ones of 0.65 to 1.5 km, where beaches fit best; the end of a peninsula is always rugged. Up to two islets lie off
  the points. The shore keeps its planned line near rivers, islands and the map's edge, so mouths, channels and the
  coast beyond the map still fit. Wherever it would pinch, come too close to the start, or leave less than about 76 m of
  open water, it is eased back. Custom maps (ADR 0102) use the same coasts, now pass the same checks, and keep
  lakes clear of the sea.
  What makes land measures with `canvas::dist`, never `hypot`, which WASM rounds differently from a native build.
  `tests/land/pinned.txt` holds hashes of the land that both builds have to make.
- **The sea is water with a bed at -10 m.** River beds stop at -5.6 m, so deep ground means sea, in saves too. A bank is
  seashore when such ground is within 60 m of its middle. No field was added and the save version stands. An older
  build refuses a city by the sea, whose heights are out of the range it knows.
- **Rivers and the sea differ in three ways.** The seafront adds 0.22 of full land value and fades over 224 m, a
  riverbank 0.15 over 128 m. A pump by the sea gives what one inland does, since the water is salt. A home's card says
  which of the two it is near. Bridges, roads, lots and everything else treat both alike.
- **A beach is a fifth public space** (ADR 0082). It lies along the nearest seashore, turned to it, with a road within
  60 m of its landward edge, where the others stand at a kerb. People drive to it if it is too far to walk, which they
  do for no other public space. An outing there lasts one to
  two hours, or two to four for those without a job, against half an hour at most in a park.
- **Three days in five are warm**, by the city's seed and the day's number. On others a beach keeps a tenth of its
  draw. The game had no weather or seasons to show this (it does since [0115](0115-eight-days-make-a-year.md)), so the beach's card says it, and how many are there now.
- **The page carries the sea on past the map.** Where the water meets the edge of the map for more than 900 m it is the
  sea: both ends of the coast run on straight, and the water between them goes out as far as the ground does. Narrower
  openings are rivers, as before. A seashore has wide sand, surf and long shallows.

## Consequences

- The start of a peninsula is small and nearly all of it is near the sea, so its land is dear from the start.
- A beach has no stalls of its own, so those who drive look for a space on the streets behind it.
- People at a beach, park, plaza or playground are drawn there. The sim says who is at which one; the page gives
  each a towel, a bench or a place to stand for as long as they stay. They do not walk about.
- Beaches share the town's day out: with 6,500 people, three of them reach about 30 to 40 each on a warm day and
  thirteen about 10 to 15 (on `grown_town --map 7 --seed 1 --north -300`).
- A harbour, ferries, cliffs and tides are left out. Dirt carried downstream comes next on the roadmap and would end
  in the sea.
