# 0068. Pedestrian streets are roads that no car may use

- Status: Accepted; implemented
- Date: 2026-12-22
- Extends: [0026](0026-walking-trips-and-household-cars.md),
  [0060](0060-land-value-starts-halfway-and-sets-taxes.md) and
  [0066](0066-one-way-streets.md)

## Context

Players can fight noise with trees and traffic with lanes. Neither gives a reason to keep cars out
of a place, which is how many town centres deal with both. ADR 0066 already taught the sim that a
lane can be closed to cars, that a place can be reached on foot only, and to warn about it.

## Decision

- **One more road class, `Pedestrian` = 6** (`pedestrian` in command logs), with both lanes closed
  to cars. It keeps its two lane IDs for walkers. $15 a metre, $0.15 an hour, as wide as a street.
  Town era. The save layout is unchanged; a build from before this change refuses a city with one.
- **Cars reach its ends.** A building belongs to the nearer end of its street, so people on a
  pedestrian street between two ordinary ones still own and use cars. Only a corner where every
  street is pedestrian is out of reach, and ADR 0066 covers it: the preview warns, a sign says so
  afterwards, and people there walk.
- **People walk half as far again** to or from a building on one, for jobs, shops and school. The
  limit is each person's own (ADR 0026). When roads change, a child who can no longer get to
  their school gives up the seat and looks for another.
- **Lots on it gain 8% of full land value**, against 5% for a tree-lined street. It is quiet
  because nobody drives there, with no rule of its own. Where lots on both share a pollution
  cell, the larger gain counts.
- **Closing a street** treats the cars on it like cars on a street turned one-way against them.
- **Fire engines keep to roads for cars.** A station covers what is nearest to a corner it can
  drive to.
- **Walkers use the whole width** of it, each at their own distance from the middle. Display only.

## Consequences

A pedestrian street moves traffic to the streets around it, so it suits short streets between busy
ones. A whole pedestrian quarter works only for homes with jobs and shops within a walk, and its
middle has no fire cover.

Letting fire engines in would fix that. It needs lanes that are open to some vehicles, which bus
lanes also need, so it waits for those.
