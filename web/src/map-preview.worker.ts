// Makes the maps the New town page shows (ADR 0103). A worker of its own, as making a map takes up to
// a second and the town in play runs on behind the menu; the page starts and closes it.
import { decodeClimate, encodeSettings } from './land-worker';
import init, { MapSketch } from './pkg/sim_wasm';
import { MAP_SIZE, type MapPreview, type PreviewMap } from './protocol-land.ts';

const loading = init();

self.onmessage = async (e: MessageEvent<PreviewMap>) => {
  await loading;
  const { map, seed, settings, connections, rev, rough = false } = e.data;
  const { cols, rows } = MAP_SIZE;
  const sketch = settings
    ? MapSketch.of_custom(encodeSettings(settings), seed, cols, rows, rough)
    : MapSketch.of_map(map, seed, cols, rows, rough);
  const [river, heights] = [sketch.river_outline(), sketch.heights()];
  const bounds = [...sketch.bounds()] as MapPreview['bounds'];
  // The land decides where roads and farms lie, so a rough map would show them in the wrong place.
  if (!rough) sketch.plan_fields(settings?.agriculture ?? e.data.agriculture ?? 35, connections);
  const [road, old, rail] = [sketch.outside_road(), sketch.old_lines(), sketch.rail_line()];
  const climate = decodeClimate(sketch.climate());
  const streams = sketch.streams();
  sketch.free();
  const answer: MapPreview = {
    type: 'mapPreview',
    map,
    seed,
    rev,
    rough,
    river,
    bounds,
    heights,
    climate,
    road,
    streams,
    old,
    rail,
  };
  self.postMessage(answer, { transfer: [river.buffer, heights.buffer] });
};
