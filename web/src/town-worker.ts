// The worker's side of the town's name and problem signs (ADR 0061) its council (ADR 0098)
// and its districts (ADR 0099): it asks the sim.
import { changedCouncil } from './council-worker';
import { districtKey, districtMap } from './district-worker';
import { readGrowth } from './growth-worker';
import type { Sim } from './pkg/sim_wasm';
import type { Advice, FromWorker } from './protocol';
import { readRequests } from './requests-worker';

/** Needs change slowly, and finding them walks every household. */
const ADVICE_INTERVAL_MS = 1000;
const STRIDE = 5;

export class TownSender {
  /** The signs last sent, or null when even an empty list is news. */
  private sent: string | null = null;
  private council: string | null = null;
  private districts: string | null = null;
  private requests: string | null = null;
  private growth: string | null = null;
  private sentAt = -Infinity;
  private readonly post: (msg: FromWorker) => void;

  constructor(post: (msg: FromWorker) => void) {
    this.post = post;
  }

  /** A new city: its name, and its signs from scratch. */
  reset(s: Sim) {
    this.sent = null;
    this.council = null;
    this.districts = null;
    this.requests = this.growth = null;
    this.sentAt = -Infinity;
    this.post({ type: 'townName', name: s.town_name() });
  }

  /** Renames the town; true when that changed the city. */
  rename(s: Sim, name: string): boolean {
    if (!s.set_town_name(name)) return false;
    this.post({ type: 'townName', name: s.town_name() });
    return true;
  }

  send(s: Sim, force = false) {
    const now = performance.now();
    if (!force && now - this.sentAt < ADVICE_INTERVAL_MS) return;
    this.sentAt = now;
    const all = s.districts();
    const council = changedCouncil(s, all, this.council);
    if (council) {
      this.council = council.key;
      this.post({ type: 'council', council: council.council });
    }
    const districts = districtKey(s, all);
    if (districts !== this.districts) {
      this.districts = districts;
      this.post(districtMap(s, all));
    }
    const requests = readRequests(s);
    if (requests.key !== this.requests) {
      this.requests = requests.key;
      this.post(requests.message);
    }
    const growth = readGrowth(s);
    if (growth.key !== this.growth) {
      this.growth = growth.key;
      this.post({ type: 'growth', areas: growth.areas, reserve: growth.reserve });
    }
    const data = s.advice();
    const key = data.join();
    if (key === this.sent) return;
    this.sent = key;
    const signs: Advice[] = [];
    for (let i = 0; i < data.length; i += STRIDE) {
      const [need, count, here, x, y] = data.subarray(i, i + STRIDE);
      signs.push({
        need: need as Advice['need'],
        count,
        here,
        at: Number.isNaN(x) ? null : [x, y],
      });
    }
    this.post({ type: 'advice', signs });
  }
}
