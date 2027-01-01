// Pieces the signs share: the warning diamond, and the white arrow sign for something the town
// lacks (ADR 0061), used on the left of the screen and in a view's key.
import { type Advice, Need } from '../protocol';
import { h } from './dom';
import { fmt } from './figures';
import { type IconName, iconSvg } from './icons';

/** A yellow diamond with an icon (red for `stop`), a blue disc for a `choice`, or a small diamond with
 * an exclamation mark. */
export function diamond(icon?: IconName, look: '' | 'stop' | 'choice' = ''): HTMLElement {
  const inner = icon ? h('span') : h('b', {}, '!');
  if (icon) inner.innerHTML = iconSvg(icon);
  const kind = `${icon ? '' : ' tiny'}${look && ` ${look}`}`;
  return h('span', { class: `diamond${kind}`, 'aria-hidden': 'true' }, inner);
}

interface NeedSign {
  icon: IconName;
  title: string;
  /** Who is affected, after the number: one, then many. */
  who: [string, string];
  /** The board that answers it, and the items there; none when there is nothing to build. */
  category: string;
  items: string[];
}

const PLANTS = ['coal', 'solar', 'wind', 'gas', 'geothermal', 'nuclear'].map((k) => `plant-${k}`);
export const NEED_SIGNS: Record<Need, NeedSign> = {
  [Need.Power]: {
    icon: 'bolt',
    title: 'No power',
    who: ['building is in the dark', 'buildings are in the dark'],
    category: 'power',
    items: [...PLANTS, 'power-line'],
  },
  [Need.PowerToGrow]: {
    icon: 'bolt',
    title: 'More power',
    who: ['lot is waiting to grow', 'lots are waiting to grow'],
    category: 'power',
    items: PLANTS,
  },
  [Need.Batteries]: {
    icon: 'bolt',
    title: 'Dark at night',
    who: ['building needs a battery', 'buildings need batteries'],
    category: 'power',
    items: ['battery'],
  },
  [Need.BatteriesToGrow]: {
    icon: 'bolt',
    title: 'Batteries',
    who: ['lot waits for power at night', 'lots wait for power at night'],
    category: 'power',
    items: ['battery'],
  },
  [Need.Charging]: {
    icon: 'bolt',
    title: 'Batteries are charging',
    who: ['building is dark until they fill', 'buildings are dark until they fill'],
    category: 'power',
    items: [],
  },
  [Need.ChargingToGrow]: {
    icon: 'bolt',
    title: 'Batteries are charging',
    who: ['lot waits for them to fill', 'lots wait for them to fill'],
    category: 'power',
    items: [],
  },
  [Need.Water]: {
    icon: 'drop',
    title: 'No water',
    who: ['dense building is dry', 'dense buildings are dry'],
    category: 'water',
    items: ['water-pump'],
  },
  [Need.WaterToGrow]: {
    icon: 'drop',
    title: 'More water',
    who: ['dense lot is waiting to grow', 'dense lots are waiting to grow'],
    category: 'water',
    items: ['water-pump'],
  },
  [Need.FireStation]: {
    icon: 'flame',
    title: 'Fire station',
    who: ['person is out of a truck’s reach', 'people are out of a truck’s reach'],
    category: 'services',
    items: ['fire-station'],
  },
  [Need.PrimarySchool]: {
    icon: 'school',
    title: 'Primary school',
    who: ['child has no seat', 'children have no seat'],
    category: 'services',
    items: ['primary-school'],
  },
  [Need.HighSchool]: {
    icon: 'school',
    title: 'High school',
    who: ['child has no seat', 'children have no seat'],
    category: 'services',
    items: ['high-school'],
  },
  [Need.Shops]: {
    icon: 'shop',
    title: 'Shops',
    who: ['person has none to walk to', 'people have none to walk to'],
    category: 'zones',
    items: ['small-shops', 'shops'],
  },
  [Need.RoadOutside]: {
    icon: 'home',
    title: 'No way into town',
    who: ['home building has no road to the highway', 'home buildings have no road to the highway'],
    category: 'roads',
    items: ['street'],
  },
  [Need.Goods]: {
    icon: 'truck',
    title: 'No trucks get in',
    who: ['shop or factory pays no tax', 'shops and factories pay no tax'],
    category: 'roads',
    items: ['street'],
  },
  [Need.CarAccess]: {
    icon: 'car',
    title: 'Cut off by car',
    who: ['building has no way in or out by car', 'buildings have no way in or out by car'],
    category: 'roads',
    items: ['street', 'one-way-street'],
  },
  [Need.Sidewalk]: {
    icon: 'walk',
    title: 'Crowded sidewalk',
    who: ['minute lost in the crowd a day', 'minutes lost in the crowd a day'],
    category: 'roads',
    items: ['design-road'],
  },
  [Need.Jobs]: {
    icon: 'work',
    title: 'Work',
    who: ['adult has no job', 'adults have no job'],
    category: 'zones',
    items: ['small-shops', 'shops', 'offices', 'light-industry', 'industry'],
  },
};

/** `525 children have no seat`. */
export function needText(a: Advice): string {
  return `${fmt(a.count)} ${NEED_SIGNS[a.need].who[a.count === 1 ? 0 : 1]}`;
}

/** Writes only on change, so a frame that changes nothing touches no text. */
export function put(el: HTMLElement, text: string) {
  if (el.textContent !== text) el.textContent = text;
}

/** Where a place is from the middle of the view: metres, and the way there on screen in
 * degrees clockwise from straight up. */
export interface Bearing {
  distance: number;
  degrees: number;
}

/** Nearer than this, a place is already in view. */
const HERE_M = 90;

/** An arrow sign whose words and way can change in place, so it can always be clicked. */
export class ArrowSign {
  readonly el: HTMLButtonElement;
  private readonly title = h('strong');
  private readonly text = h('small');
  private readonly way = h('span', { class: 'way', hidden: true });
  private readonly arrow = h('span');
  private readonly metres = h('span');

  constructor(icon: IconName, kind: '' | 'stop' | 'choice' = '') {
    this.arrow.innerHTML = iconSvg('arrow');
    this.way.append(this.arrow, this.metres);
    this.el = h(
      'button',
      { type: 'button', class: 'arm-wrap' },
      h(
        'span',
        { class: 'arm' },
        diamond(icon, kind),
        h('span', { class: 'words' }, this.title, this.text),
        this.way,
      ),
    );
  }

  say(title: string, text: string) {
    put(this.title, title);
    put(this.text, text);
  }

  /** Turns the arrow toward the place; no bearing leaves it off. */
  point(bearing: Bearing | null) {
    const show = bearing !== null;
    if (this.way.hidden === show) this.way.hidden = !show;
    if (!bearing) return;
    const near = bearing.distance < HERE_M;
    if (this.arrow.hidden !== near) this.arrow.hidden = near;
    put(this.metres, near ? 'Here' : distanceText(bearing.distance));
    const turn = `rotate(${Math.round(bearing.degrees)}deg)`;
    if (this.arrow.style.transform !== turn) this.arrow.style.transform = turn;
  }
}

/** `640 m`, or `1.4 km` from a kilometre. */
export function distanceText(metres: number): string {
  return metres < 1000 ? `${Math.round(metres / 10) * 10} m` : `${(metres / 1000).toFixed(1)} km`;
}
