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
  if (msg.type === 'previewHistory' || msg.confirmed !== undefined) {
    const hover = msg.type === 'previewHistory';
    const redo = hover ? msg.redo : msg.type === 'redo';
    const data = s?.history_preview(redo) ?? new Float32Array(3);
    const split = 3 + data[1];
    const end = split + data[2];
    const count = data[end] ?? 0;
    // Check and execute in one worker turn. A tick between two presses can change the loss.
    // Below 0 a placed piece is in the way (ADR 0085): the answer says which.
    if (hover || (count !== 0 && count !== msg.confirmed)) {
      const remove = data.slice(3, split),
        restore = data.slice(split, end),
        clearance = data.slice(end);
      post(
        {
          type: 'historyPreview',
          redo,
          ok: data[0] === 1,
          remove,
          restore,
          clearance,
          ...(hover ? { revision: msg.revision } : { revision: 0, keyId: msg.id }),
        },
        [remove.buffer, restore.buffer, clearance.buffer],
      );
      return false;
    }
  }
  const ok = !!s && ready && (msg.type === 'undo' ? s.undo() : s.redo());
  post({ type: 'historyResult', id: msg.id, ok });
  return ok;
}
