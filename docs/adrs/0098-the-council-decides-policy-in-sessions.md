# 0098. The council decides policy in sessions

- Status: Accepted; implemented
- Date: 2026-12-27
- Extends: [0033](0033-single-city-state-saves.md), [0069](0069-bus-lines-of-roadside-stops.md), [0097](0097-parking-and-parking-requirements.md)

## Context

The player is the mayor and shapes the town by policy as well as by building ([spec](../POLICY-SPEC.md)). Fares and parking
could be changed at any moment and as often as wanted, so a choice cost nothing to try and nothing to take back. The fare was
not saved.

## Decision

- **Sessions.** Time is cut into sessions of two days from day 1. A session allows one decision in a village and two in a town.
  Unused ones are lost. Nothing stops for a session, and nothing has to be decided.
- **Terms.** A decision stands for the session it was made in and the next, then may be changed. Until it is, it stays as it is.
  There is no way to break one early, and undo does not touch them.
- **One command.** `Command::Enact { policy, level }`. `Policy` is append-only and every policy has three levels so far. The
  sim refuses what the session, the term or the era does not allow; the page only words it.
- **State stays with what it governs**: `Transit::fare` and `ParkingPolicy`. The council keeps the session, the
  decisions used in it and, per policy, the first session it may be decided again. The session itself comes from the clock.
- **Parking fees and requirements move to the council** as three levels each: free, $4 or $8 on streets and in public lots
  alike, and parking required of all new buildings, homes only or none. The sliders are gone. `SetParkingPolicy` stays for
  command logs and tests. An older city's own mix stays until the council decides otherwise.
- **A new town starts at an $8 fare.** Older saves and generated streets stay free.
- Save version 33 appends the fare and the council's state. An older save opens with nothing decided.

## Consequences

- A policy can add a level or a new entry without a save bump; a policy for a district needs one, as its terms are per place.
- Session length and term are days, so changing either changes what a saved term means.
- Requirements per use and separate fees for streets and lots can no longer be set. They can come back as policies.
