# 0117. Buildings take time to build

- Status: Accepted; implemented
- Date: 2027-01-01

## Context

The sim placed every building whole, and the page played ten seconds of scaffolding over it. The owner wants to
watch the town build itself: foundations, frames, scaffolding, cranes and half-finished buildings. It is also the first step
towards growth areas, where a street that is being built has to look and behave like one.

It could have stayed a longer show on the page. But then families would move into a building that is drawn as a hole in the ground, and
how fast a town answers a shortage would not change.

## Decision

- **Construction is real.** The sim keeps when work on a building started and when it ends (`world/construction.rs`). Until then nobody
  lives, works or shops there, and it pays no tax, makes no dirt, gets no goods and does not burn.
- **A site is a building in every other way.** It holds its lot, power and water from the first day, and is a building to every rule about
  placing, zoning and demolishing. The town counts on its homes and jobs, or it would start the same one again and again.
- **Small ones take two clock hours, middling ones ten and large ones a day**, each give or take a fifth. Houses, two to four homes, corner
  shops and workshops are small; townhouses, walk-ups, stores and low offices middling; the rest large. In a village that still waits for
  its first people small ones take about 18 minutes, a minute of play, so that a new town does not open on a wait.
- **No builders or deliveries are simulated.** The digger, scaffolding, crane, the people at work from 6:00 to 20:00 and their hammering are display only. Only the ticks cross to the page, which draws
  each stage from them, so a saved or paused town shows the same one.
- **Tests and generated streets stay instant** unless they ask for it (`with_construction`). The game, and command logs with the
  outside road, always have it.
- **Save version 45** adds `Construction` at the end. Versions 38 to 44 open with nothing under construction; what they build from then on takes time.

## Consequences

- Towns grow more slowly. A test town of 99 blocks (`density_town --build`, seed 1) had 4,932 people against 6,063 after 320,000 ticks, about a week
  in the town. It wanted no more homes than the other did, 342 against 429.
- A town answers a shortage a day late if only apartments can answer it, which makes looking ahead worth more.
- Hashes of command logs with `outside` changed.
