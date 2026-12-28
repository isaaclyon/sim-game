// Worker-side sender and command handler for parking snapshots, garages and policy (ADR 0097).

import type { Sim } from './pkg/sim_wasm';
import type {
  FromWorker,
  ParkingCommand,
  ParkingPolicy,
  ParkingSnapshot,
  ParkingStats,
} from './protocol';

const PARKING_INTERVAL_MS = 1000;

function readPolicy(s: Sim): ParkingPolicy {
  const [res = 10, com = 5, off = 4, ind = 4, curbFee = 0, garageFee = 0] = s.parking_policy();
  return { res, com, off, ind, curbFee, garageFee };
}

function readParkingStats(s: Sim): ParkingStats {
  const [
    curbStalls = 0,
    curbUsed = 0,
    offStalls = 0,
    offUsed = 0,
    garageStalls = 0,
    garageUsed = 0,
    cruising = 0,
    feeIncome = 0,
  ] = s.parking_stats();
  return {
    curbStalls,
    curbUsed,
    offStalls,
    offUsed,
    garageStalls,
    garageUsed,
    cruising,
    feeIncome,
  };
}

export class ParkingSender {
  private version = -1;
  private activity = -1;
  private buildings = -1;
  private lots = -1;
  private sentAt = -Infinity;
  private readonly post: (msg: FromWorker, transfer?: Transferable[]) => void;

  constructor(post: (msg: FromWorker, transfer?: Transferable[]) => void) {
    this.post = post;
  }

  reset() {
    this.version = this.activity = this.buildings = this.lots = -1;
    this.sentAt = -Infinity;
  }

  send(s: Sim, force = false, now = performance.now()) {
    if (!force && now - this.sentAt < PARKING_INTERVAL_MS) return;
    const version = s.parking_version();
    const activity = s.parking_activity_version();
    const buildings = s.buildings_version();
    const lots = s.lots_version();
    const sitesChanged = version !== this.version;
    const lotsChanged = buildings !== this.buildings || lots !== this.lots;
    if (!sitesChanged && !lotsChanged && activity === this.activity) return;

    // On the common path only counts and the kerb car poses cross the worker boundary.
    const snapshot: ParkingSnapshot = {
      garageUse: s.parking_garage_use(),
      curbUse: s.parking_curb_use(),
      pressure: s.parking_pressure(),
      lotUse: s.parking_lot_use(),
      curbCars: s.parking_curb_cars(),
    };
    if (sitesChanged) {
      snapshot.garages = s.parking_garages();
      snapshot.curbs = s.parking_curbs();
    }
    if (lotsChanged) snapshot.lots = s.parking_lots();
    this.post(
      { type: 'parking', ...snapshot, policy: readPolicy(s), stats: readParkingStats(s) },
      Object.values(snapshot).map((data) => data.buffer),
    );
    this.version = version;
    this.activity = activity;
    this.buildings = buildings;
    this.lots = lots;
    this.sentAt = now;
  }

  handle(s: Sim, msg: ParkingCommand, onEdit: () => void): boolean {
    if (msg.type === 'previewGarage') {
      const raw = s.garage_preview(msg.kind, msg.x, msg.y);
      const ok = raw.length > 0 && raw[0] > 0.5;
      const affordable = raw.length > 1 && raw[1] > 0.5;
      const points = raw.length > 2 ? raw.slice(2) : new Float32Array(0);
      this.post(
        {
          type: 'garagePreview',
          kind: msg.kind,
          points,
          ok,
          affordable,
          revision: msg.revision,
        },
        [points.buffer],
      );
      return true;
    }
    if (msg.type === 'placeGarage') {
      if (s.place_garage(msg.kind, msg.x, msg.y)) onEdit();
      return true;
    }
    if (msg.type === 'setParkingPolicy') {
      const p = msg.policy;
      if (s.set_parking_policy(p.res, p.com, p.off, p.ind, p.curbFee, p.garageFee)) onEdit();
      return true;
    }
    return false;
  }
}
