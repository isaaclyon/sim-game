// What moves, sent after every step of the sim. Re-exported from `protocol.ts`.
import type { Stats } from './protocol.ts';
import type { HistoryStatus } from './protocol-history.ts';
import type { RailFrame } from './protocol-rail.ts';

/**
 * `agents` is `[x, y, heading, speedRatio, kind]` per agent id (`AGENT_STRIDE`); speedRatio
 * < 0 means hidden; kind is an `AgentKind` (ADR 0026, 0053). `signals` is `[x, y, heading, state]`
 * per signalised approach (0 red, 1 green, 2 protected-left). `history` is undo/redo (ADR 0051).
 * Return replaced agent buffers with `spareAgents`.
 */
export interface FrameMessage {
  type: 'frame';
  agents: Float32Array;
  signals: Float32Array;
  /** [x, y, heading, half width, car green, walk] per mid-block crossing (ADR 0088). */
  crosswalks: Float32Array;
  rail: RailFrame;
  stats: Stats;
  history: HistoryStatus;
  tickMs: number;
}
