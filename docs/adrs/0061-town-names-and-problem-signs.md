# 0061. Towns have names saved beside the world, and the sim says what they lack

- Status: Accepted; implemented
- Date: 2026-12-21
- Extends: [0022](0022-citizen-inspection-query.md), [0029](0029-building-inspection-query.md),
  [0033](0033-single-city-state-saves.md) (save version 14)

## Context

The interface was redrawn as road signs. It names the town, shows who lives in a house, shows
how far a trip has come, and points at what the town lacks most. The page never computes game
state, so each of these needs an answer from the sim.

## Decision

- **Names.** A town has a name of up to 28 characters. It is display only: not a `Command`, so
  command logs do not hold it, and not hashed, so it cannot change a replay. It is written after
  the world in the save payload, so it travels with files and links. Version 14 saves have it;
  versions 12 and 13 still load, and a city that was never named gets a name from its seed.
- **Problem signs.** `World::advice` lists what the city lacks, most pressing first: power,
  water, fire cover, seats at a primary or high school, shops within a walk, and jobs. Each has
  a count and, where it has one, the worst spot: the 256 m square with the most people affected.
  Thresholds keep small shortfalls quiet. It is computed on request, at most once a real second,
  and feeds nothing back into growth, so advice can be retuned without breaking replays.
- **A sign states a fact and a place, never a plan.** "345 children have no seat", pointing at
  where most of them live. It does not claim how many a school built there would help.
- **Inspection.** A building's answer carries its first few people and the outline of its
  ground. A citizen can be inspected by ID. A trip under way has a share done and the minutes
  left on a clear road; it does not predict traffic.

## Consequences

- Finding what the city lacks walks every household and building once a second. At the ADR 0012
  scale it may need to run less often.
- A later need (police, health, sewage) is one entry in `Need`, one rule in `advice.rs` and one
  sign in `web/src/ui/signs.ts`.
- Rejected: working out advice in the page (it would compute game state), keeping the name in
  browser storage (it would not travel with a shared city), and renaming as a `Command` (player
  text in command logs, for no effect on the simulation).
