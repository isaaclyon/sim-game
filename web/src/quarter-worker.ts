// The worker's side of laying out a quarter (ADR 0108): it asks the sim and passes its answers on.
import type { Sim } from './pkg/sim_wasm';
import type { FromWorker, QuarterCommand, QuarterPreview, QuarterRefusal } from './protocol';

type Post = (msg: FromWorker, transfer?: Transferable[]) => void;

/** Answers either message. Returns whether anything was built. */
export function quarterCommand(sim: Sim | undefined, msg: QuarterCommand, post: Post): boolean {
  const plan = preview(sim, msg);
  const { revision } = msg;
  // The same plan at the same price: the check and the edit see the same city.
  const same = msg.type === 'layOut' && plan.refusal === 0 && plan.cost === msg.cost;
  if (same && sim?.lay_out(msg.kind, new Float32Array(msg.outline), msg.seed)) {
    post({ type: 'quarterBuilt', revision });
    return true;
  }
  post(plan, [plan.roads.buffer, plan.zones.buffer]);
  return false;
}

function preview(sim: Sim | undefined, msg: QuarterCommand): QuarterPreview {
  const all = sim?.quarter_draft(msg.kind, new Float32Array(msg.outline), msg.seed);
  const [refusal, cost, affordable, length, roads, zones] = all ?? [1, 0, 0, 0, 0, 0];
  const at = 7;
  return {
    type: 'quarterPreview',
    revision: msg.revision,
    refusal: refusal as QuarterRefusal,
    cost,
    affordable: affordable === 1,
    length,
    roads: all?.slice(at, at + roads) ?? new Float32Array(),
    zones: all?.slice(at + roads, at + roads + zones) ?? new Float32Array(),
    retry: msg.type === 'layOut',
  };
}
