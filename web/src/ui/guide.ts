// The welcome sign: a new town's first jobs as stops along a route. Each stop ticks itself off
// from what the sim says is there; the sign goes once all are done, the town has grown past
// needing it, or the player says so.
import { type Stats, Zone } from '../protocol';
import { OUTSIDE_ROAD } from '../protocol-designs.ts';
import type { RailStations } from '../protocol-rail.ts';
import { h } from './dom';
import { fmt } from './figures';
import { put } from './signs';

const SETTING = 'sim-game-guide';
/** A town this big has found its feet. */
const GROWN = 400;

interface Step {
  text: string;
  how: string;
  /** The board it is done from. */
  category: string;
}
const STEPS: Step[] = [
  {
    text: 'Draw your first street',
    how: 'Pick Street and start it on the highway, like the one marked. Everyone moves in that way.',
    category: 'roads',
  },
  {
    text: 'Zone houses along it',
    how: 'Enclose a block with streets, pick Houses and click it.',
    category: 'zones',
  },
  {
    text: 'Give people somewhere to work',
    how: 'Zone small shops and farms or light industry. Keep industry away from homes.',
    category: 'zones',
  },
  {
    text: 'Build a power plant',
    how: 'The first few homes have power. A plant beside a road lets the town grow.',
    category: 'power',
  },
];

/** With a railway station on the map (ADR 0118). */
const BY_RAIL =
  'Pick Street and start it on the highway, like the one marked, or at the railway station. People move in from both.';
/** With no highway at all (ADR 0123). */
const ONLY_RAIL =
  'Pick Street and start it at the door of the railway station, like the one marked. Everyone comes by train.';
const NO_STATION: RailStations = new Float32Array();

const hasHighway = (segments: Float32Array) =>
  segments.some((v, i) => i % 5 === 4 && v === OUTSIDE_ROAD);

/** Whether a street meets the road from outside (ADR 0104); in a city without one, any road will do. */
function joinsHighway(segments: Float32Array): boolean {
  const ends = new Set<string>();
  const outside = (i: number) => segments[i + 4] === OUTSIDE_ROAD;
  const at = (i: number, k: number) => `${segments[i + k]},${segments[i + k + 1]}`;
  for (let i = 0; i < segments.length; i += 5) if (outside(i)) ends.add(at(i, 0)).add(at(i, 2));
  if (!ends.size) return segments.length > 0;
  for (let i = 0; i < segments.length; i += 5)
    if (!outside(i) && (ends.has(at(i, 0)) || ends.has(at(i, 2)))) return true;
  return false;
}

export interface GuideActions {
  openCategory(id: string, focus: boolean): void;
  /** Marks a sample street on the grass, or clears it. */
  sample(on: boolean): void;
}

/** Zones people live in; flats over shops are work as well. */
const HOMES = new Set<number>([
  Zone.ResidentialLow,
  Zone.Townhouse,
  Zone.ResidentialHigh,
  Zone.Mixed,
  Zone.Homes,
  Zone.HomesMixed,
]);

export class Guide {
  /** What stands so far, in the order of `STEPS`. */
  private readonly done = [false, false, false, false];
  private readonly root: HTMLElement;
  private readonly population: HTMLElement;
  private readonly items: { li: HTMLElement; button: HTMLButtonElement; how: HTMLElement }[];
  private readonly actions: GuideActions;
  private off = readSetting();
  private sampled = false;
  private known = false;

  constructor(byId: (id: string) => HTMLElement, actions: GuideActions) {
    this.root = byId('guide');
    this.population = byId('guide-population');
    this.actions = actions;
    this.items = STEPS.map((step) => {
      const button = h('button', { type: 'button' }, step.text);
      button.onclick = (e?: MouseEvent) => actions.openCategory(step.category, e?.detail === 0);
      const how = h('small', { hidden: true }, step.how);
      return { li: h('li', {}, button, how), button, how };
    });
    byId('guide-steps').append(...this.items.map((i) => i.li));
    byId('guide-skip').onclick = () => {
      this.off = true;
      try {
        localStorage.setItem(SETTING, 'off');
      } catch {
        // Without storage it stays away until the page closes.
      }
    };
  }

  /** A new or opened city: nothing is known about it yet. */
  reset() {
    this.done.fill(false);
    this.known = false;
  }

  /** `segments` and `stations` as in the `roads` message. */
  setRoads(segments: Float32Array, stations: RailStations = NO_STATION) {
    const onlyRail = stations.length > 0 && !hasHighway(segments);
    this.done[0] = stations[7] === 1 || (!onlyRail && joinsHighway(segments));
    put(this.items[0].how, onlyRail ? ONLY_RAIL : stations.length ? BY_RAIL : STEPS[0].how);
    this.known = true;
  }

  /** `cells` as in the `zones` message. */
  setZones(cells: Uint8Array) {
    this.done[1] = cells.some((z) => HOMES.has(z));
    this.done[2] = cells.some((z) => z >= 3 && (z === Zone.Mixed || !HOMES.has(z)));
  }

  /** `plants` as in the `power` message. */
  setPlants(plants: Float32Array) {
    this.done[3] = plants.length > 0;
  }

  /** Whether the sign is up. */
  get visible() {
    return !this.root.hidden;
  }

  /** Each frame. `busy`: a tool is in use, so the grass is its to draw on. */
  draw(stats: Stats | undefined, busy: boolean) {
    const now = this.done.indexOf(false);
    const show = !this.off && this.known && !!stats && now >= 0 && stats.population < GROWN;
    if (this.root.hidden === show) this.root.hidden = !show;
    const sample = show && now === 0 && !busy;
    if (sample !== this.sampled) {
      this.sampled = sample;
      this.actions.sample(sample);
    }
    if (!show || !stats) return;
    put(this.population, `Population ${fmt(stats.population)}`);
    this.items.forEach(({ li, button, how }, i) => {
      const state = this.done[i] ? 'done' : i === now ? 'now' : '';
      if (li.dataset.state !== state) {
        li.dataset.state = state;
        li.classList.toggle('done', state === 'done');
        li.classList.toggle('now', state === 'now');
        how.hidden = state !== 'now';
        if (state === 'done') button.setAttribute('aria-label', `${STEPS[i].text}, done`);
        else button.removeAttribute('aria-label');
      }
    });
  }
}

function readSetting(): boolean {
  try {
    return localStorage.getItem(SETTING) === 'off';
  } catch {
    return false;
  }
}
