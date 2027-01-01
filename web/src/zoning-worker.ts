// Zoning messages, worker side: only passes them to the sim and its answers back (ADR 0083).
import type { Sim } from './pkg/sim_wasm';
import { type FromWorker, Zone, type ZoningCommand } from './protocol';

type Post = (msg: FromWorker, transfer?: Transferable[]) => void;
type Preview = Extract<ZoningCommand, { type: 'previewZones' }>;
type Sweep = Extract<ZoningCommand, { type: 'sweepZone' }>;
/** Lots can change all the time as a town grows, and the grid's colours are large. */
const INTERVAL_MS = 250;

/** Applies a drag's release, or refuses it if it would demolish what the page has not shown. The
 * check and the edit see the same city. Returns whether anything changed. */
export function sweepZones(sim: Sim, msg: Sweep, post: Post): boolean {
  const path = new Float32Array(msg.path);
  if (msg.zone === Zone.Agriculture) return sim.farm(msg.pick, path);
  const gone = footprints(ask(sim, msg).gone);
  const shown = new Set(footprints(msg.gone ?? new Float32Array()));
  if (gone.some((b) => !shown.has(b))) {
    post({ type: 'zoneRefused', demolished: gone.length });
    return false;
  }
  return sim.sweep_zone(msg.pick, path, msg.zone);
}

/** Each building of a `[height, n, x0, y0, …]` list, as text to compare. */
function footprints(list: Float32Array): string[] {
  const out = [];
  for (let i = 0; i < list.length; ) {
    const end = i + 2 + 2 * list[i + 1];
    out.push(list.subarray(i + 2, end).join());
    i = end;
  }
  return out;
}

export function previewZones(sim: Sim | undefined, msg: Preview, post: Post) {
  if (msg.zone === Zone.Agriculture && sim) {
    const farm = sim.farm_preview(msg.pick, new Float32Array(msg.path));
    const rings: number[] = [];
    for (let i = 3; i < farm.length; i += 8) rings.push(4, ...farm.subarray(i, i + 8));
    const none = new Float32Array();
    post({
      type: 'zonePreview',
      revision: msg.revision,
      farm,
      outlines: new Float32Array(rings),
      changes: none,
      gone: none,
      closing: none,
      roads: none,
    });
    return;
  }
  const lists = ask(sim, msg);
  const buffers = Object.values(lists).map((l) => l.buffer);
  post({ type: 'zonePreview', revision: msg.revision, ...lists }, buffers);
}

function ask(sim: Sim | undefined, msg: Preview | Sweep) {
  const path = new Float32Array(msg.path);
  const all = sim?.zone_preview(msg.pick, path, msg.zone) ?? new Float32Array(5);
  // Five lengths, then the five lists.
  let at = 5;
  const [outlines, changes, closing, gone, roads] = [0, 1, 2, 3, 4].map((k) => {
    at += all[k];
    return all.slice(at - all[k], at);
  });
  return { outlines, changes, closing, gone, roads };
}

/** Sends the zone grid, the lots and their colours when they change. */
export class ZoneSender {
  private readonly post: Post;
  private zones = -1;
  private lots = -1;
  private farmland: Float32Array = new Float32Array();
  private farmTime = -Infinity;
  private sentAt = -Infinity;

  constructor(post: Post) {
    this.post = post;
  }

  /** Another city: send everything again. */
  reset() {
    this.zones = this.lots = -1;
    this.farmTime = -Infinity;
    this.sentAt = -Infinity;
  }

  /** Growth may wait a moment; `force` sends at once, after an edit or on pause. */
  sendIfChanged(s: Sim, force = false) {
    const time = performance.now();
    if (force || time - this.farmTime >= 1000) {
      const fields = s.fields();
      if (
        this.farmTime === -Infinity ||
        fields.length !== this.farmland.length ||
        fields.some((v, i) => v !== this.farmland[i])
      ) {
        this.farmland = fields;
        this.post({ type: 'fields', fields });
      }
      this.farmTime = time;
    }
    const [zones, lots] = [s.zones_version(), s.lots_version()];
    const [zonesNew, lotsNew] = [zones !== this.zones, lots !== this.lots];
    if (!zonesNew && !lotsNew) return;
    const now = performance.now();
    if (!force && now - this.sentAt < INTERVAL_MS) return;
    this.sentAt = now;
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
