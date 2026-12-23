// Zoning messages, worker side: only passes them to the sim and its answers back (ADR 0083).
import type { Sim } from './pkg/sim_wasm';
import type { FromWorker, ZoningCommand } from './protocol';

type Post = (msg: FromWorker, transfer?: Transferable[]) => void;
type Preview = Extract<ZoningCommand, { type: 'previewZones' }>;

export function previewZones(sim: Sim | undefined, msg: Preview, post: Post) {
  const path = new Float32Array(msg.path);
  const all = sim?.zone_preview(msg.pick, path, msg.zone) ?? new Float32Array(5);
  // Five lengths, then the five lists.
  let at = 5;
  const [outlines, changes, closing, gone, roads] = [0, 1, 2, 3, 4].map((k) => {
    at += all[k];
    return all.slice(at - all[k], at);
  });
  const lists = { outlines, changes, closing, gone, roads };
  const buffers = Object.values(lists).map((l) => l.buffer);
  post({ type: 'zonePreview', revision: msg.revision, ...lists }, buffers);
}

/** Sends the zone grid, the lots and their colours when they change. */
export class ZoneSender {
  private readonly post: Post;
  private zones = -1;
  private lots = -1;

  constructor(post: Post) {
    this.post = post;
  }

  /** Another city: send everything again. */
  reset() {
    this.zones = this.lots = -1;
  }

  sendIfChanged(s: Sim) {
    const [zones, lots] = [s.zones_version(), s.lots_version()];
    const [zonesNew, lotsNew] = [zones !== this.zones, lots !== this.lots];
    if (!zonesNew && !lotsNew) return;
    this.zones = zones;
    this.lots = lots;
    if (zonesNew) {
      const cells = s.zone_cells();
      const [x0, y0, cell, cols, rows] = s.zone_layout();
      this.post({ type: 'zones', cells, layout: [x0, y0, cell, cols, rows] }, [cells.buffer]);
    }
    if (lotsNew) {
      const rings = s.lot_outlines();
      this.post({ type: 'lots', rings }, [rings.buffer]);
    }
    const [loose, ofLots] = [s.loose_zones(), s.lot_zones()];
    this.post({ type: 'zoneColors', loose, lots: ofLots }, [loose.buffer, ofLots.buffer]);
  }
}
