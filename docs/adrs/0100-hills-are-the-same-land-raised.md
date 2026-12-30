# 0100. Hills are the same land, raised

- Status: Accepted; implemented; how hills are made and saved superseded by [0103](0103-rivers-wear-the-land-and-saves-remake-it.md)
- Date: 2026-12-29
- Extends: [0074](0074-the-land-is-a-height-field-with-a-river.md), [0080](0080-kinds-of-map.md),
  [0060](0060-land-value-starts-halfway-and-sets-taxes.md)

## Context

ADR 0074 saves a height every 16 m but only used those below the plain. The [exploration](../explorations/terrain.md)
found that hills look good at once, and need a few rules before they change what a player builds.

## Decision

- **`MapKind::Hills`** is the first kind of river in a valley, with the dry land raised into hills. The river, the
  valley floor beside it and the ground round the first streets stay level. Nothing is dug or levelled: roads lie on the
  ground, and there are no tunnels or cuttings. Heights are made once, saved and never change. The save layout is as before; an
  older build refuses such a save for its heights.
- **Three rules.** Building a road costs extra for each metre it climbs or falls. Whoever goes uphill is slower: cars
  a little, walkers more, bikes most. This is in lane speeds, trip times and the choice of how to go. High ground has a view, which raises land value.
  Nothing is too steep to build on: the generator keeps slopes to what a town can stand on.
- **The sim stays flat otherwise.** Lengths, lots, junctions, noise and reach are measured on the plan.
- **The page builds every layer flat and lifts it when drawn** (`web/src/drape.ts`): each vertex rises in the shader by
  the height under it, long triangles are cut up first, and models with a place of their own move up whole. Buildings stand
  level at the highest point of their footprint, with walls down to the lowest. A map without hills runs none of this.
- **The ground hides less than it covers.** Ground and roads are cut into different triangles, so a ground triangle over a
  dip can pass a metre or more above the road in it. The ground is therefore depth-tested as if lower, by what each of its triangles
  needs (`groundPlane`), measured straight down so that it holds from every camera angle.

## Consequences

- A new layer needs nothing to work on hills, unless it draws with a `ShaderMaterial`, places points on screen, or picks by ray:
  those use `liftAt` and `meetLand`.
- What must stay level gets `userData = LEVEL`.
- Bridges cross the river at the level of the plain. Raised roads or tunnels need heights of their own on roads.
- Generated maps from a seed are not saved as seeds, so the generator can be tuned without touching old cities. Command logs on
  a hilly map do depend on it.
