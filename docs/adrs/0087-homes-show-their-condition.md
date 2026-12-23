# 0087. Homes show their condition

- Status: Accepted; implemented
- Date: 2026-12-23
- Extends: [0027](0027-display-only-scenery-and-building-kit.md), [0033](0033-single-city-state-saves.md), [0058](0058-citizen-happiness-steers-demand-and-move-outs.md), [0060](0060-land-value-starts-halfway-and-sets-taxes.md)

## Context

A player improving a neighbourhood should see it in the street. Colouring homes directly by
land value would make a cheap village look neglected and change the street with every rush
hour. A timer in the renderer would forget progress on reload and disagree with the card.

## Decision

- Houses, townhouses, flats and flats over shops start ordinary. High land value and a resident
  mood of at least 46 together can make them well kept. Only dirty air, noise, unhappy residents or
  missing power or water can run them down. An empty home has no mood, good or bad.
- Sample each building about once per clock hour on the happiness cadence. Use the mean mood
  of its residents, the air and noise in their cell, its services and the same land value as
  its taxes. Use separate thresholds for entering a condition and staying there.
- A step takes 48–79 hours of progress. While leaving ordinary, hours between
  the entering and staying thresholds pause progress. Opposing hours undo it hour for hour. Always
  pass through ordinary. Both the sample time and the delay vary by building ID without
  drawing random numbers. Neither a lot recut nor a repaint resets a surviving building.
- A run-down home keeps its reason while that problem lasts. If it clears and another problem
  remains, the card names that one at the next sample, without repainting the home. During
  recovery it remembers the last reason until the home becomes ordinary.
- Save version 25 appends a vector indexed by building ID: one byte for condition including
  its last cause and a signed byte for progress. Both enter the state hash.
  Older saves start with ordinary homes and zero progress. No changes to the building records:
  an accompanying byte array gives the look of each standing building. A separate version
  lets the worker send a change without telling utility networks that a building changed.

## Amendment: lawns follow land value

The page shades grass continuously from straw to meadow green, with a small tint per building
ID. It samples the land-value grid at zone-cell centres inside the lot, or the nearest cell on
thin slivers. This approximates the card on recut lots; only the sim knows exact cell ownership.
The renderer eases colour bytes without rebuilding gardens. Well-kept homes show their care in
flowers, hedges and paint, not a different lawn palette. Run-down lawns dry out on the same scale.

## Consequences

The inspector names the condition and cause. The renderer eases paint and garden changes;
none of that motion is saved. This affects no residents, taxes, land value, capacity or
building height. It can neither empty a home nor prevent its recovery.
