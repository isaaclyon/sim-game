// The land the sim makes, as the page is sent it (`land` in protocol-land.ts), for tests of drawing it.
import { readFileSync } from 'node:fs';
import { initSync, MapSketch, Sim } from '../src/pkg/sim_wasm.js';
import { setRelief } from '../src/relief.ts';
import { River } from '../src/scenery/river.ts';

let ready = false;

/** A map of the game's size: `map` a `MapKind`, or eight settings. */
export function realLand(map, seed) {
  if (!ready)
    initSync({ module: readFileSync(new URL('../src/pkg/sim_wasm_bg.wasm', import.meta.url)) });
  ready = true;
  const sim =
    typeof map === 'number'
      ? Sim.on_map(map, seed, 60, 60)
      : Sim.on_custom(new Uint8Array(map), seed, 60, 60);
  const outline = sim.river_outline();
  const edges = sim.land_edges();
  const heights = sim.land_heights();
  const beyond = {
    frames: sim.beyond_frames(),
    heights: sim.beyond_heights(),
    water: sim.beyond_water(),
  };
  const rocky = sim.rocky_shore();
  sim.free();
  setRelief(heights, edges, beyond, 3000);
  const river = outline.length ? new River(outline, edges, beyond.water, rocky) : null;
  const sketch = MapSketch.of_map(0, 0, 60, 60, true);
  const bounds = sketch.bounds();
  sketch.free();
  return { bounds, outline, edges, heights, beyond, river };
}
