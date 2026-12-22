// The worker's power message (ADR 0041, 0073): it asks the sim and sends what the sim says.
import type { Sim } from './pkg/sim_wasm';
import type { FromWorker } from './protocol';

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
