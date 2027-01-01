# 0111. Mixed use is something land allows

- Status: Accepted; implemented
- Date: 2027-01-01
- Supersedes in part: [0067](0067-flats-over-shops.md) (flats over shops are a zone to paint)
- Extends: [0109](0109-homes-grow-denser-by-themselves.md), [0110](0110-work-grows-with-the-town-and-builders-take-time.md)

## Context

Homes, shops and industry now grow with the town, but flats over shops still stood at full size wherever they were painted: three to
six floors on bare land, with no look at the place and no wait for builders. The brush had no clear job beside homes and shops
of any size, and it was the quickest way round their rules.

## Decision

- **"Allow mixed use" goes over land, and adds to it.** Homes of any size become `HomesMixed` = 18 and shops of any size `ShopsMixed` = 19. Other
  land is left alone. Painting homes or shops again takes it back. It needs the town era. The brush sends 18 for both.
- **On land for shops**, a small shop may get flats above it instead of becoming a store.
- **On land for homes**, two to four homes or small apartments may make way for a shop with flats, while the town is short of shops too, and only
  along about four in ten stretches of street, because shops seek each other out. A single house grows into a few homes first.
- **One size at a time**: one floor of flats, then two or three, then four to six. Each needs the place that plexes, walk-ups and apartments
  need, and a building is at most one size up from what stood on its lot before. Bare land starts with one floor.
- Flats over shops answer the same shortage of homes as other flats, so never the families who want a house, and use up builders' time.
- **What stands stays**, also where mixed use is no longer allowed.
- Quarters that had flats over shops plan land for shops with mixed use allowed. They start low and fill in.
- **Save version 41**: the layout is the same. Older towns open, and their land for flats over shops becomes `HomesMixed`. Zone 9 stays what a building is, and
  still works in command logs.

## Consequences

- Nobody can order a block of flats over shops. Where mixed use is allowed, the middle of town fills in with them.
- In the test town of 90 blocks (`examples/density_town.rs`, seeds 1 and 2, 480,000 ticks), with mixed use on all homes and shops of any size:

  | | Half way, people | At the end, people | Most floors of flats over a shop |
  | --- | --- | --- | --- |
  | Without mixed use | 4,660 and 4,704 | 7,928 and 7,986 | none |
  | With it | 3,196 and 3,545 | 9,413 and 10,349 | 3 |
  | Without the rule of one size at a time | 5,427 and 5,196 | 15,863 and 15,567 | 6 |

- Mixed use allowed on all land for shops leaves few stores, as the shops below the flats do their work. Keep some land for shops alone to get stores.
