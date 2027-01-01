// The worker's fire, school and bus messages together (ADR 0053, 0055, 0069): placed service
// buildings the worker asks the sim about and reports as the sim says.
import { FireSender } from './fire-worker';
import type { Sim } from './pkg/sim_wasm';
import type { FromWorker, ParkCommand, SchoolCommand, ToWorker, TransitCommand } from './protocol';
import { TransitSender } from './transit-worker';

type Post = (msg: FromWorker, transfer?: Transferable[]) => void;
type CivicCommand =
  | Extract<ToWorker, { type: 'placeRailStation' | 'previewRailStation' }>
  | Extract<ToWorker, { type: 'placeStation' | 'previewStation' | 'setFires' }>
  | Extract<ToWorker, { type: 'setUnits' }>
  | Extract<TransitCommand, { type: 'placeStop' | 'previewStop' }>
  | ParkCommand
  | SchoolCommand;

/** Who is at which public space is sent at most this often. */
const VISITORS_INTERVAL_MS = 1000;

export class CivicSender {
  private readonly fire: FireSender;
  private readonly transit: TransitSender;
  private readonly post: Post;
  private visitors: Uint32Array | null = null;
  private visitorsAt = -Infinity;
  private parksSent = -1;
  private schoolsSent = -1;

  constructor(post: Post) {
    this.post = post;
    this.fire = new FireSender(post);
    this.transit = new TransitSender(post);
  }

  /** A new city: send everything again. */
  reset() {
    this.fire.reset();
    this.transit.reset();
    this.parksSent = -1;
    this.visitors = null;
    this.visitorsAt = -Infinity;
    this.schoolsSent = -1;
  }

  /** Sends `fire`, `transit` and `schools` when what they show changed. Schools change only with an
   * edit, so they are never held back. */
  sendIfChanged(s: Sim, force = false) {
    this.fire.sendIfChanged(s, force);
    this.transit.sendIfChanged(s);
    const parkVersion = s.parks_version();
    if (parkVersion !== this.parksSent) {
      this.parksSent = parkVersion;
      const parks = s.parks();
      const ids = s.park_ids();
      this.post({ type: 'parks', parks, ids }, [parks.buffer, ids.buffer]);
    }
    this.sendVisitors(s, force);
    const version = s.schools_version();
    if (version === this.schoolsSent) return;
    this.schoolsSent = version;
    const schools = s.schools();
    this.post({ type: 'schools', schools }, [schools.buffer]);
  }

  private sendVisitors(s: Sim, force: boolean) {
    const now = performance.now();
    if (!force && now - this.visitorsAt < VISITORS_INTERVAL_MS) return;
    this.visitorsAt = now;
    const people = s.park_visitors();
    const old = this.visitors;
    if (old?.length === people.length && people.every((v, i) => v === old[i])) return;
    this.visitors = people.slice();
    this.post({ type: 'visitors', people }, [people.buffer]);
  }

  /** Handles a fire, school or bus stop command; true if it changed the city. */
  command(s: Sim | undefined, msg: CivicCommand, ready: boolean): boolean {
    if (msg.type === 'placeStop' || msg.type === 'previewStop')
      return this.transit.command(s, msg, ready);
    if (msg.type === 'placeRailStation') return ready && !!s?.place_rail_station(msg.x, msg.y);
    if (msg.type === 'previewRailStation') {
      const data = s?.rail_station_preview(msg.x, msg.y) ?? new Float32Array();
      const { revision } = msg;
      const outline = data.slice(1);
      this.post({ type: 'railStationPreview', reason: data[0] ?? 1, outline, revision }, [
        outline.buffer,
      ]);
      return false;
    }
    if (msg.type === 'placeCrosswalk') return ready && !!s?.place_crosswalk(msg.x, msg.y);
    if (msg.type === 'previewCrosswalk') {
      const data = s?.crosswalk_preview(msg.x, msg.y) ?? new Float32Array();
      const outline = data.slice(1);
      this.post(
        { type: 'crosswalkPreview', reason: data[0] ?? 1, outline, revision: msg.revision },
        [outline.buffer],
      );
      return false;
    }
    if (msg.type === 'placePark') return ready && !!s?.place_park(msg.kind, msg.x, msg.y);
    if (msg.type === 'previewPark') {
      const data = s?.park_preview(msg.kind, msg.x, msg.y) ?? new Float32Array();
      const outline = data.slice(1);
      this.post({ type: 'parkPreview', reason: data[0] ?? 1, revision: msg.revision, outline }, [
        outline.buffer,
      ]);
      return false;
    }
    if (msg.type === 'previewSchool') {
      const data = s?.school_preview(msg.kind, msg.x, msg.y) ?? new Float32Array();
      const outline = data.slice(2);
      const [ok, affordable] = [data[0] === 1, data[1] === 1];
      const revision = msg.revision;
      this.post({ type: 'schoolPreview', outline, ok, affordable, revision }, [outline.buffer]);
      return false;
    }
    if (msg.type === 'setUnits') return ready && !!s?.set_units(msg.x, msg.y, msg.units);
    if (msg.type !== 'placeSchool') return this.fire.command(s, msg, ready);
    return ready && !!s?.place_school(msg.kind, msg.x, msg.y);
  }
}
