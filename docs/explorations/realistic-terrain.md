# More realistic terrain, inside and outside the map

**Built since, as [ADR 0103](../adrs/0103-rivers-wear-the-land-and-saves-remake-it.md) has it.** This is the note the
owner decided from: the prototype it names is gone, and its numbers and faults are the prototype's.

An exploration for the owner to decide from. The game still makes the maps it made before. The
prototype is `crates/sim/src/land/prototype/`, drawn and measured by
`crates/sim/examples/terrain_gallery.rs`. "Measured" means I ran it, "read" means I found it in a
paper, repository or our code, and "guess" means neither.

## Recommendation

**Let rivers wear the land down, let soil creep, and make the land outside the map in the same go.**
Hills get ridges, side valleys and spurs that lead down to the water, and the blobs and pits of
today's hills go away. Land you can build on stays about the same. Gentle land drops on rolling and
coastal maps. A full map takes 0.6 to 1.0 s in the browser, where today's takes about 0.01 s
natively, so New Town needs a coarse preview.

Leave AI diffusion out of the game. It could still serve as a reference for tuning.

Pictures are in `/tmp/terrain-realism/`: `sheet-rolling.png`, `sheet-alpine.png`,
`sheet-desert.png` and `sheet-coast.png` pair today with the prototype for the same seed and water,
from above and in the game. `compare-diffusion.png` shows what each step adds.

## How the prototype works

1. **Today's water stays.** Rivers, lakes and sea are carved as now, and everything drains to them.
2. **Uplift and rivers.** Land rises where low-frequency noise says a range is. Rivers cut it down in
   proportion to slope and to the square root of the area they drain (the stream power law). The
   implicit solver visits each point once a round, so long steps stay stable.
3. **Soil creep**, also called hillslope diffusion, rounds ridges and fills hollows. Streams are
   held out of it. Alpine and desert land gets less than rolling land.
4. **Rock.** Desert land is cut into level beds, which gives mesas with a cliff, scree and a bench.
5. **Rain**, on alpine land only: 200,000 drops sharpen the flanks.
6. **Level ground** at the start, beside water and along the floors of side valleys.

Five grids run from coarse to fine: 256 m points out to 22 km past the map, then 128, 64 and 32 m,
then the map's own 16 m. Each starts from the one before, so nothing is stitched at the map's edge.

It uses the seed, addition, multiplication, division and square roots only. A test pins the result
for one alpine map, and native test, native release and WASM builds gave the same number. They
differed at first: `geometry::dist` calls `hypot`, which rounds differently per build. The prototype
has its own distance function, and generation code should keep avoiding that one.

## Measurements

Measured on full 8 km maps, seeds 3, 7, 11 and 42, picked beforehand. Means, today → prototype, on a
native release build. "Buildable" is the share of dry land under the 0.35 cliff limit. "Around the
start" is the connected buildable area there. "Pits" are points lower than all their neighbours.

| Map | Buildable | Gentle | Around the start | Median slope | Highest | Pits | Time |
|---|---|---|---|---|---|---|---|
| Rolling hills | 100 → 99.9% | 94 → 72% | 34.2 → 34.2 km² | 0.04 → 0.075 | 72 → 136 m | 2 → 0 | 8 → 704 ms |
| Alpine | 90 → 88% | 66 → 63% | 19.6 → 18.5 km² | 0.04 → 0.074 | 147 → 170 m | 121 → 0 | 13 → 858 ms |
| Desert | 94 → 97% | 76 → 90% | 32.0 → 32.7 km² | 0.015 → 0.014 | 108 → 102 m | 124 → 0 | 13 → 614 ms |
| Hilly coast | 100 → 99.7% | 93 → 66% | 41.8 → 41.6 km² | 0.04 → 0.078 | 72 → 130 m | 1 → 0 | 9 → 517 ms |

Alpine varies most by seed: 84 to 91% buildable.

**Creep is what keeps the land playable.** Without it, buildable land falls to 46% on rolling and
coastal maps and 68% on alpine ones, and the area around the start on rolling maps falls from 34 to
9 km². In the desert it makes little difference.

**In the browser** (seed 3, WASM under Node): 776 ms rolling, 995 alpine, 714 desert, 600 coast. The
first, coarsest pass alone takes 115 to 180 ms. That is the natural live preview while a slider
moves, with the full map worked out when it stops.

## Outside the map

Today the page invents this land (`web/src/relief-beyond.ts`, `scenery/hills.ts`,
`scenery/river.ts`) from the heights at the edge. In the prototype it comes from the sim:

- **Width.** 5 km past the edge at 16 m, then out to 22 km at 256 m, where fog has hidden it. The page's
  outer mesh also needed finer rings to show the shapes.
- **What crosses the edge.** Rivers, coasts and ranges carry on in the pictures. No square shows from
  above. Snow, rock, forest and fields follow from height, slope and climate, so the page's existing
  rules cover the wider land. The map's bounds do not change.
- **Cost.** It is made on the way to the map, so its time is in the figures above. Heights to
  the page grow from 254,016 to 1,276,900 points (0.5 to 2.6 MB), plus 42,025 far points
  (0.17 MB as sent). WASM memory grew to at most 63 MB over four maps in a row. A 2 km fine margin
  would send about 1.1 MB; I have not looked at that in the game.

**Saves and links.** Store the seed, the settings and a generator version, and make the land again
on opening. Inside and outside then always match, and a link carries almost nothing for land. It
needs a `SAVE_VERSION` bump and no migration. Two consequences: opening a town costs the generation
time, and changing the generator later breaks saves unless the old version is kept. Storing
heights as now also works: the prototype's map packs to 176 to 293 KB, or 234,000 to 391,000
of a link's 1,000,000 characters, but the outside would still have to be made again to match it.

## Other approaches

| Approach | Verdict |
|---|---|
| Stream power and creep | Recommended. Prototyped. |
| Raindrop erosion (Beyer 2015) | A finishing step. It helps alpine ridges and saws desert cliffs into teeth. On rolling and coastal hills it raised gentle land by 5 to 6 points and adds fine gullies, so it is worth another look. About 200 ms. Prototyped. |
| Rivers first (Génevaux 2013) | Not built. It draws a river network, then land to fit. That gives the most natural rivers, and replaces the water code that promises a playable start. |
| Rivers from drainage | Not built. The prototype already knows how much land drains through each point, so drawing its larger streams as creeks is the cheaper route to more water. |
| Thermal (talus) erosion | Not built. A cap on rock slope inside the river step does part of that job. |
| Slope-limited creep | Not built. It would keep straighter flanks and sharper crests than plain creep. |
| Analytical erosion (Tzathas 2024) | Read only. Could cut the time if 0.6 to 1.0 s is too slow. |

**Would rivers from drainage be clearly better?** For looks, yes: today's river ignores the hills and
some of its loops look drawn. For the first step, no: it reopens bridges, pumps and the start
site. I would do it second.

Sources: [Cordonnier et al. 2016](https://cs.purdue.edu/homes/bbenes/papers/Cordonier16CGF.pdf),
[Génevaux et al. 2013](https://cs.purdue.edu/homes/bbenes/papers/Genevaux13ToG.pdf),
[Tzathas et al. 2024](https://www-sop.inria.fr/members/Guillaume.Cordonnier/publications/2024/analytical-erosion/index.html),
Braun and Willett 2013 (the solver), Barnes et al. 2014 (filling pits). The prototype is written from
the papers, with no code copied and no dependency added.

Repositories, licences checked: mapgen4 (Apache-2.0), H-Schott/StreamPowerErosion,
SebLague/Hydraulic-Erosion, dandrino/terrain-erosion-3-ways and henrikglass/erodr (all MIT) could be
used. fastscapelib and richdem are GPL-3.0, so reading only. weigert's SimpleHydrology and
soilmachine show no licence, so no use.

## AI diffusion

This is a different thing from soil diffusion: an image model that has learned what terrain looks
like. I read about [Terrain Diffusion](https://github.com/xandergos/terrain-diffusion)
([paper](https://arxiv.org/abs/2512.08309)) and did not run it, so there is no comparison picture.

- **Detail.** Its [finer model](https://huggingface.co/xandergos/terrain-diffusion-30m) makes a
  point every 30 m, against our 16. Our whole map is about 267 of its points across, so we would
  still have to add the detail a street sees.
- **Size.** The weights are 1.14 GB.
- **Speed.** The paper reports 1.7 s for a first 512-point tile on an RTX 3090 Ti, using 2.2 GB of
  video memory. The README calls Macs CPU-only and CPUs much slower. I found no browser
  version, and that download rules one out for a game opened from a link.
- **Same land everywhere.** A seed repeats on one machine. Graphics cards round differently (guess:
  enough to matter), so towns would have to store heights and command logs could not use a seed.
- **Control.** A coarse sketch steers it. Nothing promises a level start or enough buildable land, so
  we would check, retry and reshape as we do now.
- **Licence.** Code and weights are marked MIT. The paper says it trained on MERIT DEM, WorldClim and
  ETOPO1. [MERIT](https://global-hydrodynamics.github.io/MERIT_DEM/) is offered under CC BY-NC 4.0
  or ODbL, and [WorldClim](https://aiinagriculture.org/datasets/worldclim/) is reported as
  non-commercial without permission. Whether that reaches the weights or their output is unsettled,
  so ready-made heightmaps from it should not ship until someone has cleared it.

Real elevation data under an open licence would serve as a tuning reference with fewer questions.

## What still looks wrong

- Rolling hills look lumpy from above, with short, similar spurs.
- Some alpine lakes sit inside a ring of ridge, like a crater.
- Desert mesas are clear from above and faint in the game, where top and plain share one sand colour.
  That is a job for the page's colours.
- Far alpine land is nearly all white, because the snow line suits the map's own heights. The
  distant skyline on rolling and desert maps is flatter than today's.
- Forest still changes from single trees to clumps near the map's edge, as it does today.
- River loops are today's and do not fit the valleys.

## What integrating would touch

- **`land/kind.rs`, `custom.rs`, `slopes.rs`**: `slopes::raise` goes. Wait for `craggy-coasts`, which
  changes the same files; its sea cliffs need fitting to the new hills.
- **Sliders**: relief sets peak and cover, cliffs sets rock and creep, warmth and lushness set creep
  and beds. The four recipes are fixed points to blend between, and the blends are untested.
- **Classic kinds**: hills and hilly coast change. Flat and river maps could stay level inside, but
  need something chosen for outside.
- **Retries**: water kinds try up to 12 times. Check the water first and raise the land once, or the
  time multiplies.
- **Replays**: those on hilly maps need new `expect` lines and perhaps new road positions.
- **Page**: `land` gains the wide and far heights; `relief-beyond.ts` goes; `scenery/hills.ts` and
  `river.ts` get simpler. The preview needs a coarse and a full answer.
- **Saves**: as above. **ADRs**: one that supersedes parts of 0100 and 0102.

## For the owner to decide

1. Go ahead with worn land and creep as the way hills are made?
2. Is less gentle land on rolling and coastal maps (94 to 72%, 93 to 66%) welcome, or should those
   hills be lower?
3. Is up to a second to make a map fine, with a rough preview while sliders move?
4. Should saves hold the seed (small, tied to the generator) or heights?
5. Rivers from drainage next, or leave the water as it is?
