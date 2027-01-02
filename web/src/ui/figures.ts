// Words and numbers for the top bar, its detail panels and the debug panel. Display only: every
// figure comes from the sim's stats or the worker's save status.
import {
  type CityStatus,
  type Complaint,
  type EducationStats,
  Era,
  type FireStats,
  type HappinessStats,
  type PowerStats,
  type Stats,
  type WaterStats,
} from '../protocol.ts';

export const fmt = (n: number) => n.toLocaleString('en-US');
/** Whole dollars with the sign in front: `$1,234`, `-$56`. */
export const dollars = (n: number) => `${n < 0 ? '-' : ''}$${fmt(Math.abs(n))}`;
/** A rate per clock hour with its sign: `+$180/h`, `-$40/h`. */
export const perHour = (n: number) => `${n < 0 ? '-' : '+'}${dollars(Math.abs(n))}/h`;
/** Dollars and cents: `$2.25`. */
export const cents = (n: number) => `$${(n / 100).toFixed(2)}`;
/** Taxes per clock hour with the average payer's share: `+$450/h ($2.25 per adult)`. */
export const taxText = (total: number, payers: number, payer: string) =>
  payers > 0
    ? `${perHour(Math.round(total))} (${cents((100 * total) / payers)} per ${payer})`
    : perHour(Math.round(total));
/** The same on a sign: `+$5,166 an hour`. */
export const anHour = (n: number) => `${n < 0 ? '-' : '+'}${dollars(Math.abs(n))} an hour`;
const percent = (part: number, whole: number) => (whole ? (100 * part) / whole : 0);

const SEASONS = ['Spring', 'Summer', 'Autumn', 'Winter'];

/** `Spring, day 2, 08:05`. */
export function clockText(s: Pick<Stats, 'day' | 'secondOfDay' | 'year'>) {
  const hh = String(Math.floor(s.secondOfDay / 3600)).padStart(2, '0');
  const mm = String(Math.floor((s.secondOfDay % 3600) / 60)).padStart(2, '0');
  return `${SEASONS[Math.floor(s.year) % 4]}, day ${s.day}, ${hh}:${mm}`;
}

/** A mood from the sim, 0 to 100, in a word with its number: `Content (62)` (ADR 0058). */
export function moodText(mood: number) {
  const word = mood >= 70 ? 'Happy' : mood >= 50 ? 'Content' : mood >= 30 ? 'Unhappy' : 'Miserable';
  return `${word} (${mood})`;
}

/** What each `Complaint` code means, in words that follow "Complaints:". */
export const COMPLAINT_WORDS: Record<Complaint, string> = {
  0: 'no power',
  1: 'no water',
  2: 'no fire station nearby',
  3: 'dirty air',
  4: 'noise',
  5: 'no job',
  6: 'long commute',
  7: 'high taxes',
};

/** The city's most common complaints, at most three, with how many residents have each. */
export function topComplaints(h: HappinessStats) {
  const top = h.complaints
    .map((n, code) => ({ n, code: code as Complaint }))
    .filter(({ n, code }) => n > 0 && code in COMPLAINT_WORDS)
    .sort((a, b) => b.n - a.n || a.code - b.code)
    .slice(0, 3)
    .map(({ n, code }) => `${COMPLAINT_WORDS[code]} (${fmt(n)})`);
  return top.length ? top.join(', ') : 'none';
}

/** Adults by the highest school they finished, as shares; levels nobody has are left out. */
export function educationText(e: EducationStats) {
  const adults = e.adults.reduce((sum, n) => sum + n, 0);
  if (!adults) return 'no adults yet';
  return ['no school', 'primary', 'high school', 'university']
    .map((word, level) => ({ word, n: e.adults[level] ?? 0 }))
    .filter(({ n }) => n > 0)
    .map(({ word, n }) => `${percent(n, adults).toFixed(0)}% ${word}`)
    .join(', ');
}

/** The population panel's rows, in the order the page lists them. */
export function populationRows(s: Stats): Record<string, string> {
  return {
    'pop-residents': fmt(s.population),
    'pop-adults': fmt(s.population - s.children),
    'pop-children': fmt(s.children),
    'pop-unemployed': `${fmt(s.unemployed)} (${s.unemploymentPercent.toFixed(1)}%)`,
    'pop-commuters': fmt(s.commuters),
    'pop-education': educationText(s.education),
    'pop-unschooled': fmt(s.education.unschooled),
    'pop-happiness': s.population ? moodText(s.happiness.average) : 'nobody yet',
    'pop-complaints': topComplaints(s.happiness),
    'pop-driving': fmt(s.driving),
    'pop-walking': fmt(s.walking),
    'pop-cycling': fmt(s.cycling),
    'pop-parked': fmt(s.parked),
    'pop-trips': `${fmt(s.tripsCompleted)}, ${percent(s.walksCompleted, s.tripsCompleted).toFixed(0)}% on foot`,
  };
}

/** Power needed against power available (ADR 0041), whether the town is short, and whether
 * to warn: also while lots wait for power to grow. Batteries count for what they could give
 * every hour until morning. */
export function powerFigures(p: PowerStats) {
  const available = p.supply + Math.max(p.reserve, p.discharging) + p.starter;
  const short = p.demand > p.supply + p.discharging + p.starter;
  const warning = short || p.waiting > 0;
  const share = available > 0 ? Math.round(percent(p.demand, available)) : p.demand > 0 ? null : 0;
  return { available, short, warning, text: share === null ? 'No power' : `${fmt(share)}%` };
}

/** Batteries below this share of what they hold are called empty: a few units stay in them,
 * too little for the next building. */
const EMPTY = 0.02;

const CHARGING = 'Batteries fill when sun and wind give more than the town uses.';

/** The panel's heading, and whether it warns of a problem: batteries that charge while every
 * building is lit are none. */
export function powerTitle(p: PowerStats): [title: string, problem: boolean] {
  const { short, warning } = powerFigures(p);
  if (p.batteriesCharging && warning) return ['Batteries are charging', p.unpowered > 0];
  return [short ? 'Not enough power' : warning ? 'More power needed' : 'Power', warning];
}

/** One line on what to do about power. The sim says whether batteries or plants are missing. */
export function powerAdvice(p: PowerStats) {
  const lacking = p.unpowered > 0 || powerFigures(p).short;
  if (p.batteriesCharging && (lacking || p.waiting))
    return `${CHARGING} ${
      p.unpowered
        ? 'Dark buildings get power as they do'
        : 'New buildings wait until they can last the night'
    }. There is nothing to build.`;
  if (lacking && p.batteriesShort)
    return 'Solar and wind give too little at night. Build batteries to keep what they spare by day.';
  if (lacking && p.capacity && p.stored < p.capacity * EMPTY)
    return 'The batteries are empty, and the plants give too little to fill them. Build another plant.';
  if (powerFigures(p).short) return 'Build a plant, or join a grid to one with a power line.';
  if (p.unpowered)
    return 'Some buildings are on a grid without enough power. Join it to a powered road with a power line.';
  if (p.waiting && p.batteriesShort)
    return 'New buildings need power that lasts the night. Build a battery.';
  if (p.waiting) return 'New buildings need more power to grow. Build a plant.';
  if (p.discharging) return 'Every building has power. Batteries are helping.';
  return 'Every building has power.';
}

/** `about 6 h`, `under an hour`. */
export const hoursText = (n: number) => (n < 1 ? 'under an hour' : `about ${fmt(Math.round(n))} h`);

/** How full the town's batteries are and what they do (ADR 0073): `62% full, giving 350,
 * about 9 h left`. */
export function batteryText(p: PowerStats) {
  const full = `${Math.floor(percent(p.stored, p.capacity))}% full`;
  if (p.discharging)
    return `${full}, giving ${fmt(p.discharging)}, ${hoursText(p.lasts / 60)} left`;
  return p.charging ? `${full}, charging ${fmt(p.charging)}` : full;
}

/** Water use against pump output (ADR 0052); short when a dense building is dry. */
export function waterFigures(w: WaterStats) {
  const short = w.dry > 0;
  const share = w.supply > 0 ? Math.round(percent(w.demand, w.supply)) : w.demand > 0 ? null : 0;
  return { short, text: share === null ? 'No water' : `${fmt(share)}%` };
}

/** One line on what to do about water. */
export function waterAdvice(w: WaterStats) {
  if (w.dry) return 'Some dense buildings are dry. Build a pump on a road their network reaches.';
  if (w.demand > w.supply) return 'Towers are draining. Build another pump before they run dry.';
  if (w.waiting) return 'New dense buildings need more water to grow. Build a pump.';
  return 'Every dense building has water. Low density needs none.';
}

/** The fire figure warns from this share of the fire threshold while the city has no station. */
const FIRE_NEAR = 0.8;

/**
 * The top bar's fire figure (ADR 0053). `alarm` (red) while a fire burns with no truck on the
 * way; `near` (amber) as a city without a station nears the population where fires start.
 */
export function fireFigures(f: FireStats, population: number) {
  const alarm = f.enabled && f.unattended > 0;
  const below = population < f.threshold;
  const near = f.enabled && !alarm && f.stations === 0 && population >= f.threshold * FIRE_NEAR;
  const text = !f.enabled
    ? 'Off'
    : f.burning > 0
      ? `${fmt(f.burning)} burning`
      : f.stations > 0
        ? `${fmt(f.stations)} ${f.stations === 1 ? 'station' : 'stations'}`
        : below
          ? near
            ? `Fires at ${fmt(f.threshold)}`
            : 'No fires yet'
          : 'No station';
  const advice = !f.enabled
    ? 'Fires are off for this city.'
    : alarm
      ? 'A fire burns with no truck on the way. Build a fire station near it, or clear the traffic in the way.'
      : below
        ? `Buildings start to catch fire once ${fmt(f.threshold)} people live here. Build a fire station beside a road before then.`
        : f.stations === 0
          ? 'Buildings can catch fire. Build a fire station beside a road.'
          : 'Stations send trucks along the roads. Buildings they cannot reach in time burn down.';
  return { alarm, near, text, advice };
}

/** Signed share of a bar's half-width for a demand in people; never overflows the track. */
export function demandFill(people: number): number {
  return people / (Math.abs(people) + 60);
}

/** What each kind of demand asks for, on the blue sign. */
const WANTS = {
  residential: 'homes',
  commercial: 'shops',
  offices: 'offices',
  industrial: 'industry',
};
/** Less demand than this, in people, is not worth asking for. */
const WANTED = 10;

/** What the town wants built, the most wanted first, two at most: `Shops and industry`. */
export function wantsText(s: Pick<Stats, 'demand' | 'population'>): string {
  if (s.population === 0) return 'Somewhere to live';
  const wanted = (Object.keys(WANTS) as (keyof typeof WANTS)[])
    .filter((use) => s.demand[use] >= WANTED)
    .sort((a, b) => s.demand[b] - s.demand[a])
    .slice(0, 2)
    // Houses once little but them will do (ADR 0109).
    .map((use) =>
      use === 'residential' && s.demand.houses * 3 > s.demand.residential * 2
        ? 'houses'
        : WANTS[use],
    );
  const text = wanted.join(' and ') || 'nothing more';
  return text.charAt(0).toUpperCase() + text.slice(1);
}

export function demandLabel({ demand, era }: Pick<Stats, 'demand' | 'era'>) {
  const offices = era === Era.Village ? [] : (['offices'] as const);
  const parts = (['residential', 'commercial', ...offices, 'industrial'] as const).map(
    (use) => `${use} ${demand[use] > 0 ? '+' : ''}${demand[use]}`,
  );
  return `demand: ${parts.join(', ')}`;
}

function ago(ms: number) {
  if (ms < 60_000) return 'just now';
  if (ms < 3_600_000) return `${Math.floor(ms / 60_000)}m ago`;
  return `${Math.floor(ms / 3_600_000)}h ago`;
}

/** The short save status in the top bar; red only for an error. While the clock runs the city
 * always has changes since its last save, so the time of that save is what it shows. */
export function saveBadge(s: CityStatus | null, now: number): { text: string; error: boolean } {
  if (!s || (s.busy && !s.ready)) return { text: 'Opening your town…', error: false };
  if (s.busy) return { text: 'Saving…', error: false };
  if (s.error) return { text: s.error, error: true };
  if (s.savedAt === null) return { text: 'Not saved yet', error: false };
  return { text: `Saved ${ago(now - s.savedAt)}`, error: false };
}

/** Developer numbers for the debug panel (the backtick key). */
export function debugText(s: Stats, fps: number, tickMs: number, picturesMs = 0) {
  return [
    `fps            ${fps.toFixed(0)}`,
    `tick           ${tickMs.toFixed(2)} ms`,
    `agents         ${fmt(s.agents)}   awaiting path ${fmt(s.awaitingPath)}   entering ${fmt(s.entering)}`,
    `stuck cars     ${fmt(s.despawnedStuck)}`,
    `failed routes  ${fmt(s.pathsFailed)}`,
    `road edits     ${fmt(s.despawnedByEdit)} cars removed`,
    `menu pictures  ${picturesMs.toFixed(0)} ms at startup`,
  ].join('\n');
}
