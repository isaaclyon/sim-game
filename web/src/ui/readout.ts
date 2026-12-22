// The small sign beside the cursor while drawing roads: how long and how much, or what an
// upgrade turns into what.
import type { RoadClass } from '../protocol';
import { h } from './dom';
import { dollars } from './figures';
import type { Quote } from './hints';
import { iconSvg } from './icons';
import { roadLanes } from './road-lanes';

const OFFSET_PX = 18;
/** Closer than this to the right or bottom edge, it flips to the cursor's other side. */
const EDGE_PX = { x: 260, y: 200 };
type Screen = { clientX: number; clientY: number };
/** Names by `RoadClass`. */
const NAMES = ['Street', 'Main road', 'Alley'];

export class Readout {
  private readonly el: HTMLElement;
  private key = '';

  constructor(el: HTMLElement) {
    this.el = el;
  }

  hide() {
    this.el.hidden = true;
  }

  show(at: Screen, title: string, about: string, refused: boolean) {
    this.set(`${title}|${about}`, () => [
      h('span', {}, h('b', {}, title), ...(about ? [h('small', {}, about)] : [])),
    ]);
    this.place(at, refused);
  }

  /** Both roads as their lanes, an arrow between, and the price of the change. */
  upgrade(at: Screen, from: RoadClass, to: RoadClass, quote: Quote) {
    const price = quote?.cost ? `${dollars(quote.cost)} to change` : 'Free to change';
    this.set(`${from}|${to}|${price}`, () => {
      const arrow = h('span', { 'aria-hidden': 'true' });
      arrow.innerHTML = iconSvg('next');
      const road = (c: RoadClass) => h('span', {}, roadLanes(c), h('small', {}, NAMES[c]));
      return [
        h('span', { class: 'change' }, road(from), arrow, road(to)),
        h('span', {}, h('b', {}, price)),
      ];
    });
    this.place(at, quote?.affordable === false);
  }

  /** Rebuilds the sign only when what it says changes, not on every move. */
  private set(key: string, build: () => HTMLElement[]) {
    this.el.hidden = false;
    if (key === this.key) return;
    this.key = key;
    this.el.replaceChildren(...build());
  }

  private place({ clientX: x, clientY: y }: Screen, refused: boolean) {
    this.el.classList.toggle('refused', refused);
    const flipX = x > innerWidth - EDGE_PX.x;
    const flipY = y > innerHeight - EDGE_PX.y;
    const s = this.el.style;
    s.left = `${x + (flipX ? -OFFSET_PX : OFFSET_PX)}px`;
    s.top = `${y + (flipY ? -OFFSET_PX : OFFSET_PX)}px`;
    s.transform = `translate(${flipX ? '-100%' : '0'}, ${flipY ? '-100%' : '0'})`;
  }
}
