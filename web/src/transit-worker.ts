// The worker's bus messages (ADR 0069): it asks the sim and sends what the sim says.
import type { Sim } from './pkg/sim_wasm';
import type { FromWorker, TransitCommand } from './protocol';

type Post = (msg: FromWorker, transfer?: Transferable[]) => void;

export class TransitSender {
  private sent = '';
  private readonly post: Post;

  constructor(post: Post) {
    this.post = post;
  }

  /** A new city: send everything again. */
  reset() {
    this.sent = '';
  }

  /** Lines change only with an edit or a road, so they are never held back. */
  sendIfChanged(s: Sim) {
    const key = [s.roads_version(), s.transit_version()].join();
    if (key === this.sent) return;
    this.sent = key;
    const stops = s.bus_stops();
    const routes = s.bus_routes();
    this.post({ type: 'transit', stops, routes }, [stops.buffer, routes.buffer]);
  }

  /** Handles a stop command; true if it changed the city. */
  command(
    s: Sim | undefined,
    msg: Extract<TransitCommand, { type: 'placeStop' | 'previewStop' }>,
    ready: boolean,
  ): boolean {
    const { x, y } = msg;
    const there = s?.line_at(x, y);
    const line = msg.line ?? s?.free_line() ?? 0;
    if (msg.type === 'previewStop') {
      const data = s?.stop_preview(line, x, y) ?? new Float32Array();
      const outline = there === undefined ? data.slice(2) : (s?.bulldoze_preview(x, y) ?? data);
      const ok = data[0] === 1 || there !== undefined;
      const { revision } = msg;
      const answer = { outline, ok, affordable: data[1] === 1, revision };
      this.post({ type: 'stopPreview', ...answer, joins: there ?? null }, [outline.buffer]);
      return false;
    }
    const placed = there === undefined && ready && !!s?.place_stop(line, x, y);
    this.post({ type: 'stopPlaced', line: placed ? line : (there ?? null) });
    return placed;
  }
}
