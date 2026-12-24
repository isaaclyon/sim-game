// The sign that asks before every road built to one design gets another (ADR 0096). The roads and
// all they would take show on the map beside it; the sim says what they are, and what it costs.
import type { FromWorker, Layout, RoadClass, ToWorker } from '../protocol';
import { listedDesigns } from '../road-designs';
import { freeName, sameLayout } from './design-edits';
import { h } from './dom';
import { dollars } from './figures';
import { blocked, losses, roadName, roadWarning } from './hints';

type Preview = Extract<FromWorker, { type: 'refitPreview' }>;

/** What it draws on; `Renderer` implements it. */
export interface RefitMap {
  setPreview(stops: null, a: null, b: null, roadClass?: number, reclass?: Float32Array): void;
  setCutOff(cutOff?: Float32Array, clearance?: Float32Array, refused?: boolean): void;
}

export interface RefitActions {
  map: RefitMap;
  /** Moves the camera to a place. */
  showPoint(x: number, y: number): void;
}

/** What the player asked for: every road of `from` gets `layout`, under `name`. */
interface Asked {
  from: RoadClass;
  layout: Layout;
  name: string;
}

const roads = (n: number) => (n === 1 ? '1 road' : `${n} roads`);

/** The words on the button that opens it. */
export const refitLabel = (n: number, from: RoadClass | null) =>
  from === null
    ? 'Change roads'
    : `Change the ${n === 1 ? 'road' : `${n} roads`} built as ${roadName(from)}`;

/** The places in `kept`, `[code, x, y]` each, by what is in the way there. */
function keptBy(kept: Float32Array): [reason: string, places: [number, number][]][] {
  const by = new Map<string, [number, number][]>();
  for (let i = 0; i < kept.length; i += 3) {
    const reason = blocked({ clearance: kept[i] });
    by.set(reason, [...(by.get(reason) ?? []), [kept[i + 1], kept[i + 2]]]);
  }
  return [...by];
}

export class RoadRefit {
  private readonly title = h('h2', {});
  private readonly words = h('p', { role: 'status' });
  private readonly warning = h('p', { class: 'warning', hidden: true });
  private readonly kept = h('div', { class: 'kept' });
  private readonly go = h('button', { type: 'button', id: 'refit-go', class: 'primary' }, 'Change');
  private readonly el: HTMLElement;
  private asked: Asked | null = null;
  private seen: Preview | null = null;
  private revision = 0;
  private readonly send: (msg: ToWorker) => void;
  private readonly actions: RefitActions;

  constructor(send: (msg: ToWorker) => void, actions: RefitActions, back: () => void) {
    this.send = send;
    this.actions = actions;
    const undo = h('button', { type: 'button', id: 'refit-back' }, 'Back');
    undo.onclick = back;
    this.go.onclick = () => this.change();
    this.el = h(
      'section',
      { id: 'road-refit', class: 'sign panel refit', 'aria-label': 'Change roads', hidden: true },
      this.title,
      this.words,
      this.warning,
      this.kept,
      h('div', { class: 'actions' }, this.go, undo),
    );
    document.body.append(this.el);
  }

  get isOpen() {
    return !this.el.hidden;
  }

  open(asked: Asked) {
    this.asked = asked;
    this.el.hidden = false;
    this.title.textContent = `Change every ${roadName(asked.from)}`;
    this.words.textContent = 'Working out the price…';
    this.warning.hidden = true;
    this.kept.replaceChildren();
    this.go.disabled = true;
    this.ask();
  }

  /** False if it was not open. */
  close(): boolean {
    if (!this.isOpen) return false;
    this.el.hidden = true;
    this.asked = this.seen = null;
    this.draw();
    return true;
  }

  receive(msg: FromWorker) {
    if (!this.isOpen) return;
    // Something else changed the roads, an undo perhaps.
    if (msg.type === 'roads') this.ask();
    else if (msg.type === 'refitPreview' && msg.revision === this.revision) this.show(msg);
    else if (msg.type === 'frame' && this.seen && !this.seen.affordable)
      if (msg.stats.balance >= this.seen.cost) this.ask();
  }

  private ask() {
    if (!this.asked) return;
    const { from, layout } = this.asked;
    this.revision++;
    this.seen = null;
    this.send({ type: 'previewRefit', class: from, layout, revision: this.revision });
  }

  private change() {
    const { asked, seen } = this;
    if (!asked || !seen) return;
    const listed = listedDesigns();
    const had = listed.find(([, d]) => sameLayout(d, asked.layout))?.[1].name;
    // Under its old name the new design takes the old one's place on the board, unless some roads
    // keep that. One the town has already keeps its own name.
    const old = listed.find(([c]) => c === asked.from)?.[1].name;
    const replace = !had && old === asked.name && !seen.kept.length;
    const taken = listed.filter(([c]) => !(replace && c === asked.from)).map(([, d]) => d.name);
    this.revision++;
    this.send({
      type: 'refitRoads',
      class: asked.from,
      layout: asked.layout,
      name: had ?? freeName(asked.name, taken),
      replace,
      cost: seen.cost,
      shown: seen.lost,
      revision: this.revision,
    });
  }

  private show(p: Preview) {
    this.seen = p;
    const reasons = keptBy(p.kept);
    const left = p.kept.length / 3;
    this.words.textContent = !p.roads
      ? 'None of them has room for it.'
      : p.affordable
        ? `${roads(p.roads)} for ${dollars(p.cost)}. ${p.undoable ? 'One undo changes the roads back.' : 'That is too many for undo to change back.'}`
        : `${roads(p.roads)} for ${dollars(p.cost)}, more than the town has.`;
    const cutOff = p.cutOff[0] ?? 0;
    const news = roadWarning({ cost: p.cost, affordable: true, cutOff, ...losses(p.lost) });
    const gone = (losses(p.lost).clearance ?? 0) > 0 ? ' Undo does not bring them back.' : '';
    this.warning.textContent = news && `${news}.${gone}`;
    this.warning.hidden = !news;
    this.kept.replaceChildren(
      ...(left && p.roads
        ? [h('p', {}, `${roads(left)} will stay as ${left === 1 ? 'it is' : 'they are'}:`)]
        : []),
      ...reasons.map(([reason, places]) => this.reason(reason, places)),
    );
    this.go.textContent = p.roads ? `Change ${roads(p.roads)}` : 'Change';
    this.go.disabled = !p.roads || !p.affordable;
    this.draw();
  }

  /** One reason; pressing it goes to each of its places in turn. */
  private reason(reason: string, places: [number, number][]) {
    const label = `${reason}${places.length > 1 ? ` (${places.length})` : ''}`;
    const b = h('button', { type: 'button', class: 'text-link' }, label);
    let at = 0;
    b.onclick = () => this.actions.showPoint(...places[at++ % places.length]);
    return b;
  }

  private draw() {
    const { map } = this.actions;
    map.setPreview(null, null, null, this.asked?.from, this.seen?.reclass);
    map.setCutOff(this.seen?.cutOff, this.seen?.lost, this.seen?.affordable === false);
  }
}
