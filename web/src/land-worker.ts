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
  ]);

export const decodeClimate = (c: Uint8Array): Climate =>
  c.length >= 3 ? { warmth: c[0], lushness: c[1], forest: c[2] } : TEMPERATE;

export class LandSender {
  private readonly post: Post;
  private landSent = false;
  private roads = -1;

  constructor(post: Post) {
    this.post = post;
  }

  /** Another city: send everything again. */
  reset() {
    this.landSent = false;
    this.roads = -1;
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
      this.post({ type: 'land', river, edges: s.land_edges(), heights, climate, beyond }, [
        river.buffer,
        heights.buffer,
        beyond.heights.buffer,
      ]);
    }
    const version = s.roads_version();
    if (version === this.roads) return;
    this.roads = version;
    const segments = s.road_segments();
    const [mouths, bays, bridges] = [s.road_mouths(), s.road_bays(), s.bridges()];
    const bounds = [...s.bounds()] as Bounds;
    this.post({ type: 'roads', segments, mouths, bays, bridges, bounds }, [
      segments.buffer,
      mouths.buffer,
      bays.buffer,
      bridges.buffer,
    ]);
  }
}

/** What the land makes of the road through raw draft points. */
export function bridgeDraft(sim: Sim | undefined, raw: Float32Array, cls: number): BridgeDraft {
  const d = sim?.draft_bridges(raw, cls) ?? new Float32Array(2);
  return { refusal: (d[0] ?? 0) as LandRefusal, cost: d[1] ?? 0, bridges: d.slice(2) };
}
