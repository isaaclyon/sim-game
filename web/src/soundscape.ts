// Sound follows snapshots only. Positions are in sim metres and elapsed time is audio time.

import { builderHours, daylight, type Listener, proximity } from './ambience';
import type { FromWorker } from './protocol';
import type { Origin } from './sound-player';

export const places = [
  'surf',
  'stream',
  'night',
  'homes',
  'shops',
  'works',
  'park',
  'mower',
  'dinner',
  'rain',
  'wind',
  'hum',
] as const;
export type Place = (typeof places)[number];
export type EventSound =
  | 'hammer'
  | 'bell'
  | 'bus'
  | 'horn'
  | 'siren'
  | 'steps'
  | 'motor'
  | 'diesel';
type Volumes<T extends string> = Record<T, number>;

export class Soundscape {
  private zones: number[] = [];
  /** Where buildings are going up, `x, y` each. */
  private sites: number[] = [];
  private visitors = new Set<number>();
  private stops: Float32Array = new Float32Array();
  private movingBuses = new Set<number>();
  private ids: Uint32Array = new Uint32Array();

  receive(msg: FromWorker) {
    if (msg.type === 'transit') this.stops = msg.stops;
    if (msg.type === 'visitors') {
      this.visitors.clear();
      for (let i = 0; i < msg.people.length; i += 4) this.visitors.add(msg.people[i]);
    }
  }

  /** `sites` as in `BuildingMessage`. */
  buildings(data: Float32Array, ids: Uint32Array, centres: Float32Array, sites: Float64Array) {
    this.zones = [];
    this.sites = [];
    const works = new Set<number>();
    for (let i = 0; i < sites.length; i += 3) works.add(sites[i]);
    for (let i = 0; i < data.length; i += 6 + 2 * data[i + 5]) {
      const zone = data[i];
      const k = this.zones.length;
      this.zones.push(zone);
      if (works.has(ids[k])) this.sites.push(centres[k * 3], centres[k * 3 + 1]);
    }
    this.ids = ids;
  }

  centre(id: number, centres: Float32Array) {
    const k = this.ids.indexOf(id);
    if (k >= 0) return { x: centres[k * 3], y: centres[k * 3 + 1] };
  }

  mix(
    at: Listener,
    time: number,
    centres: Float32Array,
    agents: Float32Array | undefined,
    running: boolean,
    weather = { rain: 0, wind: 0 },
  ) {
    const near = proximity(at);
    const day = daylight(time);
    const local = (x: number, y: number) =>
      Math.max(0, 1 - Math.hypot(at.x - x, at.y - y) / 125) ** 2;
    const distance = at.river?.distance(at.x, at.y) ?? Infinity;
    const shore = Math.max(0, 1 - Math.abs(distance) / 155);
    const sea = shore ? (at.river?.seaAt(at.x, at.y) ?? 0) : 0;
    const land = Math.max(0, Math.min(1, 1 + distance / 60));
    const levels: Volumes<Place> = {
      surf: shore * sea,
      stream: shore * (1 - sea),
      night: land * (1 - day),
      homes: 0,
      shops: 0,
      works: 0,
      park: 0,
      mower: 0,
      dinner: 0,
      rain: weather.rain,
      wind: weather.wind,
      hum: 0,
    };
    for (let k = 0; k < this.zones.length; k++) {
      const w = local(centres[k * 3], centres[k * 3 + 1]);
      if (!w) continue;
      const z = this.zones[k];
      if (z === 1 || z === 2 || z === 11) levels.homes += w * 0.3;
      if (z === 3 || z === 4 || z === 9 || z === 10) levels.shops += w * 0.5;
      if (z === 5 || z === 6) levels.works += w * 0.6;
      if (z === 12 && this.visitors.has(this.ids[k])) levels.park += w * 1.5;
    }
    const hour = time / 3600;
    const windowAt = (from: number, to: number) => Math.max(0, Math.min(1, hour - from, to - hour));
    levels.mower = Math.min(1, levels.homes) * windowAt(12, 17) * (1 - weather.rain);
    levels.dinner = Math.min(1, levels.shops) * windowAt(17, 23);
    levels.shops *= 1 - 0.85 * windowAt(17, 23);
    levels.night /= 1 + levels.shops + levels.works;
    for (const name of ['homes', 'shops', 'works', 'park'] as const)
      levels[name] = Math.min(1, levels[name]) * day;
    for (const name of places) levels[name] *= near;

    const events: Volumes<EventSound> = {
      hammer: 0,
      siren: 0,
      bus: 0,
      horn: 0,
      bell: 0,
      motor: 0,
      diesel: 0,
      steps: 0,
    };
    const origins: Partial<Record<EventSound, Origin>> = {};
    const hear = (name: EventSound, x: number, y: number, offset?: number) => {
      const w = local(x, y) * near;
      if (w <= events[name]) return;
      events[name] = w;
      origins[name] = {
        x,
        y,
        offset,
        kind: offset === undefined ? undefined : agents?.[offset + 4],
      };
    };
    if (running && builderHours(time))
      for (let i = 0; i < this.sites.length; i += 2)
        hear('hammer', this.sites[i], this.sites[i + 1]);
    let slow = 0;
    let movingCars = 0;
    const moving = new Set<number>();
    if (agents && running)
      for (let i = 0; i < agents.length; i += 5) {
        const speed = agents[i + 3],
          kind = agents[i + 4];
        if (speed < 0) continue;
        if (kind === 4 && speed > 0) moving.add(i);
        const x = agents[i],
          y = agents[i + 1];
        if (Math.abs(x - at.x) > 125 || Math.abs(y - at.y) > 125) continue;
        const w = local(x, y) * near;
        if (speed > 0) {
          if (kind === 0 || kind === 2 || kind === 4 || kind === 6)
            movingCars += local(x, y) * Math.min(1, speed);
          if (kind === 0) hear('motor', x, y, i);
          if (kind === 1 || kind === 3) hear('steps', x, y, i);
          if (kind === 4 || kind === 2 || kind === 6) hear('diesel', x, y, i);
          if (kind === 2) hear('siren', x, y, i);
        }
        if (kind === 5 && speed > 0) hear('bell', x, y, i);
        if (kind === 0 && speed < 0.12 && w > 0.08) {
          slow++;
          hear('horn', x, y, i);
        }
        if (kind === 4 && speed === 0 && this.movingBuses.has(i)) {
          for (let j = 0; j < this.stops.length; j += 5)
            if (Math.hypot(x - this.stops[j], y - this.stops[j + 1]) < 12) hear('bus', x, y, i);
        }
      }
    this.movingBuses = moving;
    if (slow < 8) events.horn = 0;
    // Above the roofs, the same moving traffic blends into a broad background.
    levels.hum =
      (Math.min(1, movingCars / 8) *
        Math.min(1, Math.max(0, ((at.height ?? at.distance) - 140) / 240))) /
      (1 + (at.distance / 750) ** 2);
    return { levels, events, land, origins };
  }
}
