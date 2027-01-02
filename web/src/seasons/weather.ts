// What the sky and the year are doing (ADR 0115). The sim keeps the calendar and says whether a day is
// warm; everything else here follows from its clock alone, so a town looks the same when it is opened
// again. Display and sound only.
import type { Calendar, Climate } from '../protocol.ts';
import { TEMPERATE } from '../protocol-land.ts';
import { biomeOf } from '../scenery/biome.ts';
import { hash2 } from '../scenery/noise.ts';

/** Hours in a year, `4 * SEASON_DAYS` days in the sim's `clock.rs`. */
const YEAR_HOURS = 8 * 24;
const MODES = ['auto', 'clear', 'wind', 'rain', 'storm', 'fog'] as const;
type Mode = (typeof MODES)[number];
/** How strong a front each choice holds. */
const HELD = { clear: 0, wind: 0.46, rain: 0.79, storm: 1, fog: 0 };
const SEASONS = ['auto', 'spring', 'summer', 'autumn', 'winter'] as const;
type Season = (typeof SEASONS)[number];
/** When in the year each season looks most like itself. */
const TYPICAL = { spring: 0.45, summer: 1.5, autumn: 2.6, winter: 3.5 };
/** Chance of a foggy morning, from spring to winter. */
const FOGGY = [0.45, 0.2, 0.75, 0.4];
/** Colder than this it snows; see `cold`. */
const FREEZES = 0.7;
/** An hour of the heaviest snow covers this much of everything; thaws and drying take as much off. */
const SETTLES = 0.35;
const THAWS = 0.25;
const DRIES = 0.35;

export interface Conditions {
  /** 0 to 4 from the start of spring. */
  year: number;
  /** Trees in flower, fresh leaves, leaves turned, and branches bare; each 0 to 1. */
  blossom: number;
  fresh: number;
  turn: number;
  bare: number;
  /** How much of a place the snow on it covers. */
  snow: number;
  /** How hard it rains and snows; never both. */
  rain: number;
  snowfall: number;
  wind: number;
  storm: boolean;
  /** Water standing on roads. */
  wet: number;
  /** Fog in valleys. */
  mist: number;
  overcast: number;
}

const clamp = (n: number) => Math.max(0, Math.min(1, n));
/** Eases from 0 at `a` to 1 at `b`. */
function ease(a: number, b: number, v: number) {
  const t = clamp((v - a) / (b - a));
  return t * t * (3 - 2 * t);
}

/** How cold it is: 1 in the middle of a temperate winter, -1 in its summer. */
const cold = (year: number, warmth: number) =>
  Math.cos((year - 3.5) * (Math.PI / 2)) + (50 - warmth) / 100;

/** Slow fronts drift through over several hours: 0 is a clear sky, rain starts at 0.56. Dry lands get
 * fewer, as do summers. */
function front(hours: number, year: number, { lushness }: Climate): number {
  const season = 0.05 * Math.cos((year - 3.2) * (Math.PI / 2));
  const dry = (Math.max(0, 60 - lushness) / 60) * 0.3;
  return 0.35 + 0.39 * Math.sin(hours * 0.62) + 0.28 * Math.sin(hours * 0.257 + 1) + season - dry;
}
const falls = (intensity: number) => clamp((intensity - 0.56) * 4);

/** What the weather since has left at clock hour `hours`, starting from nothing `back` hours ago: `step`
 * says how much an hour of it adds. Whole hours are always the same, so that it never jumps. */
function left(hours: number, back: number, step: (hour: number) => number): number {
  let much = 0;
  for (let h = Math.max(0, Math.floor(hours - back)); h < hours; h++)
    much = clamp(much + step(h) * Math.min(1, hours - h));
  return much;
}

/** The weather and the look of the year at a moment. `hours` is the clock's, counted from day 1. */
export function conditions(
  { day, secondOfDay, year: now, warm }: Calendar,
  climate: Climate = TEMPERATE,
  mode: Mode = 'auto',
  held: Season = 'auto',
): Conditions {
  const hour = secondOfDay / 3600;
  const hours = (day - 1) * 24 + hour;
  const year = held === 'auto' ? now : TYPICAL[held];
  const yearAt = (h: number) =>
    held === 'auto' ? (((now + ((h - hours) * 4) / YEAR_HOURS) % 4) + 4) % 4 : year;
  const { warmth } = climate;
  const intensityAt = (h: number) => {
    if (mode !== 'auto') return HELD[mode];
    const strength = front(h, yearAt(h), climate);
    // It stays dry while people are at the beach.
    const at = h - (day - 1) * 24;
    const beach = warm && at >= 0 ? ease(6, 8, at) * (1 - ease(20, 22, at)) : 0;
    return strength - Math.max(0, strength - 0.4) * beach;
  };
  const intensity = intensityAt(hours);
  const freezes = (h: number) => cold(yearAt(h), warmth) > FREEZES;
  const snows = freezes(hours);
  const snow =
    held !== 'auto'
      ? snows
        ? 0.92
        : 0
      : // Nothing lies from before autumn.
        left(hours, (((year + 2) % 4) / 4) * YEAR_HOURS, (h) =>
          freezes(h)
            ? falls(intensityAt(h)) * SETTLES
            : (cold(yearAt(h), warmth) - FREEZES) * THAWS,
        );
  const falling = falls(intensity);
  const rain = snows ? 0 : falling;
  const wet =
    mode === 'auto'
      ? left(hours, 10, (h) => (freezes(h) ? 0 : falls(intensityAt(h)) * 2) - DRIES)
      : rain;
  const wind = clamp((intensity - 0.16) * 3);
  // Desert air is too dry for it.
  const foggy = hash2(day, 77) < FOGGY[Math.floor(year) % 4] && !biomeOf(climate).desert;
  const morning = ease(2.5, 5.5, hour) * (1 - ease(8, 10.5, hour));
  const mist =
    mode === 'fog' ? 1 : mode !== 'auto' || !foggy ? 0 : morning * (1 - falling) * (1 - 0.4 * wind);
  // Where it is always warm, leaves stay as they are.
  const leaves = 1 - ease(62, 78, warmth);
  // Counted on into the next year, as buds open when winter is hardly over.
  const late = year < 1 ? year + 4 : year;
  return {
    year,
    blossom: leaves * ease(0, 0.25, year) * (1 - ease(0.7, 1, year)),
    // New leaves take the place of the old while branches are bare, where nobody sees it.
    fresh: leaves * (year < 2 ? 1 - ease(0.7, 1.4, year) : ease(3.3, 3.8, year)),
    turn: leaves * ease(1.95, 2.6, year) * (1 - ease(3.3, 3.8, year)),
    bare: leaves * ease(2.65, 3.05, late) * (1 - ease(3.85, 4.15, late)),
    snow,
    rain,
    snowfall: snows ? falling : 0,
    wind,
    storm: intensity > 0.88 && !snows,
    wet: Math.max(wet, snow > 0.02 && !snows ? 0.5 : 0),
    mist,
    overcast: ease(0.3, 0.72, intensity),
  };
}

const NOON: Calendar = { day: 1, secondOfDay: 43200, year: 0.5, warm: false };

/** The weather in town, with the player's choices for it, kept in this browser. */
export class Weather {
  climate: Climate = TEMPERATE;
  private mode: Mode;
  private season: Season;
  private calendar?: Calendar;
  private known?: Conditions;

  constructor() {
    this.mode = choice('weather-sound', MODES, (v) => this.set({ mode: v }));
    this.season = choice('season-look', SEASONS, (v) => this.set({ season: v }));
  }

  private set(chosen: { mode?: Mode; season?: Season }) {
    Object.assign(this, chosen);
    this.known = undefined;
  }

  /** Snapshot time only: pausing holds the weather. */
  time(calendar: Calendar) {
    this.calendar = calendar;
    this.known = undefined;
  }

  now(): Conditions {
    // Nothing blows until there is a town.
    const mode = !this.calendar && this.mode === 'auto' ? 'clear' : this.mode;
    this.known ??= conditions(this.calendar ?? NOON, this.climate, mode, this.season);
    return this.known;
  }
}

/** Ties a menu's list to what this browser remembers under its ID. */
function choice<T extends string>(id: string, all: readonly T[], changed: (value: T) => void): T {
  const stored = () => {
    try {
      return localStorage.getItem(id);
    } catch {
      return null;
    }
  };
  const saved = stored();
  const value = all.find((v) => v === saved) ?? all[0];
  const select = document.getElementById(id) as HTMLSelectElement | null;
  if (select) {
    select.value = value;
    select.onchange = () => {
      changed(select.value as T);
      try {
        localStorage.setItem(id, select.value);
      } catch {
        // Without storage the choice lasts until the page closes.
      }
    };
  }
  return value;
}
