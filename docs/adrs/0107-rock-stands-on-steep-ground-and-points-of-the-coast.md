# 0107. Rock stands on steep ground and on points of the coast

- Status: Accepted; implemented
- Date: 2026-12-30
- Builds on: [0101](0101-the-sea-is-deep-water-and-beaches-lie-on-it.md) (beaches lie on the seashore; now only where it is sand),
  [0105](0105-rivers-keep-to-valleys-tops-stand-out-and-streams-are-for-looks.md) (the page draws the land's shape)

## Context

Reshaped land (0105) was coloured by the old rules. The tops of rolling green country turned near black, like burnt
ground; past the map smooth hills broke into grey shards; every coast was an even band of sand, on its capes too.
Ground changed colour along the hard edges of large triangles.

## Decision

- **The sim says which shore is rock** (`land/rocky.rs`), one byte per point of the river's outline, sent in `land` as `rocky`. Points,
  islets and shores with steep land behind them are rock; coves are sand however steep it is. A beach
  is only offered on sand. The page could have worked it out alone, but then beaches would be laid on what looks like cliffs.
- **It is read from the finished outline**, so it is in no save, moves no land, and towns of any age have it.
- **Bare rock is for steep slopes only** (`scenery/ground-look.ts`). Where rock starts depends on the climate: never on a slope the
  green maps have inland. One shader draws the countryside and the land past it, so no line shows between them.
- **Ground blends**: a triangle takes the mean of its corners' colours, and low ground by water is greener.
- **Low cliffs, boulders and a few stacks** stand on rocky shores (`scenery/crags.ts`), for looks only. They keep clear of roads,
  lots, buildings and pieces as trees do, and give way when the town comes.
- **In a desert, rocks hide the ends of the road from outside**; elsewhere woods still do.

## Consequences

- Some shore that took a beach before no longer does. Beaches already laid stay.
- Rock can be built over like any other shore, and then its cliffs are gone there.
- Changing what counts as rock moves where beaches may go, so replays with a beach may need their `expect` lines refreshed.
