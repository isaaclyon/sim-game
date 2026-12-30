// Makes the maps the New town page shows (ADR 0103). A worker of its own, as making a map takes up to
// a second and the town in play runs on behind the menu; the page starts and closes it.
import { decodeClimate, encodeSettings } from './land-worker';
import init, { MapSketch } from './pkg/sim_wasm';
import type { MapPreview, PreviewMap } from './protocol-land.ts';

/** The game's maps, in blocks each way. */
const MAP = 60;

const loading = init();

self.onmessage = async (e: MessageEvent<PreviewMap>) => {
  await loading;
  const { map, seed, settings, rev, rough = false } = e.data;
  const sketch = settings
    ? MapSketch.of_custom(encodeSettings(settings), seed, MAP, MAP, rough)
    : MapSketch.of_map(map, seed, MAP, MAP, rough);
  const [river, heights] = [sketch.river_outline(), sketch.heights()];
  const bounds = [...sketch.bounds()] as MapPreview['bounds'];
  // The land decides where the road runs, so a rough map would show it in the wrong place.
  const road = rough ? new Float32Array() : sketch.outside_road();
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
  };
  self.postMessage(answer, { transfer: [river.buffer, heights.buffer] });
};
