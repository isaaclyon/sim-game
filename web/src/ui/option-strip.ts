// The strip a board folds to while its tool is in use: what is being built and how to swap it,
// its near neighbours, its options, and the one-line hint every tool writes to.
import type { Selection } from './build-menu';
import { sameTool, shortcut } from './build-menu';
import type { Category, Item, Option } from './catalog';
import { h, press, tooltip } from './dom';
import { iconSvg } from './icons';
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
  if (o.first) return true;
  if (o.action.kind === 'gridCell') return s.roadMode === 'grid';
  return s.roadMode !== 'upgrade';
}

function optionOn(o: Option, s: Selection) {
  const a = o.action;
  if (a.kind === 'roadMode') return s.roadMode === a.mode;
  if (a.kind === 'buildRoads') return s.roadMode !== 'upgrade';
  if (a.kind === 'gridCell') return s.gridCell === a.cell;
  return (s.snap & a.flag) !== 0;
}

export class OptionStrip {
  readonly el: HTMLElement;
  /** Not a live region: the road hint carries the cost, which changes with every cursor move. */
  readonly hint = h('p', { id: 'build-hint', class: 'hint' });
  /** The category whose options show. */
  category: string | null = null;
  private item: Item | null = null;
  private readonly categories: Category[];
  private readonly popovers: Popovers;
  private readonly actions: StripActions;
  private readonly current: HTMLElement;
  private readonly currentArt = h('span', { class: 'art' });
  private readonly currentName = h('span');
  private readonly swap = h('span');
  private readonly swapLine: HTMLElement;
  private readonly siblings = h('div', { class: 'options', id: 'strip-siblings', hidden: true });
  private siblingButtons: [Item, HTMLElement][] = [];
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
    this.swapLine = h('small', {}, this.swap, ' ', h('kbd', { 'aria-hidden': 'true' }, 'Tab'));
    this.current = h(
      'button',
      { type: 'button', id: 'strip-current', class: 'current', 'aria-keyshortcuts': 'Tab' },
      this.currentArt,
      h('span', {}, this.currentName, this.swapLine),
    );
    this.current.onclick = () => actions.unfold();
    this.el = h(
      'div',
      { id: 'build-options', class: 'sign info strip', hidden: true },
      h(
        'div',
        { class: 'strip-row' },
        this.current,
        this.siblings,
        ...categories.map((c) => this.group(c)),
      ),
      this.hint,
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
      this.repaint();
    }
    const c = this.categories.find((x) => x.id === category);
    this.current.hidden = !item || !c;
    if (item && c) {
      // The only thing on its board has nothing to change to.
      this.swapLine.hidden = c.items.length < 2;
      const label = `Change ${c.noun}`;
      if (this.swap.textContent !== label) this.swap.textContent = label;
    }
    for (const [i, b] of this.siblingButtons) press(b, sameTool(i.tool, s.tool));
    for (const [o, b] of this.options) press(b, optionOn(o, s));
    for (const { el, options } of this.sets) el.hidden = !options.some((o) => optionShown(o, s));
    for (const [id, group] of this.groups) group.hidden = id !== category;
  }

  /** Redraws the current item, such as a road when the village's dirt gives way. */
  repaint() {
    const { item } = this;
    if (!item) return;
    this.currentName.textContent = item.label;
    this.currentArt.replaceChildren(this.actions.art(item));
    const c = this.categories.find((x) => x.items.includes(item));
    const near = c?.items.filter((i) => i.group === item.group) ?? [];
    this.siblings.hidden = near.length < 2;
    this.siblingButtons = near.length < 2 ? [] : near.map((i) => [i, this.sibling(i)]);
    this.siblings.replaceChildren(
      ...(near.length < 2 ? [] : [divider()]),
      ...this.siblingButtons.map(([, b]) => b),
    );
  }

  private sibling(item: Item) {
    const b = h(
      'button',
      {
        type: 'button',
        'aria-pressed': 'false',
        title: tooltip(item.label, item.tip, item.key),
      },
      item.label,
    );
    b.onclick = () => this.actions.pick(item);
    return b;
  }

  private option(o: Option) {
    const b = h('button', {
      type: 'button',
      id: o.id,
      'aria-pressed': 'false',
      'aria-keyshortcuts': shortcut(o.key),
      title: tooltip(o.label, o.tip, o.key),
    });
    if (o.icon) b.innerHTML = iconSvg(o.icon);
    b.append(o.label);
    b.onclick = () => this.actions.option(o);
    this.options.push([o, b]);
    return b;
  }

  /** A category's options: a set that comes first, the plain ones, then those that open from
   * one button. */
  private group(c: Category) {
    const group = h('div', { id: `options-${c.id}`, class: 'options', hidden: true });
    const options = c.options ?? [];
    if (options.length) this.groups.set(c.id, group);
    const set = (el: HTMLElement, of: Option[]) => {
      this.sets.push({ el, options: of });
      group.append(el);
    };
    const plain = options.filter((o) => !o.group);
    for (const [of, label] of [
      [plain.filter((o) => o.first), `${c.label}: new or change`],
      [plain.filter((o) => !o.first), `${c.label} options`],
    ] as const)
      if (of.length)
        set(
          h(
            'div',
            { class: 'segmented', role: 'group', 'aria-label': label },
            divider(),
            ...of.map((o) => this.option(o)),
          ),
          of,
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
      const open = h(
        'button',
        { type: 'button', id, class: 'drop', 'aria-controls': panel.id, 'aria-expanded': 'false' },
        name,
      );
      this.popovers.bind(open, panel, true);
      this.panels.push({ category: c.id, el: panel, options: of });
      set(open, of);
    }
    return group;
  }
}

const divider = () => h('span', { class: 'divider', 'aria-hidden': 'true' });
