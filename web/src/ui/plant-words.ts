// What the menu, hints and cards say about power plants and batteries (ADR 0073). Every number
// comes from the sim's `PlantPrice` or `Plant`.
import { type Plant, PlantKind, type PlantPrice } from '../protocol.ts';
import type { Card } from './cards.ts';
import { dollars, fmt } from './figures.ts';

export const PLANT_NAMES: Record<PlantKind, string> = {
  [PlantKind.Coal]: 'Coal plant',
  [PlantKind.Solar]: 'Solar farm',
  [PlantKind.Wind]: 'Wind turbine',
  [PlantKind.Gas]: 'Gas plant',
  [PlantKind.Geothermal]: 'Geothermal plant',
  [PlantKind.Nuclear]: 'Nuclear plant',
  [PlantKind.Battery]: 'Battery',
};

/** Air worse than this, in a factory's units, is called very dirty. */
const VERY_DIRTY = 2;
/** The hours a battery is quoted for: about how long solar gives too little. */
const NIGHT_HOURS = 14;

const airWord = (p: PlantPrice) =>
  p.air >= VERY_DIRTY ? 'Very dirty' : p.air > 0 ? 'A little dirty' : 'Clean';
const noiseWord = (p: PlantPrice) => (p.noise > 0 ? 'Some' : 'None');

/** What it gives by day and night: `9,000, day and night`. */
function gives(p: PlantPrice): string {
  if (p.fuel) return `up to ${fmt(p.most)} when the rest falls short`;
  if (!p.night) return `up to ${fmt(p.most)} by day, nothing at night`;
  if (p.least < p.most) return `${fmt(p.least)} to ${fmt(p.most)} with the wind`;
  return `${fmt(p.most)}, day and night`;
}

/** Its output in a few words, for its card on the board and the strip beside its name. */
export function plantFacts(p: PlantPrice): string {
  if (p.capacity) return `Holds ${fmt(p.capacity)}`;
  if (p.fuel) return `Up to ${fmt(p.most)}, plus fuel`;
  if (!p.night) return `${fmt(p.most)} by day`;
  if (p.least < p.most) return `${fmt(p.least)} to ${fmt(p.most)}`;
  return `${fmt(p.most)} power`;
}

/** Its output and what it does to its neighbours, for tooltips and hints. */
export function plantWords(p: PlantPrice): string {
  if (p.capacity)
    return `Holds ${fmt(p.capacity)}: ${fmt(Math.floor(p.capacity / NIGHT_HOURS))} an hour through a ${NIGHT_HOURS}-hour night.`;
  const fuel = p.fuel ? ` Fuel costs ${dollars(p.fuel)} an hour per 100.` : '';
  const dirt =
    p.air || p.noise ? `${airWord(p)} air${p.noise ? ', some noise' : ''}.` : 'Clean and quiet.';
  return `Gives ${gives(p)}.${fuel} ${dirt}`;
}

const capital = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);
const hours = (n: number) => (n < 1 ? 'under an hour' : `about ${fmt(Math.round(n))} h`);

/** The card for a plant or battery: what it gives now, and what it costs its town. */
export function plantCard(p: Plant, facts: PlantPrice): Card {
  const battery = facts.capacity > 0;
  const share = battery ? Math.floor((100 * p.stored) / facts.capacity) : 0;
  const rows: [string, string][] = [];
  if (battery) {
    rows.push(['Holds', `${fmt(p.stored)} of ${fmt(facts.capacity)}`]);
    if (p.output < 0) {
      const left = facts.capacity - p.stored;
      rows.push(['Charging', fmt(-p.output)], ['Full in', hours(left / -p.output)]);
    } else if (p.output > 0)
      rows.push(['Giving', fmt(p.output)], ['Empty in', hours(p.stored / p.output)]);
  } else {
    rows.push(['Gives', capital(gives(facts))]);
    rows.push(['Air', airWord(facts)], ['Noise', noiseWord(facts)]);
  }
  rows.push(['Upkeep', `${dollars(p.upkeep)} an hour`]);
  if (facts.fuel) rows.push(['Fuel', `${dollars(p.fuel)} an hour`]);
  return {
    title: PLANT_NAMES[p.kind],
    sub: battery ? `${share}% full` : `Giving ${fmt(p.output)} now`,
    alert: p.joined ? null : 'Joined to no building: draw a power line to a road',
    trip: null,
    people: [],
    more: 0,
    land: null,
    budget: null,
    facts: rows,
  };
}
