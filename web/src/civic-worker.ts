// The worker's fire, school and bus messages together (ADR 0053, 0055, 0069): placed service
// buildings the worker asks the sim about and reports as the sim says.
import { FireSender } from './fire-worker';
import type { Sim } from './pkg/sim_wasm';
import type { FromWorker, ParkCommand, SchoolCommand, ToWorker, TransitCommand } from './protocol';
import { TransitSender } from './transit-worker';

type Post = (msg: FromWorker, transfer?: Transferable[]) => void;
type CivicCommand =
  | Extract<ToWorker, { type: 'placeStation' | 'previewStation' | 'setFires' }>
  | Extract<ToWorker, { type: 'setUnits' }>
  | Extract<TransitCommand, { type: 'placeStop' | 'previewStop' | 'setFare' }>
  | ParkCommand
  | SchoolCommand;

export class CivicSender {
  private readonly fire: FireSender;
  private readonly transit: TransitSender;
  private readonly post: Post;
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
    const version = s.schools_version();
    if (version === this.schoolsSent) return;
    this.schoolsSent = version;
    const schools = s.schools();
    this.post({ type: 'schools', schools }, [schools.buffer]);
  }

  /** Handles a fire, school or bus stop command; true if it changed the city. */
  command(s: Sim | undefined, msg: CivicCommand, ready: boolean): boolean {
    if (msg.type === 'placeStop' || msg.type === 'previewStop' || msg.type === 'setFare')
      return this.transit.command(s, msg, ready);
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
