// The inspector's answers (ADR 0022, 0029): the worker asks the sim about one citizen or
// building and converts names, nothing more.
import { type BudgetView, Sim } from './pkg/sim_wasm';
import type {
  Budget,
  Building,
  BusLine,
  Citizen,
  FromWorker,
  Outsider,
  Place,
  Plant,
  Railway,
  Station,
} from './protocol';

/** One inspector subject. Citizens persist even while their travel slot is hidden. */
export type Inspected =
  | { selection: number; kind: 'citizen'; id: number }
  | { selection: number; kind: 'building'; id: number }
  | { selection: number; kind: 'line'; id: number }
  | { selection: number; kind: 'outsider'; id: number }
  | { selection: number; kind: 'station'; x: number; y: number }
  | { selection: number; kind: 'plant'; x: number; y: number }
  | { selection: number; kind: 'railway'; x: number; y: number };

function place(building: number | undefined, zone: number | undefined): Place | null {
  return building === undefined ? null : { building, zone: zone as Place['zone'] };
}

/** The sim's details of citizen `id`; null if there is no such citizen. */
export function readCitizen(s: Sim, id: number): Citizen | null {
  const v = s.citizen_info(id);
  if (!v) return null;
  const citizen: Citizen = {
    id,
    name: v.name,
    resident: v.resident,
    home: place(v.home, v.home_zone),
    job: place(v.job, v.job_zone),
    activity: v.activity as Citizen['activity'],
    location: place(v.location, v.location_zone),
    destination: place(v.destination, v.destination_zone),
    agent: v.agent ?? null,
    driving: v.driving,
    onFoot: v.on_foot,
    cycling: v.cycling,
    age: v.age,
    child: v.child,
    grewUp: v.grew_up,
    wantsHome: v.wants_home,
    mood: v.mood,
    complaints: Array.from(v.complaints) as Citizen['complaints'],
    commute: v.commute,
    education: v.education as Citizen['education'],
    school: place(v.school, v.school_zone),
    riding: v.riding,
    bus: v.bus as Citizen['bus'],
    busLine: v.bus_line,
    quickerThan: v.quicker_than,
    pricedOut: v.priced_out,
    trip:
      v.trip_done === undefined || v.trip_minutes === undefined
        ? null
        : { done: v.trip_done, minutesLeft: v.trip_minutes },
  };
  v.free();
  return citizen;
}

function readBudget(v: BudgetView): Budget {
  const { units, min, max, upkeep, jobs } = v;
  const budget = { units, min, max, upkeep, unitUpkeep: v.unit_upkeep, jobs };
  v.free();
  return budget;
}

/** What car `agent` does on the road from outside; null for any other. */
export function readOutsider(s: Sim, agent: number): Outsider | null {
  const v = s.outsider_info(agent);
  if (!v) return null;
  const { errand, home, home_zone, trip_done, trip_minutes, truck, leg } = v;
  const maker = place(v.maker, v.maker_zone);
  const load = leg === undefined ? null : { leg, maker, shop: place(v.shop, v.shop_zone) };
  v.free();
  return {
    errand: errand as Outsider['errand'],
    home: place(home, home_zone),
    truck,
    load,
    trip:
      trip_done === undefined || trip_minutes === undefined
        ? null
        : { done: trip_done, minutesLeft: trip_minutes },
  };
}

/** The sim's details of the fire station at a point; null if none stands there. */
export function readStation(s: Sim, x: number, y: number): Station | null {
  const v = s.station_info(x, y);
  if (!v) return null;
  const { home, out, nearest, ground } = v;
  const station = { budget: readBudget(v.budget), home, out, nearest, ground };
  v.free();
  return station;
}

/** The sim's details of the plant or battery at a point; null if none stands there. */
export function readPlant(s: Sim, x: number, y: number): Plant | null {
  const v = s.plant_info(x, y);
  if (!v) return null;
  const { output, stored, upkeep, fuel, joined, ground } = v;
  const plant = { kind: v.kind as Plant['kind'], output, stored, upkeep, fuel, joined, ground };
  v.free();
  return plant;
}

/** The railway station at a point; null without one. */
function railwayAt(s: Sim, x: number, y: number): Railway | null {
  const v = s.railway_info(x, y);
  if (!v) return null;
  const { state, joined, upkeep, next, waiting, today, yesterday, ground } = v;
  const counts = { next, waiting, today, yesterday, upkeep };
  const out = { state, joined, ...counts, budget: readBudget(v.budget), ground };
  v.free();
  return out;
}

/** The sim's details of a bus line; null once it has no stops. */
export function readLine(s: Sim, id: number): BusLine | null {
  const v = s.line_info(id);
  if (!v) return null;
  const { line, stops, runs, looping, round, every, waiting, aboard, today, yesterday } = v;
  const counts = { line, stops, runs, looping, round, every, waiting, aboard, today, yesterday };
  const fares = { fare: v.fare, fares: [...Sim.fare_prices()], fareIncome: v.fares };
  const out: BusLine = { ...counts, ...fares, budget: readBudget(v.budget), at: [v.x, v.y] };
  v.free();
  return out;
}

/** How many of a building's people its card lists. */
const PEOPLE = 5;

function readGoods(s: Sim, id: number): Building['goods'] {
  const goods = s.building_goods(id);
  if (!goods.length) return null;
  const [sells, partner, coming, short] = goods;
  return { sells: sells > 0, partner, coming: coming > 0, short: short > 0 };
}

function readFootfall(s: Sim, id: number): Building['footfall'] {
  const f = s.building_footfall(id);
  if (!f.length) return null;
  const [score, onFoot, driving, corner, stop] = f;
  return { score, onFoot, driving, corner: corner > 0, stop: stop > 0 };
}

/** The sim's details of building `id`; null once it is gone. */
export function readBuilding(s: Sim, id: number): Building | null {
  const v = s.building_info(id);
  if (!v) return null;
  const asked = s.asked_for(id);
  const building: Building = {
    ...(asked.length ? { asked: [asked[0], asked[1]] } : {}),
    building: v.building,
    zone: v.zone as Building['zone'],
    capacity: v.capacity,
    occupied: v.occupied,
    jobs: v.jobs,
    workers: v.workers,
    commuters: v.commuters,
    goods: readGoods(s, id),
    footfall: readFootfall(s, id),
    closing: v.closing,
    works:
      v.works_left === undefined ? null : { done: v.works_done ?? 0, minutesLeft: v.works_left },
    powered: v.powered,
    watered: v.watered,
    ...(v.park === undefined
      ? {}
      : { park: v.park as Building['park'], visitors: v.visitors, warm: v.warm }),
    seats: v.seats ?? null,
    pupils: v.pupils ?? null,
    taxCents: v.tax_cents,
    payers: v.payers,
    condition: v.condition ?? null,
    land: v.land ?? null,
    site: v.site ?? 0,
    next: v.next ?? null,
    hold: v.hold ?? null,
    budget: v.budget ? readBudget(v.budget) : null,
    people: Array.from(s.building_people(id, PEOPLE)).flatMap((c) => readCitizen(s, c) ?? []),
    ground: s.building_ground(id),
  };
  v.free();
  return building;
}

/** The message that answers one selection, and whether its subject is gone. */
export function readInspected(s: Sim, on: Inspected): { message: FromWorker; gone: boolean } {
  const { selection } = on;
  switch (on.kind) {
    case 'citizen': {
      const citizen = readCitizen(s, on.id);
      return { message: { type: 'citizen', selection, citizen }, gone: !citizen };
    }
    case 'outsider': {
      const outsider = readOutsider(s, on.id);
      return { message: { type: 'outsider', selection, outsider }, gone: !outsider };
    }
    case 'building': {
      const building = readBuilding(s, on.id);
      return { message: { type: 'building', selection, building }, gone: !building };
    }
    case 'station': {
      const station = readStation(s, on.x, on.y);
      return { message: { type: 'station', selection, station }, gone: !station };
    }
    case 'railway': {
      const railway = railwayAt(s, on.x, on.y);
      return { message: { type: 'railway', selection, railway }, gone: !railway };
    }
    case 'plant': {
      const plant = readPlant(s, on.x, on.y);
      return { message: { type: 'plant', selection, plant }, gone: !plant };
    }
    case 'line': {
      const line = readLine(s, on.id);
      return { message: { type: 'line', selection, line }, gone: !line };
    }
  }
}
