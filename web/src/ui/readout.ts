// The small sign beside the cursor while drawing roads: how long and how much, or what an
// upgrade turns into what.
import { RoadClass } from '../protocol';
import { isDesign } from '../road-designs';
import { h } from './dom';
import { dollars } from './figures';
import { blocked, bridgeText, type Quote, quoteText, roadName, roadWarning } from './hints';
import { iconSvg } from './icons';
import { roadLanes } from './road-lanes';
import { diamond } from './signs';

const OFFSET_PX = 18;
/** Closer than this to the right or bottom edge, it flips to the cursor's other side. */
const EDGE_PX = { x: 260, y: 200 };
export type Screen = { clientX: number; clientY: number };

/** A warning under the rest, beside its diamond. */
const caution = (text: string) =>
  text ? [h('span', { class: 'caution' }, diamond(), h('small', {}, text))] : [];

export class Readout {
  private readonly el: HTMLElement;
  private key = '';

  constructor(el: HTMLElement) {
    this.el = el;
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
    const bridge = bridgeText(quote);
    this.set(`${title}|${about}|${bridge}|${warning}`, () => [
      h('span', {}, h('b', {}, title), ...(about ? [h('small', {}, about)] : [])),
      ...(bridge ? [h('span', {}, h('small', {}, bridge))] : []),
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
