// The strip a board folds to while its tool is in use: pictures of the item and its near
// neighbours, its name and price, its options as icons, and the line of words tools write to.
import { Zone } from '../protocol';
import type { Selection } from './build-menu';
import { sameTool, shortcut } from './build-menu';
import type { Category, Item, Option } from './catalog';
import { h, press, setTip, tooltip } from './dom';
import { HintLine } from './hint-line';
import { type IconName, iconSvg } from './icons';
import type { Popovers } from './popover';

interface StripActions {
  option(option: Option): void;
  pick(item: Item): void;
  /** Opens the board to pick something else. */
  unfold(): void;
  /** The item's picture. */
  art(item: Item): HTMLElement;
}

/** Whether `o` can do anything for what is in use: shapes and snaps only while drawing roads,
 * block sizes only for a grid. */
function optionShown(o: Option, s: Selection) {
  if (o.action.kind === 'zonePick')
    return (
      s.tool?.kind === 'zone' && (s.tool.zone === Zone.Agriculture) === o.id.startsWith('farm-')
    );
  // There is nothing to vary or build until some land is outlined.
  if (o.action.kind === 'quarter') return s.quarterPlanned;
  if (s.tool?.kind !== 'road') return false;
  if (o.action.kind === 'gridCell') return s.roadMode === 'grid' || s.roadMode === 'parallel';
  return o.action.kind === 'roadMode' || (s.roadMode !== 'upgrade' && s.roadMode !== 'parallel');
}

function optionOn(o: Option, s: Selection) {
  const a = o.action;
  if (a.kind === 'roadMode') return s.roadMode === a.mode;
  if (a.kind === 'gridCell') return s.gridCell === a.cell;
  if (a.kind === 'zonePick') return s.zonePick === a.pick;
  if (a.kind === 'quarter') return false;
  return (s.snap & a.flag) !== 0;
}

export class OptionStrip {
  readonly el: HTMLElement;
  readonly hint = new HintLine(h('p', { id: 'build-hint', class: 'hint' }));
  /** The category whose options show. */
  category: string | null = null;
  private item: Item | null = null;
  private readonly categories: Category[];
  private readonly popovers: Popovers;
  private readonly actions: StripActions;
  private readonly current: HTMLElement;
  private readonly name = h('span');
  private readonly facts = h('small');
  private readonly siblings = h('div', { class: 'options', id: 'strip-siblings', hidden: true });
  private siblingButtons: [Item, HTMLElement][] = [];
  /** Each item's tooltip, facts and lock, as on its board. */
  private readonly about = new Map<Item, { tip: string; locked: boolean; facts: string }>();
  private readonly groups = new Map<string, HTMLElement>();
  private readonly options: [Option, HTMLElement][] = [];
  /** Sets of options, hidden while none of theirs can do anything. */
  private readonly sets: { el: HTMLElement; options: Option[] }[] = [];
  /** Panels opened from a category's options, such as Snaps. */
  private readonly panels: { category: string; el: HTMLElement; options: Option[] }[] = [];

  constructor(categories: Category[], popovers: Popovers, actions: StripActions) {
    this.categories = categories;
    this.popovers = popovers;
    this.actions = actions;
    this.current = h(
      'button',
      {
        type: 'button',
        id: 'strip-current',
        class: 'current',
        'data-tip': tooltip('All choices', 'Opens the board to pick something else.', 'Tab'),
        'aria-keyshortcuts': 'Tab',
      },
      h('span', {}, this.name, this.facts),
      h('kbd', { 'aria-hidden': 'true' }, 'Tab'),
    );
    this.current.onclick = () => actions.unfold();
    this.el = h(
      'div',
      { id: 'build-options', class: 'sign info strip', hidden: true },
      h(
        'div',
        { class: 'strip-row' },
        this.siblings,
        this.current,
        ...categories.map((c) => this.group(c)),
      ),
      this.hint.el,
    );
  }

  /** Shows the strip for `item` of `category`, or, for no item, the hint alone; its panels go
   * when it does. */
  show(item: Item | null, category: string | null, s: Selection, visible: boolean) {
    this.el.hidden = !visible;
    this.category = category;
    // A panel opened from options that are going away closes with them.
    for (const p of this.panels) {
      const gone = !visible || p.category !== category || !p.options.some((o) => optionShown(o, s));
      if (gone && this.popovers.isOpen(p.el)) this.popovers.close();
    }
    if (item !== this.item) {
      this.item = item;
      // A neighbour picked from the strip keeps its button, and the keyboard its place.
      if (item && this.siblingButtons.some(([i]) => i === item)) this.write();
      else this.repaint();
    }
    this.current.hidden = this.siblings.hidden = !item;
    for (const [i, b] of this.siblingButtons) press(b, sameTool(i.tool, s.tool));
    for (const [o, b] of this.options) {
      if (o.action.kind === 'zonePick') b.hidden = !optionShown(o, s);
      press(b, optionOn(o, s));
    }
    for (const { el, options } of this.sets) el.hidden = !options.some((o) => optionShown(o, s));
    for (const [id, group] of this.groups) group.hidden = id !== category;
  }

  /** Redraws the pictures, such as roads when the village's dirt gives way. */
  repaint() {
    const { item } = this;
    if (!item) return;
    const c = this.categories.find((x) => x.items.includes(item));
    const near = c?.items.filter((i) => i.group === item.group) ?? [item];
    this.siblingButtons = near.map((i) => [i, this.sibling(i)]);
    for (const [i, b] of this.siblingButtons) press(b, i === item);
    this.siblings.replaceChildren(...this.siblingButtons.map(([, b]) => b));
    this.write();
  }

  /** What the menu says about `item` on its board: its tooltip, what it costs and whether the
   * city's era still locks it. */
  describe(item: Item, tip: string, locked: boolean, facts: string) {
    this.about.set(item, { tip, locked, facts });
    if (item === this.item || this.siblingButtons.some(([i]) => i === item)) this.write();
  }

  /** The words: the current item's name and price, and its neighbours' tooltips. */
  private write() {
    const { item } = this;
    if (!item) return;
    this.name.textContent = item.label;
    const facts = this.about.get(item)?.facts ?? '';
    this.facts.textContent = facts;
    const label = [item.label, facts, 'all choices'].filter(Boolean).join(', ');
    this.current.setAttribute('aria-label', label);
    for (const [i, b] of this.siblingButtons) {
      const about = this.about.get(i);
      if (about) setTip(b, about.tip);
      if (about?.locked) b.setAttribute('aria-disabled', 'true');
      else b.removeAttribute('aria-disabled');
    }
  }

  private sibling(item: Item) {
    const b = h(
      'button',
      {
        type: 'button',
        class: 'tile',
        'aria-label': item.label,
        'aria-pressed': 'false',
        'data-tip': tooltip(item.label, item.tip, item.key),
      },
      this.actions.art(item),
    );
    b.onclick = () => this.actions.pick(item);
    return b;
  }

  private option(o: Option) {
    const b = h('button', {
      type: 'button',
      id: o.id,
      'aria-label': o.label,
      'aria-pressed': 'false',
      'aria-keyshortcuts': shortcut(o.key),
      'data-tip': tooltip(o.label, o.tip, o.key),
    });
    if (o.icon) b.innerHTML = iconSvg(o.icon);
    else b.append(o.label);
    b.onclick = () => this.actions.option(o);
    this.options.push([o, b]);
    return b;
  }

  /** A category's options: the plain ones as icons, then those that open from one button. */
  private group(c: Category) {
    const group = h('div', { id: `options-${c.id}`, class: 'options', hidden: true });
    const options = c.options ?? [];
    if (options.length) this.groups.set(c.id, group);
    const set = (el: HTMLElement, of: Option[]) => {
      this.sets.push({ el, options: of });
      group.append(el);
    };
    const plain = options.filter((o) => !o.group);
    if (plain.length)
      set(
        h(
          'div',
          { class: 'segmented', role: 'group', 'aria-label': `${c.label} options` },
          divider(),
          ...plain.map((o) => this.option(o)),
        ),
        plain,
      );
    for (const name of new Set(options.flatMap((o) => (o.group ? [o.group] : [])))) {
      const of = options.filter((o) => o.group === name);
      const id = name.toLowerCase().replace(/\W+/g, '-');
      const panel = h(
        'section',
        { id: `${id}-panel`, class: 'sign info panel', 'aria-label': name, hidden: true },
        h('h2', {}, name),
        h('div', { class: 'choices' }, ...of.map((o) => this.option(o))),
      );
      document.body.append(panel);
      const open = h('button', {
        type: 'button',
        id,
        class: 'drop',
        'aria-label': name,
        'data-tip': tooltip(name, GROUP_TIPS[name] ?? ''),
        'aria-controls': panel.id,
        'aria-expanded': 'false',
      });
      const icon = GROUP_ICONS[name];
      if (icon) open.innerHTML = iconSvg(icon);
      else open.append(name);
      this.popovers.bind(open, panel, true);
      this.panels.push({ category: c.id, el: panel, options: of });
      set(open, of);
    }
    return group;
  }
}

const GROUP_TIPS: Record<string, string> = {
  Snaps: 'What a road lines up with. Hold Shift to place freely.',
};
/** Groups of options whose button is a picture. */
const GROUP_ICONS: Record<string, IconName> = { Snaps: 'magnet' };
const divider = () => h('span', { class: 'divider', 'aria-hidden': 'true' });
