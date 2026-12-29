// Sends the river once per city, and the roads and their bridges when they change (ADR 0074).
// Worker side: only passes on the WASM answers.
import { Sim } from './pkg/sim_wasm';
import type { BridgeDraft, FromWorker, LandRefusal, MapKind } from './protocol';

type Post = (msg: FromWorker, transfer?: Transferable[]) => void;
type Bounds = [number, number, number, number];
/** The game's maps, in blocks each way. */
const MAP = 60;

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
      this.post({ type: 'land', river, edges: s.land_edges(), heights }, [
        river.buffer,
        heights.buffer,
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

  preview(map: MapKind, seed: number) {
    const d = Sim.map_preview(map, seed, MAP, MAP);
    const river = d.slice(4);
    const bounds = [...d.subarray(0, 4)] as Bounds;
    const heights = Sim.map_heights(map, seed, MAP, MAP);
    this.post({ type: 'mapPreview', map, seed, river, bounds, heights }, [
      river.buffer,
      heights.buffer,
    ]);
  }
}

/** What the land makes of the road through raw draft points. */
export function bridgeDraft(sim: Sim | undefined, raw: Float32Array, cls: number): BridgeDraft {
  const d = sim?.draft_bridges(raw, cls) ?? new Float32Array(2);
  return { refusal: (d[0] ?? 0) as LandRefusal, cost: d[1] ?? 0, bridges: d.slice(2) };
}
