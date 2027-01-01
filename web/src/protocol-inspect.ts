// What the inspector shows about one citizen or building (ADR 0022, 0029). Re-exported from
// `protocol.ts`.
import type { Zone } from './protocol.ts';
import type { Complaint, PlantKind } from './protocol-services.ts';
import type { BusLeg } from './protocol-transit.ts';

/** What a citizen is doing or travelling to do, matching the sim's `Activity`. `SchoolRun` is
 * an adult driving their household's children to or from school (ADR 0055), `Break` a worker out
 * for lunch who goes back to work afterwards (ADR 0081). */
export const Activity = {
  Home: 0,
  Work: 1,
  Shop: 2,
  School: 3,
  SchoolRun: 4,
  Break: 5,
} as const;
export type Activity = (typeof Activity)[keyof typeof Activity];

/** How far a citizen got in school, matching the sim's `Education` (ADR 0055). */
export const Education = { None: 0, Primary: 1, HighSchool: 2, University: 3 } as const;
export type Education = (typeof Education)[keyof typeof Education];

/** What raises or lowers a home's land value, matching the sim's `SITE_*` bits (ADR 0060). */
export const Site = {
  Shops: 1,
  Fire: 2,
  Primary: 4,
  High: 8,
  Air: 16,
  Noise: 32,
  Ground: 64,
  /** Its street is tree-lined (ADR 0062). */
  Trees: 128,
  /** It stands on a pedestrian street (ADR 0068). */
  OnFoot: 256,
  /** The river is close by (ADR 0074). */
  River: 512,
  /** A public space nearby (ADR 0082). */
  Park: 1024,
  View: 2048,
  /** The sea is close by, not a river (ADR 0101). */
  Sea: 4096,
} as const;

/** A building, named by its ID and original use; 7 and 8 are the placed schools. */
export interface Place {
  building: number;
  zone: Zone | 7 | 8 | 12;
}

/**
 * Sim-owned details of one citizen. Places are null when absent, or when their building was
 * removed; all are null once the citizen has left town (`resident` false).
 */
export interface Citizen {
  id: number;
  /** Derived from the world seed and IDs; a shared surname means a shared home, not kinship. */
  name: string;
  resident: boolean;
  home: Place | null;
  job: Place | null;
  /** The current activity, or the one the current trip is for. */
  activity: Activity;
  /** Where the citizen is, or where the current trip started. */
  location: Place | null;
  /** Where the current trip goes; null while staying put. For a child riding in an adult's
   * car it is where the ride takes them: their school, or home. */
  destination: Place | null;
  /** The citizen's own travel slot: an index into `frame` agents; never reassigned. */
  agent: number | null;
  /** On a road now, so the car is drawn. */
  driving: boolean;
  /** The current trip is on foot (ADR 0026); the walker is drawn once it sets off. */
  onFoot: boolean;
  /** It is by bike (ADR 0070). */
  cycling: boolean;
  /** Age in years from the sim; a child until 18 (ADR 0054). */
  age: number;
  /** A child, who lives at home with their household. */
  child: boolean;
  /** An adult who came of age in town rather than arriving grown up (ADR 0054). */
  grewUp: boolean;
  /** A grown child still living with their family, looking for a home of their own. */
  wantsHome: boolean;
  /** Mood 0 to 100 from the sim (ADR 0058); 0 once they have left town. */
  mood: number;
  /** `Complaint` codes, in code order. */
  complaints: Complaint[];
  /** Clock minutes their last trip to work took; 0 = none yet or no job. */
  commute: number;
  /** The highest school finished (ADR 0055). */
  education: Education;
  /** The school a child holds a seat at; null for adults and children without a seat. */
  school: Place | null;
  /** A child in a household adult's car, on the way to `destination` (ADR 0055); they have
   * no car or walker of their own while riding. */
  riding: boolean;
  /** Their trip by bus until they get off, and its line (ADR 0069). */
  bus: BusLeg;
  busLine: number;
  /** The way they reckoned to be quicker than by going as they do: 1 = walking, 2 = cycling, 3 =
   * driving (ADR 0072). 0 = nothing to say, as once off the bus. */
  quickerThan: number;
  /** They would have gone by bus had it been free. */
  pricedOut: boolean;
  /** How far the trip under way has come, 0 to 1, and clock minutes left on a clear road; null
   * while staying put and before setting off (ADR 0061). */
  trip: { done: number; minutesLeft: number } | null;
}

/** What the player gives a fire station, in trucks, a school, in wings, or a bus line, in
 * buses (ADR 0056). */
export interface Budget {
  units: number;
  /** Fewest and most it can have. */
  min: number;
  max: number;
  /** Dollars per clock hour for all units, and for each. */
  upkeep: number;
  unitUpkeep: number;
  jobs: number;
}

/** A car on the road from outside (ADR 0104), whose people do not live in town: `errand` 1 = moving
 * in, to `home`, 2 = leaving for good, 3 = passing through, 4 = come to look and going back, 5 = to a
 * job in town, at `home`, 6 = back out from it, 7 = carrying goods (ADR 0106). */
export interface Outsider {
  errand: 1 | 2 | 3 | 4 | 5 | 6 | 7;
  home: Place | null;
  /** It is a truck; one that passes through is another's business. */
  truck: boolean;
  /** What a truck carries, from a maker to a shop; null = out of town. `leg` 0 = to fetch it, 1 = loading,
   * 2 = bringing it, 3 = unloading, 4 = done and leaving. */
  load: { leg: number; maker: Place | null; shop: Place | null } | null;
  trip: Citizen['trip'];
}

/** A fire station, which is not a building of the zones and has no ID (ADR 0056). */
export interface Station {
  budget: Budget;
  /** Trucks in the station and out on the roads; after a cut, trucks out finish their call, so
   * the two can come to more than the budget. */
  home: number;
  out: number;
  /** Buildings whose nearest station this is. */
  nearest: number;
  /** `[x, y]` per corner of its site, for the highlight. */
  ground: Float32Array;
}

/** A power plant or battery (ADR 0073), which is not a building of the zones and has no ID. */
export interface Plant {
  kind: PlantKind;
  /** What it gives now; a battery's is below 0 while it charges. */
  output: number;
  /** What a battery holds, in units for an hour. */
  stored: number;
  /** Dollars per clock hour: upkeep, and the fuel it burns now. */
  upkeep: number;
  fuel: number;
  /** Whether any building shares its grid. */
  joined: boolean;
  /** `[x, y]` per corner of its footprint, for the highlight. */
  ground: Float32Array;
}

/** Who passes a shop in a day (ADR 0112), and what else makes its place busy: `score`, 0 to 1. */
export interface Footfall {
  score: number;
  onFoot: number;
  driving: number;
  corner: boolean;
  stop: boolean;
}

/** How a shop is supplied, or where industry's goods go (ADR 0106). */
export interface Goods {
  sells: boolean;
  /** Where its last load came from or went to: 0 = none yet, 1 = in town, 2 = out of town. */
  partner: number;
  /** A truck is bound for it. */
  coming: boolean;
  /** No truck got there for so long that its jobs pay no tax. */
  short: boolean;
}

/** Sim-owned counts, not physical attendance. Original use persists during closure. */
export interface Building extends Place {
  /** Resident places for homes, total jobs for workplaces (teachers for a school). */
  capacity: number;
  /** People living here or employees assigned here, including those currently elsewhere. */
  occupied: number;
  /** Jobs and assigned workers; the shops' under flats (ADR 0067), 0 for other homes. */
  jobs: number;
  workers: number;
  /** People from outside in more of the jobs (ADR 0106). */
  commuters: number;
  /** Null for a building without goods. */
  goods: Goods | null;
  /** Null for anything but a shop. */
  footfall: Footfall | null;
  closing: boolean;
  /** While it is being built: percent done and clock minutes left (ADR 0117); null once it is open. */
  works: { done: number; minutesLeft: number } | null;
  /** Starter power or its grid covers it (ADR 0041); if not, its vacancies stay empty. */
  powered: boolean;
  /** Has water, or is low density and needs none (ADR 0052); if not, its vacancies stay
   * empty and, after a day, its people slowly leave. */
  watered: boolean;
  /** A school's seats and how many are taken (ADR 0055); null for anything else. */
  seats: number | null;
  /** People who asked for it, and those of them who have been or had a seat (ADR 0116). */
  asked?: [number, number];
  park?: import('./protocol-services.ts').ParkKind;
  /** People at a public space now. */
  visitors?: number;
  /** For a beach, whether today is warm enough to draw people. */
  warm?: boolean;
  pupils: number | null;
  /** Taxes in cents per clock hour, and the adults or filled jobs paying them (ADR 0060). */
  taxCents: number;
  payers: number;
  /** A home's land value, 0 to 255; null for anything else. */
  land: number | null;
  /** ADR 0087: ordinary, well kept, then run-down after no power, no water, dirty air,
   * noise or unhappy residents; null for anything but a home. */
  condition: number | null;
  /** `Site` bits behind a home's land value; 0 for anything else. */
  site: number;
  /** The zone value of what could replace a building (ADR 0109, 0110, 0112), and why it does not yet: `Hold`,
   * 0 = about to; null for anything that stays. */
  next: number | null;
  hold: number | null;
  /** A school's budget in wings (ADR 0056); null for anything else. */
  budget: Budget | null;
  /** The first few people living here, adults first in each household, or working here. */
  people: Citizen[];
  /** `[x, y]` per outline point of its lot, or a school's site, for the highlight. */
  ground: Float32Array;
}

/**
 * `[zone, height, roof, front, era, n, x0, y0, …]` per active building, packed in building ID
 * order, not indexed by ID. Height is metres; n is the footprint point count,
 * counter-clockwise, without a repeated closing point. Zone is the original use, not the
 * repainted zone. Zone 12 is drawn from `parks` (ADR 0082). Roof is a stable palette index (0–3 for industry; 0 for other uses).
 * Front is the footprint edge, from point `front` to the next, facing the lot's road (ADR 0027).
 * Era is the `Era` the building went up in, kept for life; it picks the look (ADR 0059).
 * Closing buildings stay until they empty out (ADR 0023). `ids` contains the stable ID
 * for each packed record in this same message, never a snapshot index.
 * `stalls` holds off-street parking per building, capped at 255 (ADR 0097).
 * `looks` is parallel: -1 run-down, 0 ordinary or not a home, 1 well kept (ADR 0087).
 * `sites` is `[id, from, until]` per building under construction, the ticks work started and will be done
 * (ADR 0117). Nobody is in one until a snapshot leaves it out.
 * `paintOnly` carries only these bytes in the order of the last full snapshot in this city.
 * Growth and closure are coalesced to at most four snapshots per real second. Start, edits and pause
 * flush immediately, so paused road edits never leave displaced buildings visible.
 */
export type BuildingMessage = { type: 'buildings'; looks: Int8Array } & (
  | { paintOnly: true }
  | {
      paintOnly: false;
      data: Float32Array;
      ids: Uint32Array;
      stalls: Uint8Array;
      sites: Float64Array;
    }
);
