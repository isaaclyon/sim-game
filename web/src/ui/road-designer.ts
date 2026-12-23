// The screen where the player composes a road from lanes (ADR 0084): the road from above, to
// scale, with a price, warnings and refusals from the sim. It changes nothing in the city until
// the design is saved, and never a road that is built.
import {
  type DesignQuote,
  Fault,
  type FromWorker,
  type Layout,
  type RoadClass,
  type Strip,
  StripKind,
  type ToWorker,
} from '../protocol';
import { divides, isDesign, listedDesigns, setDesigns, unpackDesigns } from '../road-designs';
import {
  barer,
  faultText,
  flip,
  freeName,
  insert,
  makeRoom,
  move,
  noteLines,
  plainName,
  STRIP_NAMES,
  sameLayout,
} from './design-edits';
import { ADD_TIPS, stripButton } from './design-strip';
import { h, press, setTip, tooltip } from './dom';
import { roadName } from './hints';
import { iconSvg } from './icons';
import { roadLanes } from './road-lanes';

type Message = Extract<
  FromWorker,
  { type: 'designs' | 'presetDesigns' | 'designQuote' | 'designSaved' }
>;

export interface DesignerActions {
  /** Starts drawing roads of a class. */
  draw(roadClass: RoadClass): void;
  /** The designs on the road board changed. */
  listed(): void;
  /** The screen opens: put tools and boards away. */
  opened(): void;
}

/** Decimetres one press of narrower or wider changes. */
const STEP = 2;
const NAME_MAX = 24;
/** A press that moves this far drags the strip, pixels. */
const DRAG_PX = 6;

export class RoadDesigner {
  private readonly el: HTMLElement;
  private readonly name = h('input', {
    type: 'text',
    id: 'design-name',
    maxlength: String(NAME_MAX),
    'aria-label': 'Name of the road',
    autocomplete: 'off',
    spellcheck: 'false',
  });
  private readonly starts = h('div', {
    class: 'starts',
    role: 'group',
    'aria-label': 'Start from',
  });
  private readonly road = h('div', { class: 'cross', role: 'group', 'aria-label': 'Lanes' });
  private readonly width = h('p', { class: 'width' });
  private readonly picked = h('div', { class: 'picked' });
  private readonly ranks = h('div', { class: 'segmented', role: 'group', 'aria-label': 'Kind' });
  private readonly price = h('p', { class: 'price' });
  private readonly notes = h('ul', { class: 'notes' });
  private readonly fault = h('p', { class: 'warning', role: 'status', hidden: true });
  private readonly save = h('button', { type: 'button', id: 'design-save', class: 'primary' });
  private readonly forget = h('button', { type: 'button', id: 'design-forget', hidden: true });
  private readonly back = h('button', { type: 'button', id: 'design-back', hidden: true });
  private presets: [RoadClass, Layout][] = [];
  private widths: Uint8Array = new Uint8Array();
  private layout: Layout = { main: false, strips: [] };
  /** The lanes and name the last “Start from” replaced. */
  private replaced: { layout: Layout; name: string } | null = null;
  /** The name a design brought along; any other is the player's own and stays. */
  private lent = '';
  private selected: number | null = null;
  private quote: DesignQuote | null = null;
  private revision = 0;
  private readonly send: (msg: ToWorker) => void;
  private readonly actions: DesignerActions;

  constructor(send: (msg: ToWorker) => void, actions: DesignerActions) {
    this.send = send;
    this.actions = actions;
    const close = h('button', {
      type: 'button',
      class: 'icon-button',
      id: 'design-close',
      'aria-label': 'Close',
      'data-tip': tooltip('Close', 'The design waits here until you come back.', 'Esc'),
    });
    close.innerHTML = iconSvg('close');
    close.onclick = () => this.close();
    this.save.append('Save and draw');
    setTip(
      this.save,
      tooltip('Save and draw', 'Puts it on the road board and starts drawing.', 'Enter'),
    );
    this.save.onclick = () => this.keep();
    this.name.onkeydown = (e) => {
      if (e.key === 'Enter' && !e.isComposing) this.keep();
    };
    this.back.append('Put back');
    setTip(this.back, tooltip('Put back', 'Your lanes from before you started again.', 'Ctrl+Z'));
    this.back.onclick = () => this.putBack();
    this.forget.append('Take off the board');
    setTip(this.forget, tooltip('Take off the board', 'Roads built to it stay as they are.'));
    this.forget.onclick = () => this.forgetIt();
    for (const [main, label, tip] of [
      [false, 'Street', 'Slower and cheaper. Gives way to main roads.'],
      [
        true,
        'Main road',
        '+ Faster, with right of way, and lights where four roads meet\n− Costs more to build and to keep',
      ],
    ] as const) {
      const b = h('button', { type: 'button', 'data-tip': tooltip(label, tip) }, label);
      b.onclick = () => this.change({ ...this.layout, main });
      this.ranks.append(b);
    }
    const adds = (kinds: StripKind[]) => kinds.map((kind) => this.addButton(kind));
    this.el = h(
      'section',
      {
        id: 'road-designer',
        class: 'sign panel designer',
        'aria-label': 'Design a road',
        hidden: true,
      },
      h('header', {}, h('h2', {}, 'Design a road'), this.name, close),
      h(
        'div',
        { class: 'body' },
        h('div', { class: 'row' }, h('span', {}, 'Start from'), this.starts, this.back),
        this.road,
        this.width,
        this.picked,
        h(
          'div',
          { class: 'row' },
          h('span', {}, 'Lanes'),
          h('div', { class: 'adds' }, ...adds([StripKind.Car, StripKind.Bus, StripKind.Bike])),
          h('span', {}, 'Between'),
          h(
            'div',
            { class: 'adds' },
            ...adds([StripKind.Trees, StripKind.Median, StripKind.Barrier]),
          ),
        ),
        h('div', { class: 'row' }, h('span', {}, 'Kind'), this.ranks, this.price),
        this.fault,
        this.notes,
      ),
      h('div', { class: 'actions' }, this.save, this.forget),
    );
    document.body.append(this.el);
  }

  get isOpen() {
    return !this.el.hidden;
  }

  open() {
    this.actions.opened();
    if (!this.layout.strips.length && this.presets.length) this.start(this.presets[0][1]);
    this.el.hidden = false;
    this.ask();
    this.show();
  }

  /** False if it was not open. */
  close(): boolean {
    if (!this.isOpen) return false;
    this.el.hidden = true;
    return true;
  }

  receive(msg: FromWorker): msg is Message {
    if (msg.type === 'designs') {
      setDesigns(unpackDesigns(msg.layouts, msg.names));
      this.actions.listed();
      if (this.isOpen) this.show();
    } else if (msg.type === 'presetDesigns') {
      this.presets = msg.layouts.flatMap((l, c): [RoadClass, Layout][] =>
        unpackDesigns(l).map(({ main, strips }) => [c, { main, strips }]),
      );
      this.widths = msg.widths;
      this.close();
      this.layout = { main: false, strips: [] };
      this.replaced = null;
      this.name.value = this.lent = '';
    } else if (msg.type === 'designQuote') {
      if (msg.revision !== this.revision) return true;
      this.quote = msg.quote;
      this.judge();
    } else if (msg.type === 'designSaved') {
      if (msg.class === null) return true;
      this.replaced = null;
      this.close();
      this.actions.draw(msg.class);
    } else return false;
    return true;
  }

  /** Keys while the screen is open; false for any it leaves to the game. */
  key(e: KeyboardEvent): boolean {
    if (!this.isOpen) return false;
    const at = this.selected;
    const add = Number(e.key) - 1;
    if (e.key === 'Enter' && !(e.target as HTMLElement | null)?.closest?.('button')) this.keep();
    else if (add >= 0 && add < STRIP_NAMES.length) this.add(add as StripKind);
    else if (at === null) return false;
    else if (e.key === 'ArrowLeft') this.put(move(this.layout.strips, at, at - 1));
    else if (e.key === 'ArrowRight') this.put(move(this.layout.strips, at, at + 1));
    else if (e.key === 'f' || e.key === 'F') this.flip(at);
    else if (e.key === 'Delete' || e.key === 'Backspace') this.remove(at);
    else if (e.key === '-') this.resize(at, -STEP);
    else if (e.key === '+' || e.key === '=') this.resize(at, STEP);
    else return false;
    e.preventDefault?.();
    return true;
  }

  private start({ main, strips }: Layout, name = '') {
    const { layout } = this;
    if (layout.strips.length && !sameLayout(layout, { main, strips }))
      this.replaced = { layout, name: this.name.value };
    if (this.name.value.trim() === this.lent) this.name.value = this.lent = name;
    this.selected = null;
    this.change({ main, strips });
  }

  private putBack() {
    const { replaced } = this;
    if (!replaced) return;
    this.replaced = null;
    this.name.value = replaced.name;
    this.selected = null;
    this.change(replaced.layout);
  }

  /** Ctrl+Z and Ctrl+Y while the screen is open: they never reach the roads in town. */
  undoKey(e: KeyboardEvent): boolean {
    const key = e.key.toLowerCase();
    if (!this.isOpen || !(e.ctrlKey || e.metaKey) || (key !== 'z' && key !== 'y')) return false;
    if (key === 'z' && !e.shiftKey) this.putBack();
    e.preventDefault?.();
    return true;
  }

  private change(layout: Layout) {
    this.layout = layout;
    this.ask();
    this.show();
  }

  /** The strips after an edit, with the one it was about selected. */
  private put([strips, at]: [Strip[], number]) {
    this.selected = strips.length ? at : null;
    this.change({ ...this.layout, strips });
  }

  private ask() {
    this.revision++;
    this.send({ type: 'quoteDesign', layout: this.layout, revision: this.revision });
  }

  private add(kind: StripKind) {
    const { strips } = this.layout;
    const strip = {
      kind,
      back: !divides(kind) && barer(strips, kind),
      width: this.widths[3 * kind + 1],
    };
    const [added, at] = insert(strips, strip, this.selected);
    this.put([makeRoom(added, (k) => this.widths[3 * k + 1], STEP), at]);
  }

  private flip(at: number) {
    if (!divides(this.layout.strips[at].kind)) this.put(flip(this.layout.strips, at));
  }

  private remove(at: number) {
    const strips = this.layout.strips.filter((_, i) => i !== at);
    this.put([strips, Math.min(at, strips.length - 1)]);
  }

  private resize(at: number, by: number) {
    const strips = [...this.layout.strips];
    const strip = strips[at];
    const [least, , most] = this.widths.subarray(3 * strip.kind, 3 * strip.kind + 3);
    strips[at] = { ...strip, width: Math.min(Math.max(strip.width + by, least), most) };
    this.put([strips, at]);
  }

  /** The city's own design with this layout, if it has one. */
  private get mine() {
    return listedDesigns().find(([, d]) => sameLayout(d, this.layout));
  }

  private keep() {
    if (!this.quote || this.quote.fault !== Fault.None) return;
    const others = listedDesigns().filter(([, d]) => !sameLayout(d, this.layout));
    const wanted = this.name.value.trim() || this.mine?.[1].name || plainName(this.layout);
    const name = freeName(
      wanted,
      others.map(([, d]) => d.name),
    );
    this.send({ type: 'saveDesign', layout: this.layout, name });
  }

  private forgetIt() {
    const mine = this.mine;
    if (mine) this.send({ type: 'hideDesign', class: mine[0] });
  }

  private addButton(kind: StripKind) {
    const name = STRIP_NAMES[kind];
    const tip = tooltip(name, ADD_TIPS[kind], String(kind + 1));
    const b = h(
      'button',
      { type: 'button', id: `add-${name.toLowerCase()}`, 'data-tip': tip },
      name,
    );
    b.onclick = () => this.add(kind);
    return b;
  }

  private show() {
    const { strips, main } = this.layout;
    this.name.setAttribute('placeholder', plainName(this.layout));
    const own = listedDesigns().map(([c, d]): [RoadClass, Layout, string] => [c, d, d.name]);
    this.starts.replaceChildren(
      ...[...this.presets.map(([c, l]): [RoadClass, Layout, string] => [c, l, '']), ...own].map(
        ([c, l, name]) => {
          const label = roadName(c);
          const tip = isDesign(c)
            ? 'Yours. Changing it makes another; roads built to it stay.'
            : 'Start again from its lanes.';
          const b = h(
            'button',
            { type: 'button', class: 'tile', 'aria-label': label },
            roadLanes(c),
          );
          setTip(b, tooltip(label, tip));
          press(b, sameLayout(l, this.layout));
          b.onclick = () => this.start(l, name);
          return b;
        },
      ),
    );
    const kerb = () =>
      h('div', { class: 'walk', 'aria-hidden': 'true' }, h('span', {}, 'Pavement'));
    const focused = this.road.contains(document.activeElement);
    const buttons = strips.map((_, i) => this.strip(i));
    const total = strips.reduce((sum, s) => sum + s.width, 0);
    const kerbs = [kerb(), kerb()];
    this.road.replaceChildren(kerbs[0], ...buttons, kerbs[1]);
    // Pavement fills what the lanes leave of a street's or a main road's width.
    const walk = Math.max((total > 80 ? 160 : 120) - total, 40) / 2;
    for (const el of kerbs) el.setAttribute('style', `flex-grow: ${walk}`);
    if (focused && this.selected !== null) buttons[this.selected]?.focus();
    for (const [i, b] of [...this.ranks.children].entries())
      press(b as HTMLElement, main === (i === 1));
    this.showPicked();
    this.forget.hidden = !this.mine;
    this.back.hidden = !this.replaced;
  }

  private strip(i: number) {
    const b = stripButton(this.layout.strips, i);
    press(b, i === this.selected);
    b.onfocus = () => this.pick(i);
    b.onclick = () => this.pick(i);
    b.onpointerdown = (e) => this.drag(e, i);
    return b;
  }

  private pick(i: number) {
    if (this.selected === i) return;
    this.selected = i;
    for (const [k, b] of [...this.road.querySelectorAll<HTMLElement>('.strip')].entries())
      press(b, k === i);
    this.showPicked();
  }

  /** Moves a strip along with the pointer, trading places as it passes its neighbours. */
  private drag(down: PointerEvent, from: number) {
    let at = from;
    let dragging = false;
    const moved = (e: PointerEvent) => {
      if (!dragging && Math.abs(e.clientX - down.clientX) < DRAG_PX) return;
      dragging = true;
      const boxes = [...this.road.querySelectorAll('.strip')].map((b) => b.getBoundingClientRect());
      const own = boxes[at].width;
      // Past the middle of where a neighbour would stand after the trade, so it never flickers.
      while (at > 0 && e.clientX < boxes[at - 1].left + own) at = this.shift(at, at - 1, boxes);
      while (at < boxes.length - 1 && e.clientX > boxes[at + 1].right - own)
        at = this.shift(at, at + 1, boxes);
    };
    const up = () => {
      removeEventListener('pointermove', moved);
      removeEventListener('pointerup', up);
      removeEventListener('pointercancel', up);
    };
    addEventListener('pointermove', moved);
    addEventListener('pointerup', up);
    addEventListener('pointercancel', up);
  }

  private shift(from: number, to: number, boxes: DOMRect[]): number {
    this.put(move(this.layout.strips, from, to));
    const fresh = [...this.road.querySelectorAll('.strip')].map((b) => b.getBoundingClientRect());
    boxes.splice(0, boxes.length, ...fresh);
    return to;
  }

  /** The selected strip's name and what can be done to it. */
  private showPicked() {
    const at = this.selected;
    const s = at === null ? undefined : this.layout.strips[at];
    if (at === null || !s) {
      this.picked.replaceChildren(h('span', {}, 'Click a lane to change it, or drag it aside.'));
      return;
    }
    const button = (label: string, tip: string, key: string, on: boolean, act: () => void) => {
      const b = h('button', { type: 'button', 'data-tip': tooltip(label, tip, key) }, label);
      b.disabled = !on;
      b.onclick = act;
      return b;
    };
    const { strips } = this.layout;
    const [least, , most] = this.widths.subarray(3 * s.kind, 3 * s.kind + 3);
    this.picked.replaceChildren(
      h('strong', {}, `${STRIP_NAMES[s.kind]}, ${s.width / 10} m`),
      button('◄ Move', 'One place to the left.', '←', at > 0, () =>
        this.put(move(strips, at, at - 1)),
      ),
      button('Move ►', 'One place to the right.', '→', at < strips.length - 1, () =>
        this.put(move(strips, at, at + 1)),
      ),
      button('Flip', 'Traffic goes the other way, on that side.', 'F', !divides(s.kind), () =>
        this.flip(at),
      ),
      button(
        'Narrower',
        'Changes only how the road looks and the room it takes.',
        '-',
        s.width > least,
        () => this.resize(at, -STEP),
      ),
      button(
        'Wider',
        'Changes only how the road looks and the room it takes.',
        '+',
        s.width < most,
        () => this.resize(at, STEP),
      ),
      button('Remove', 'Takes it off this road.', 'Delete', true, () => this.remove(at)),
    );
  }

  /** What the sim made of the design. */
  private judge() {
    const q = this.quote;
    if (!q) return;
    const metres = (m: number) => `${Math.round(m * 10) / 10}`;
    this.width.textContent = `${metres(q.width)} of ${metres(q.room)} m between the pavements. ↑ is the way you draw it.`;
    const refused = faultText(q);
    this.fault.hidden = !refused;
    this.fault.textContent = refused;
    this.save.disabled = refused !== '';
    this.price.textContent = refused
      ? ''
      : `$${q.price.toFixed(2)} a metre, and $${(q.upkeep * 100).toFixed(2)} an hour for every 100 m`;
    this.notes.replaceChildren(...noteLines(q).map((line) => h('li', {}, line)));
    for (const [i, b] of [...this.road.querySelectorAll('.strip')].entries())
      b.classList.toggle('at-fault', i === q.strip);
  }
}
