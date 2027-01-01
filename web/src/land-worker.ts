// Sends the river once per city, and the roads and their bridges when they change (ADR 0074).
// Worker side: only passes on the WASM answers.
import type { Sim } from './pkg/sim_wasm';
import {
  type BridgeDraft,
  type Climate,
  type FromWorker,
  type LandRefusal,
  type MapSettings,
  TEMPERATE,
} from './protocol';
import { OUTSIDE_ROAD } from './protocol-designs';

type Post = (msg: FromWorker, transfer?: Transferable[]) => void;
type Bounds = [number, number, number, number];

export const encodeSettings = (s: MapSettings) =>
  new Uint8Array([
    s.water,
    s.shoreline,
    s.lakes,
    s.relief,
    s.cliffs,
    s.forest,
    s.warmth,
    s.lushness,
    s.agriculture,
  ]);

export const decodeClimate = (c: Uint8Array): Climate =>
  c.length >= 3 ? { warmth: c[0], lushness: c[1], forest: c[2] } : TEMPERATE;

export class LandSender {
  private readonly post: Post;
  private landSent = false;
  private roads = '';

  constructor(post: Post) {
    this.post = post;
  }

  /** Another city: send everything again. */
  reset() {
    this.landSent = false;
    this.roads = '';
  }

  sendIfChanged(s: Sim) {
    if (!this.landSent) {
      this.landSent = true;
      const river = s.river_outline();
      const heights = s.land_heights();
      const climate = decodeClimate(s.land_climate());
      const beyond = {
        frames: s.beyond_frames(),
        heights: s.beyond_heights(),
        water: s.beyond_water(),
      };
      const edges = s.land_edges();
      const firstStreet = s.first_street();
      const tails = s.outside_tails();
      const streams = s.streams();
      const rocky = s.rocky_shore();
      const rail = { line: s.rail_line(), bridges: s.rail_bridges() };
      const old = { lines: s.old_lines(), fields: s.old_fields() };
      this.post(
        {
          type: 'land',
          river,
          rocky,
          edges,
          heights,
          climate,
          beyond,
          firstStreet,
          tails,
          streams,
          old,
          rail,
        },
        [river.buffer, rocky.buffer, heights.buffer, beyond.heights.buffer, streams.buffer],
      );
    }
    const version = `${s.roads_version()} ${s.rail_version()}`;
    if (version === this.roads) return;
    this.roads = version;
    const tails = tailSegments(s.outside_tails());
    const n = tails.length / 5;
    const segments = joined(s.road_segments(), tails);
    const mouths = joined(s.road_mouths(), new Float32Array(2 * n));
    const [bays, bridges] = [joined(s.road_bays(), new Float32Array(3 * n)), s.bridges()];
    const bounds = [...s.bounds()] as Bounds;
    const stations = s.rail_stations();
    this.post({ type: 'roads', segments, mouths, bays, bridges, bounds, stations }, [
      segments.buffer,
      mouths.buffer,
      bays.buffer,
      bridges.buffer,
    ]);
  }
}

function joined(a: Float32Array, b: Float32Array): Float32Array {
  const out = new Float32Array(a.length + b.length);
  out.set(a);
  out.set(b, a.length);
  return out;
}

/** What is seen of the road from outside past where its cars come and go, as `segments`. */
function tailSegments(tails: Float32Array): Float32Array {
  const out: number[] = [];
  for (let i = 0; i < tails.length; i += 1 + 2 * tails[i])
    for (let k = i + 1; k < i + 2 * tails[i] - 1; k += 2)
      out.push(...tails.subarray(k, k + 4), OUTSIDE_ROAD);
  return new Float32Array(out);
}

/** What the land makes of the road through raw draft points. */
export function bridgeDraft(sim: Sim | undefined, raw: Float32Array, cls: number): BridgeDraft {
  const d = sim?.draft_bridges(raw, cls) ?? new Float32Array(2);
  return { refusal: (d[0] ?? 0) as LandRefusal, cost: d[1] ?? 0, bridges: d.slice(2) };
}
