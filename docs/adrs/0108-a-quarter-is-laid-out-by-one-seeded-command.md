# 0108. A quarter is laid out by one seeded command

- Status: Accepted; all fifteen kinds implemented
- Date: 2026-12-30
- Extends: [0049](0049-grid-tool.md), [0034](0034-command-log-replay-tests.md), [0051](0051-road-edit-history-revised.md),
  [0083](0083-zoning-follows-lots.md)

## Context

The player should be able to fill an area by character ("old town", "industrial park") instead of drawing every back
street, without the game being played for them. About fifteen kinds are wanted in the end, and later the town may add
such streets a few at a time by itself as demand rises.

## Decision

- **The player says where, what and how; the sim does the back streets.** They outline land, pick a kind and look at as
  many versions as they like. Nothing is built that was not shown first.
- **One command**: `Command::LayOut { kind, outline, seed }`, all or nothing on money and one undo step for streets and
  zoning together. It holds the question, not the answer: the plan is worked out again when the command is applied. So
  logs stay short, but **changing the planner changes what recorded commands build**, and their `expect` lines.
- **The planner is a function** of the network, the land, the outline, the kind and the seed (`crates/sim/src/quarter/`).
  It answers with an ordered list of roads and zoned cells and edits nothing. `world/quarter.rs` runs it on a scratch copy
  for the preview and for the build alike. Whatever adds streets later can ask it the same way.
- **A kind is an entry in a table** (`quarter/kinds/`): block sizes, how streets run, what is at its heart, road classes
  and zoning rules, each with a fallback for a village. A new kind should need new code only for a new pattern.
- **It never takes anything away.** Roads, buildings, placed pieces and zoning inside the outline stay as they are, and the plan goes
  round them; no road changes class. Steep ground, shores and water are left out, and it builds no bridges.
- **Kinds have fixed codes** (0 old town to 14 workshop quarter, in the order of `QuarterKind`), used by the page and in command logs. Saves
  hold only the roads and zoning, plus a new step kind at the end of the list, so the save version stays.

## Consequences

- Once built, a quarter is ordinary roads and zones: the town does not remember where one was or what kind.
- The page may build a plan only at the price it shows; if the town changed under it, it gets a new preview instead.
- A quarter that no road reaches is laid out all the same, joined to nothing; the player connects it.
- An outline is at most 64 corners and 64 hectares, which keeps the slowest preview near a quarter of a second.
