// The worker's data overlay messages (ADR 0057): it asks the sim and sends what the sim says.
import { ParkingSender } from './parking-worker';
import type { Sim } from './pkg/sim_wasm';
import type { FromWorker, ParkingCommand } from './protocol';

type Post = (msg: FromWorker, transfer?: Transferable[]) => void;

/** Cars move every tick; once a real second is enough to read where traffic backs up. */
const TRAFFIC_INTERVAL_MS = 1000;
/** Service gaps change with growth, so they are coalesced like buildings. */
const SERVICES_INTERVAL_MS = 250;
/** Taxes drift as people move and change jobs. */
const TAXES_INTERVAL_MS = 1000;

export class OverlaySender {
  private trafficAt = -Infinity;
  private services = '';
  private servicesAt = -Infinity;
  private schools = '';
  private schoolsAt = -Infinity;
  private taxes: Float32Array | null = null;
  private density: Float32Array | null = null;
  private bustle: Float32Array | null = null;
  private taxesAt = -Infinity;
  private pollutionVersion = -1;
  private pollutionAt = -Infinity;
  private readonly post: Post;
  private readonly parking: ParkingSender;

  constructor(post: Post) {
    this.post = post;
    this.parking = new ParkingSender(post);
  }

  /** A new city: send everything again. */
  reset() {
    this.trafficAt = this.servicesAt = this.schoolsAt = -Infinity;
    this.services = this.schools = '';
    this.taxes = null;
    this.density = null;
    this.bustle = null;
    this.taxesAt = -Infinity;
    this.pollutionVersion = -1;
    this.pollutionAt = -Infinity;
    this.parking.reset();
  }

  /** After ticks; `force` after edits, pause and start, which send at once. */
  send(s: Sim, force = false) {
    const now = performance.now();
    if (force || now - this.trafficAt >= TRAFFIC_INTERVAL_MS) {
      this.trafficAt = now;
      const segments = s.road_traffic();
      this.post({ type: 'traffic', segments }, [segments.buffer]);
      const crowds = s.sidewalks();
      this.post({ type: 'sidewalks', segments: crowds }, [crowds.buffer]);
    }
    const key = [
      s.power_version(),
      s.water_version(),
      s.fire_version(),
      s.lots_version(),
      s.buildings_version(),
      s.fire_gaps_shown(),
    ].join();
    if (key !== this.services && (force || now - this.servicesAt >= SERVICES_INTERVAL_MS)) {
      this.services = key;
      this.servicesAt = now;
      const lots = s.service_gaps();
      this.post({ type: 'services', lots }, [lots.buffer]);
    }
    this.sendSchools(s, force, now);
    this.sendTaxes(s, force, now);
    this.sendPollution(s, force, now);
    this.parking.send(s, force, now);
  }

  private sendPollution(s: Sim, force: boolean, now: number) {
    const version = s.ground_version();
    if (version === this.pollutionVersion) return;
    if (!force && now - this.pollutionAt < TAXES_INTERVAL_MS) return;
    this.pollutionVersion = version;
    this.pollutionAt = now;
    const cells = s.pollution_cells();
    const mood = s.mood_cells();
    const [x0, y0, cell, cols, rows] = s.pollution_layout();
    this.post({ type: 'pollution', cells, mood, layout: [x0, y0, cell, cols, rows] }, [
      cells.buffer,
      mood.buffer,
    ]);
  }

  handleParking(s: Sim, msg: ParkingCommand, onEdit: () => void): boolean {
    return this.parking.handle(s, msg, onEdit);
  }

  /** Who pays what follows homes, jobs, schooling and land value together, so the map itself
   * says whether anything changed. */
  private sendTaxes(s: Sim, force: boolean, now: number) {
    if (!force && now - this.taxesAt < TAXES_INTERVAL_MS) return;
    this.taxesAt = now;
    this.taxes = this.sendLots('taxes', s.tax_map(), this.taxes);
    this.density = this.sendLots('density', s.density_map(), this.density);
    this.bustle = this.sendLots('bustle', s.bustle_map(), this.bustle);
  }

  private sendLots(
    type: 'taxes' | 'density' | 'bustle',
    lots: Float32Array,
    was: Float32Array | null,
  ) {
    if (was && was.length === lots.length && lots.every((v, i) => v === was[i])) return was;
    const copy = lots.slice();
    this.post({ type, lots: copy }, [copy.buffer]);
    return lots;
  }

  /** `schoolView`: the sim's one array is `[schools_len, roads_len, schools…, roads…, homes…]`. */
  private sendSchools(s: Sim, force: boolean, now: number) {
    const key = [
      s.roads_version(),
      s.schools_version(),
      s.lots_version(),
      s.buildings_version(),
      s.school_pupils(),
    ].join();
    if (key === this.schools || (!force && now - this.schoolsAt < SERVICES_INTERVAL_MS)) return;
    this.schools = key;
    this.schoolsAt = now;
    const all = s.school_view();
    const [a, b] = [2 + all[0], 2 + all[0] + all[1]];
    const [schools, roads, homes] = [all.slice(2, a), all.slice(a, b), all.slice(b)];
    this.post({ type: 'schoolView', schools, roads, homes }, [
      schools.buffer,
      roads.buffer,
      homes.buffer,
    ]);
  }
}
