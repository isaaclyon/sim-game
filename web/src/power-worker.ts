// The worker's power messages (ADR 0041, 0073): it asks the sim and sends what the sim says.
import type { Sim } from './pkg/sim_wasm';
import type { FromWorker, ToWorker } from './protocol';

type Post = (msg: FromWorker, transfer?: Transferable[]) => void;

/** Power changes with growth and battery levels, so it is coalesced like buildings. */
const INTERVAL_MS = 250;

export class PowerSender {
  private sent = -1;
  private sentAt = -Infinity;
  private readonly post: Post;

  constructor(post: Post) {
    this.post = post;
  }

  /** A new city: send everything again. */
  reset() {
    this.sent = -1;
    this.sentAt = -Infinity;
  }

  /** Sends `power` when plants, lines, grids, output, battery levels or who has power changed. */
  sendIfChanged(s: Sim, force = false) {
    const version = s.power_version();
    if (version === this.sent) return;
    const now = performance.now();
    if (!force && now - this.sentAt < INTERVAL_MS) return;
    this.sent = version;
    this.sentAt = now;
    const plants = s.plant_snapshot();
    const lines = s.line_snapshot();
    const buildings = s.power_buildings();
    this.post({ type: 'power', plants, lines, buildings }, [
      plants.buffer,
      lines.buffer,
      buildings.buffer,
    ]);
  }
}

type LineCommand<T> = Extract<ToWorker, { type: T }>;

/** What the sim plans for a line: its snapped ends, empty where refused, and its price. */
function planLine(sim: Sim | undefined, m: { ax: number; ay: number; bx: number; by: number }) {
  const data = sim?.line_preview(m.ax, m.ay, m.bx, m.by) ?? new Float32Array();
  const [length = 0, cost = 0, pays = 1] = data.subarray(6);
  return { ends: data.slice(0, 6), length, cost, affordable: pays === 1 };
}

export function previewLine(sim: Sim | undefined, msg: LineCommand<'previewLine'>, post: Post) {
  const plan = planLine(sim, msg);
  post({ type: 'linePreview', ...plan, revision: msg.revision }, [plan.ends.buffer]);
}

/** Builds a line and says where it ends; true if it was built. */
export function buildLine(
  sim: Sim | undefined,
  msg: LineCommand<'buildLine'>,
  ready: boolean,
  post: Post,
): boolean {
  // Planned first: once it stands, the same line is a duplicate and has no plan.
  const { ends, affordable } = planLine(sim, msg);
  const built = ready && !!sim?.build_line(msg.ax, msg.ay, msg.bx, msg.by);
  post({ type: 'lineBuilt', id: msg.id, end: built ? [ends[3], ends[4]] : null, affordable });
  return built;
}
