// The small sign beside the cursor while drawing roads: how long and how much, or what an
// upgrade turns into what.
import { RoadClass } from '../protocol';
import { isDesign } from '../road-designs';
import { h } from './dom';
import { dollars } from './figures';
import {
  blocked,
  bridgeText,
  type Quote,
  quoteText,
  roadName,
  roadWarning,
  savedText,
} from './hints';
import { iconSvg } from './icons';
import { roadLanes } from './road-lanes';
import { diamond } from './signs';

const OFFSET_PX = 18;
/** How far it stays from the menu and the sides of the window. */
const EDGE_PX = 8;
export type Screen = { clientX: number; clientY: number };

/** A warning under the rest, beside its diamond. */
const caution = (text: string) =>
  text ? [h('span', { class: 'caution' }, diamond(), h('small', {}, text))] : [];

export class Readout {
  private readonly el: HTMLElement;
  private readonly menu = document.getElementById('build-menu');
  private key = '';
  private at: Screen = { clientX: 0, clientY: 0 };

  constructor(el: HTMLElement) {
    this.el = el;
    // A hint or board that opens under the sign moves it out of the way.
    if (this.menu && typeof ResizeObserver !== 'undefined')
      new ResizeObserver(() => this.key && this.fit()).observe(this.menu);
  }

  /** The element is shared by tools with their own `Readout`, so what it says is forgotten. */
  hide() {
    this.key = '';
    this.el.hidden = true;
  }

  show(at: Screen, title: string, about: string, quote: Quote) {
    const reason = blocked(quote);
    if (reason) return this.refuse(at, reason);
    const warning = roadWarning(quote);
    const notes = [bridgeText(quote), savedText(quote)].filter(Boolean);
    this.set(`${title}|${about}|${notes}|${warning}`, () => [
      h('span', {}, h('b', {}, title), ...(about ? [h('small', {}, about)] : [])),
      ...notes.map((note) => h('span', {}, h('small', {}, note))),
      ...caution(warning),
    ]);
    this.place(at, quote?.affordable === false);
  }

  /** Why nothing can be built here. */
  refuse(at: Screen, why: string) {
    this.set(why, () => [h('span', {}, h('b', {}, why))]);
    this.place(at, true);
  }

  /** Both roads as their lanes, an arrow between, and the price of the change. */
  upgrade(at: Screen, from: RoadClass, to: RoadClass, quote: Quote) {
    const oneWay: RoadClass[] = [RoadClass.OneWay, RoadClass.OneWayBack];
    const same = isDesign(to) && from >> 1 === to >> 1;
    const turned = same || (to === RoadClass.OneWay && oneWay.includes(from));
    // A design and the same one turned round are numbered next to each other.
    const becomes = same ? from ^ 1 : to;
    const free = turned ? 'Turn it round' : 'Free to change';
    const change = quote?.cost ? `${dollars(quote.cost)} to change` : free;
    const price = quote?.affordable === false ? quoteText(quote) : change;
    const reason = blocked(quote);
    if (reason) return this.refuse(at, reason);
    const warning = roadWarning(quote);
    this.set(`${from}|${to}|${price}|${warning}`, () => {
      const arrow = h('span', { 'aria-hidden': 'true' });
      arrow.innerHTML = iconSvg('next');
      const road = (c: RoadClass) => h('span', {}, roadLanes(c), h('small', {}, roadName(c)));
      return [
        h('span', { class: 'change' }, road(from), arrow, road(becomes)),
        h('span', {}, h('b', {}, price)),
        ...caution(warning),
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

  private place(at: Screen, refused: boolean) {
    this.at = at;
    this.el.classList.toggle('refused', refused);
    this.fit();
  }

  /** Below and right of the cursor, or on its other side where that would leave the window or
   * cover the menu. */
  private fit() {
    const { clientX: x, clientY: y } = this.at;
    const { offsetWidth: w, offsetHeight: height, style } = this.el;
    const within = (at: number, most: number) => Math.max(EDGE_PX, Math.min(at, most));
    const right = innerWidth - EDGE_PX - w;
    const left = within(x + OFFSET_PX > right ? x - OFFSET_PX - w : x + OFFSET_PX, right);
    const lowest = this.floor(left, left + w) - EDGE_PX - height;
    const top = within(y + OFFSET_PX > lowest ? y - OFFSET_PX - height : y + OFFSET_PX, lowest);
    style.left = `${left}px`;
    style.top = `${top}px`;
  }

  /** The top of whatever the menu shows between two x positions, or the window's bottom. */
  private floor(left: number, right: number) {
    let floor = innerHeight;
    for (const part of this.menu?.children ?? []) {
      const r = part.getBoundingClientRect();
      const beside = r.right + EDGE_PX <= left || r.left - EDGE_PX >= right;
      if (r.height > 0 && !beside) floor = Math.min(floor, r.top);
    }
    return floor;
  }
}
