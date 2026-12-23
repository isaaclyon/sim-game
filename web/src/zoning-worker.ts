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
