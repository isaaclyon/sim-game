# 0116. Residents ask for things, at a spot of their own

- Status: Accepted; implemented for parks and schools
- Date: 2027-01-01
- Supersedes: [0061](0061-town-names-and-problem-signs.md) in part: its signs for schools, and that the game never proposes a plan
- See also: [0055](0055-schools-and-education-levels.md), [0082](0082-public-spaces.md), the [spec](../REQUESTS-SPEC.md)

## Context

A sign says what the town lacks, in numbers. The owner wants the player to find out how certain people live and what is in their way,
and to act on it, without a list of missions.

## Decision

- **The sim makes requests** (`world/requests/`), from who lacks what: people with no public space within their own walk, children without a seat.
  It looks once an hour of the clock.
- **Each proposes an exact spot.** Spots along the roads around the largest crowds are tried, and the one that helps most wins. It never takes a building.
  The proposal looks at the people asking and at nothing else, so the player can often do better.
- **A wish is not a shortage.** At most two wishes (parks) are open at once, and one turned down comes back only for twice as many people
  nearby. A shortage (schools) always shows, and comes back two days after it is turned down. School requests replace the two school signs.
- **Nothing depends on the answer**: no reward, deadline or penalty. A request goes once its cause does, however that came about.
- **Building is the command it always was.** Anything that leaves fewer than half of the people without answers their request. `NotNow` (`not-now <id>` in
  command logs) is the only new command. It is no undo step.
- **What came of it is counted**: for what was built on request the sim keeps who asked and who of them has been, or has had a seat. The news shows from two to three
  days after, and stays on the building's card.
- **Save version 44** holds the requests after the land's past. Versions 38 to 43 open with none.

## Consequences

- Requests are in the state hash once anyone has asked for anything, so long replays with homes were renewed.
- A new kind needs who lacks it, what a spot does for them and what is counted afterwards. Its place in `Ask` is fixed by saves.
- "Within a walk" is as the crow flies, as it is where people choose to walk. Both change together when walks count at their real length.
- A look takes about 1 ms with 8,400 residents, on one Mac.
