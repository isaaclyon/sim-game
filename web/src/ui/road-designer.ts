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
import type { DesignMessage } from '../protocol-designs';
import { divides, listedDesigns, setDesigns, setPresets, unpackLayouts } from '../road-designs';
import { dragStrip } from './design-drag';
import {
  barer,
  between,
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
  withoutWalks,
  withWalks,
} from './design-edits';
import {
  ADD_TIPS,
  ADDS,
  keyOf,
  pickedStrip,
  startTile,
  stripButton,
  usualWalk,
} from './design-strip';
import { asBuilt, settled, showStrip, turnButtons, usualArrows } from './design-turns';
import { h, press, setTip, tooltip } from './dom';
import { roadName } from './hints';
import { iconSvg } from './icons';
import { layoutLanes, roadLanes } from './road-lanes';
import { type RefitActions, RoadRefit, refitLabel } from './road-refit';

export interface DesignerActions extends RefitActions {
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
  private readonly refit = h('button', { type: 'button', id: 'design-refit', hidden: true });
  private readonly back = h('button', { type: 'button', id: 'design-back', hidden: true });
  private presets: [RoadClass, Layout][] = [];
  private ready: [string, Layout][] = [];
  private widths: Uint8Array = new Uint8Array();
  private layout: Layout = { main: false, strips: [] };
  /** The lanes and name the last “Start from” replaced. */
  private replaced: { layout: Layout; name: string; from: RoadClass | null } | null = null;
  /** The name a design brought along; any other is the player's own and stays. */
  private lent = '';
  /** The class of road it was started from, whose roads can be changed to it. */
  private from: RoadClass | null = null;
  private readonly sign: RoadRefit;
  private selected: number | null = null;
  private quote: DesignQuote | null = null;
  private revision = 0;
  private readonly send: (msg: ToWorker) => void;
  private readonly actions: DesignerActions;

  constructor(send: (msg: ToWorker) => void, actions: DesignerActions) {
    this.send = send;
    this.actions = actions;
    this.sign = new RoadRefit(send, actions, () => this.open());
    setTip(
      this.refit,
      tooltip('Change roads', 'Shows the price and what would go before anything changes.'),
    );
    this.refit.onclick = () => this.askRefit();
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
    this.refit.append(refitLabel(0, null));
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
            ...adds([StripKind.Trees, StripKind.Median, StripKind.Barrier, StripKind.Platform]),
          ),
        ),
        h('div', { class: 'row' }, h('span', {}, 'Kind'), this.ranks, this.price),
        this.fault,
        this.notes,
      ),
      h('div', { class: 'actions' }, this.save, this.refit, this.forget),
    );
    document.body.append(this.el);
  }

  get isOpen() {
    return !this.el.hidden;
  }

  open() {
    this.actions.opened();
    this.sign.close();
    if (!this.layout.strips.length && this.presets.length)
      this.start(this.presets[0][1], '', this.presets[0][0]);
    this.el.hidden = false;
    this.ask();
    this.show();
  }

  /** False if it was not open. */
  close(): boolean {
    if (!this.isOpen) return this.sign.close();
    this.el.hidden = true;
    return true;
  }

  private askRefit() {
    if (this.from === null) return;
    const name = this.name.value.trim() || plainName(this.layout);
    this.close();
    this.sign.open({ from: this.from, layout: this.layout, name });
  }

  receive(msg: FromWorker): msg is DesignMessage {
    this.sign.receive(msg);
    if (msg.type === 'designs') {
      setDesigns(msg);
      this.actions.listed();
      if (this.isOpen) this.show();
    } else if (msg.type === 'presetDesigns') {
      setPresets(msg.sections);
      const bare = ({ main, strips }: Layout) => ({ main, strips });
      this.presets = msg.layouts.flatMap((l, c) =>
        unpackLayouts(l).map((d): [RoadClass, Layout] => [c, bare(d)]),
      );
      const { layouts, names } = msg.ready;
      this.ready = unpackLayouts(layouts).map((d, i) => [names[i], bare(d)]);
      this.widths = msg.widths;
      this.close();
      this.layout = { main: false, strips: [] };
      this.replaced = this.from = null;
      this.name.value = this.lent = '';
    } else if (msg.type === 'designQuote') {
      if (msg.revision !== this.revision) return true;
      this.quote = msg.quote;
      const strips = settled(this.layout, msg.quote);
      if (strips) this.change({ ...this.layout, strips });
      else this.judge();
    } else if (msg.type === 'designSaved') {
      if (msg.class === null) return true;
      this.replaced = null;
      this.close();
      this.actions.draw(msg.class);
    } else if (msg.type === 'refitDone') {
      this.close();
      this.from = msg.class;
      this.name.value = this.lent = roadName(msg.class);
    } else return msg.type === 'refitPreview';
    return true;
  }

  /** Keys while the screen is open; false for any it leaves to the game. */
  key(e: KeyboardEvent): boolean {
    if (!this.isOpen) return false;
    const at = this.selected;
    const add = ADDS.find((kind) => String(keyOf(kind)) === e.key);
    if (e.key === 'Enter' && !(e.target as HTMLElement | null)?.closest?.('button')) this.keep();
    else if (add !== undefined) this.add(add);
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

  private start({ main, strips }: Layout, name = '', from: RoadClass | null = null) {
    const { layout } = this;
    if (layout.strips.length && !sameLayout(layout, { main, strips }))
      this.replaced = { layout, name: this.name.value, from: this.from };
    this.from = from;
    if (this.name.value.trim() === this.lent) this.name.value = this.lent = name;
    this.selected = null;
    this.change({ main, strips: asBuilt(strips) });
  }

  private putBack() {
    const { replaced } = this;
    if (!replaced) return;
    this.replaced = null;
    this.name.value = replaced.name;
    this.from = replaced.from;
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
  private put([strips, at]: [Strip[], number], moved = true) {
    this.selected = strips.length ? at : null;
    this.change({ ...this.layout, strips: moved ? usualArrows(strips) : strips });
  }

  private ask() {
    this.revision++;
    const { layout, revision, from } = this;
    this.send({ type: 'quoteDesign', layout, revision, from });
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
    const { strips: all } = this.layout;
    if (all[at].kind === StripKind.Sidewalk) return this.put([withoutWalks(all), 0]);
    const strips = all.filter((_, i) => i !== at);
    this.put([strips, Math.min(at, strips.length - 1)]);
  }

  private resize(at: number, by: number) {
    const strips = [...this.layout.strips];
    const strip = strips[at];
    const [least, , most] = this.widths.subarray(3 * strip.kind, 3 * strip.kind + 3);
    strips[at] = { ...strip, width: Math.min(Math.max(strip.width + by, least), most) };
    this.put([strips, at], false);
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
    const tip = tooltip(name, ADD_TIPS[kind], String(keyOf(kind)));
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
    type Tile = [l: Layout, name: string, label: string, lanes: HTMLElement];
    const tile = ([l, name, label, lanes]: Tile, from: RoadClass | null = null, own = false) =>
      startTile(label, lanes, own, sameLayout(l, this.layout), () => this.start(l, name, from));
    this.starts.replaceChildren(
      ...this.presets.map(([c, l]) => tile([l, '', roadName(c), roadLanes(c)], c)),
      ...this.ready.map(([name, l]) => tile([l, name, name, layoutLanes(l)])),
      ...listedDesigns().map(([c, d]) => tile([d, d.name, roadName(c), roadLanes(c)], c, true)),
    );
    const focused = this.road.contains(document.activeElement);
    const buttons = strips.map((_, i) => this.strip(i));
    const usual = strips.length === withoutWalks(strips).length;
    const kerbs = usual
      ? [false, true].map((right) => usualWalk(right, () => this.ownWalks(right)))
      : [];
    this.road.replaceChildren(...kerbs.slice(0, 1), ...buttons, ...kerbs.slice(1));
    this.pave();
    if (focused && this.selected !== null) buttons[this.selected]?.focus();
    for (const [i, b] of [...this.ranks.children].entries())
      press(b as HTMLElement, main === (i === 1));
    this.showPicked();
    this.forget.hidden = !this.mine;
    this.back.hidden = !this.replaced;
  }

  /** Gives both sidewalks the width they have now, for the player to change this one. */
  private ownWalks(right: boolean) {
    const [least, , most] = this.widths.subarray(3 * StripKind.Sidewalk);
    const now = Math.floor((10 * (this.quote?.pavement ?? 2)) / STEP + 0.01) * STEP;
    const strips = withWalks(this.layout.strips, Math.min(Math.max(now, least), most));
    this.put([strips, right ? strips.length - 1 : 0]);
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

  private drag(down: PointerEvent, from: number) {
    if (this.layout.strips[from].kind === StripKind.Sidewalk) return;
    const strips = this.road.getElementsByClassName('strip');
    dragStrip(down, from, between(this.layout.strips), strips, (at, to) =>
      this.put(move(this.layout.strips, at, to)),
    );
  }

  /** The selected strip's name and what can be done to it. */
  private showPicked() {
    const at = this.selected;
    const s = at === null ? undefined : this.layout.strips[at];
    if (at === null || !s) {
      this.picked.replaceChildren(
        h('span', {}, 'Click a lane or sidewalk to change it. Drag a lane to move it.'),
      );
      return;
    }
    const { strips } = this.layout;
    const [least, , most] = this.widths.subarray(3 * s.kind, 3 * s.kind + 3);
    const [lo, hi] = between(strips);
    this.picked.replaceChildren(
      ...pickedStrip(s, [at > lo, at < hi], [s.width > least, s.width < most], {
        move: (by) => this.put(move(strips, at, at + by)),
        flip: () => this.flip(at),
        resize: (by) => this.resize(at, by * STEP),
        remove: () => this.remove(at),
      }),
      turnButtons(strips, at, this.quote?.turns ?? [], (s) => this.put([s, at], false)),
    );
  }

  /** Draws the pavement as wide as the sim last said it is, and never out of sight. */
  private pave() {
    const style = `flex-grow: ${Math.max((this.quote?.pavement ?? 0) * 10, 20)}`;
    for (const el of this.road.querySelectorAll('.walk')) el.setAttribute('style', style);
  }

  /** What the sim made of the design. */
  private judge() {
    const q = this.quote;
    if (!q) return;
    this.pave();
    const metres = (m: number) => `${Math.round(m * 10) / 10}`;
    for (const el of this.road.querySelectorAll('.walk'))
      for (const label of el.querySelectorAll('small'))
        label.textContent = `${metres(q.pavement)} m`;
    this.width.textContent = `${metres(q.width)} of ${metres(q.room)} m between the pavements. ↑ is the way you draw it.`;
    const refused = faultText(q);
    this.fault.hidden = !refused;
    this.fault.textContent = refused;
    this.showPicked();
    this.save.disabled = this.refit.disabled = refused !== '';
    this.refit.hidden = this.from === null || !q.roads || this.mine?.[0] === this.from;
    this.refit.textContent = refitLabel(q.roads, this.from);
    this.price.textContent = refused
      ? ''
      : `$${q.price.toFixed(2)} a metre, and $${(q.upkeep * 100).toFixed(2)} an hour for every 100 m`;
    this.notes.replaceChildren(...noteLines(q).map((line) => h('li', {}, line)));
    for (const [i, b] of [...this.road.querySelectorAll('.strip')].entries()) {
      b.classList.toggle('at-fault', i === q.strip);
      showStrip(b, this.layout.strips, i, q.turns[i] ?? this.layout.strips[i]?.turns ?? 0);
    }
  }
}
