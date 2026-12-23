// The worker's undo and redo messages (ADR 0051): it asks the sim and sends what the sim says.
import type { Sim } from './pkg/sim_wasm';
import type { FromWorker, HistoryCommand, HistoryStatus, StepKind } from './protocol';

type Post = (msg: FromWorker, transfer?: Transferable[]) => void;

/** What undo and redo would do now, for the frame. */
export function readHistory(s: Sim): HistoryStatus {
  const v = s.history_view();
  const out: HistoryStatus = {
    undo: (v.undo as StepKind | undefined) ?? null,
    redo: (v.redo as StepKind | undefined) ?? null,
    undoRefund: v.undo_refund ?? null,
    redoCost: v.redo_cost ?? null,
    redoAffordable: v.redo_affordable,
  };
  v.free();
  return out;
}

/** Handles an undo, redo or preview; true if it changed the city. */
export function historyCommand(
  s: Sim | undefined,
  msg: HistoryCommand,
  ready: boolean,
  post: Post,
): boolean {
  const hover = msg.type === 'previewHistory';
  const redo = hover ? msg.redo : msg.type === 'redo';
  // `[ok, four list lengths, the lists, clearance…]`.
  const data = s?.history_preview(redo) ?? new Float32Array(5);
  let at = 5;
  const [remove, restore, zones, closing] = [...data.subarray(1, 5)].map((n) => {
    at += n;
    return data.slice(at - n, at);
  });
  const clearance = data.slice(at);
  // Check and execute in one worker turn: a tick between two presses can change the loss.
  // Below 0 a placed piece is in the way (ADR 0085): the answer says which.
  if (hover || clearance[0] < 0 || unseen(clearance, msg.shown)) {
    post(
      {
        type: 'historyPreview',
        redo,
        ok: data[0] === 1,
        remove,
        restore,
        zones,
        closing,
        clearance,
        ...(hover ? { revision: msg.revision } : { revision: 0, keyId: msg.id }),
      },
      [remove, restore, zones, closing, clearance].map((l) => l.buffer),
    );
    return false;
  }
  const ok = !!s && ready && (msg.type === 'undo' ? s.undo() : s.redo());
  post({ type: 'historyResult', id: msg.id, ok });
  return ok;
}

/** Whether `losses` has a building or crossing that `shown` has not, both `[count, n, x0, y0, …]`. */
export function unseen(losses: Float32Array, shown: Float32Array = new Float32Array()) {
  const seen = new Set(footprints(shown));
  return footprints(losses).some((b) => !seen.has(b));
}

function footprints(list: Float32Array): string[] {
  const out = [];
  for (let i = 1; i < list.length; i += 1 + 2 * list[i])
    out.push(list.subarray(i + 1, i + 1 + 2 * list[i]).join());
  return out;
}
