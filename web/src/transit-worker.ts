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
    const vias = s.bus_vias();
    this.post({ type: 'transit', stops, routes, vias }, [stops.buffer, routes.buffer, vias.buffer]);
  }

  /** Handles a stop command; true if it changed the city. */
  command(
    s: Sim | undefined,
    msg: Extract<TransitCommand, { type: 'placeStop' | 'previewStop' | 'setFare' }>,
    ready: boolean,
  ): boolean {
    if (msg.type === 'setFare') return ready && !!s?.set_fare(msg.fare);
    const { x, y } = msg;
    const via = msg.via === true && msg.line !== null;
    const there = via ? undefined : s?.line_at(x, y);
    const line = msg.line ?? s?.free_line() ?? 0;
    const closes = there === msg.line && !!s?.first_stop_at(line, x, y);
    if (msg.type === 'previewStop') {
      const data = s?.stop_preview(line, x, y, via) ?? new Float32Array();
      const outline =
        there === undefined
          ? data.slice(7, 7 + data[3])
          : (s?.bulldoze_preview(x, y) ?? new Float32Array());
      const rest = there === undefined ? data.subarray(7 + data[3]) : new Float32Array();
      const [way, walk] = [rest.slice(0, rest.length - data[6]), rest.slice(rest.length - data[6])];
      const ok = data[0] === 1 || there !== undefined;
      const affordable = data[1] === 1 || there !== undefined;
      this.post(
        {
          type: 'stopPreview',
          outline,
          ok,
          affordable,
          revision: msg.revision,
          joins: there ?? null,
          closes,
          unreachable: data[2] === 1,
          uncrossed: data[2] === 2,
          way,
          walk,
          start: data[4],
          end: data[5],
        },
        [outline.buffer, way.buffer, walk.buffer],
      );
      return false;
    }
    const placed =
      there === undefined &&
      ready &&
      !!(via ? s?.place_via(line, x, y) : s?.place_stop(line, x, y));
    this.post({ type: 'stopPlaced', finished: closes, line: placed ? line : (there ?? null) });
    return placed;
  }
}
