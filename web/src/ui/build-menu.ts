// The build menu: the green bar of categories, the blue board of the open one, and the strip
// the board folds to while a tool is in use. Built from the list in `catalog.ts`, so it holds
// as many items as that list grows to. It owns which button is selected; the tools keep their
// canvas handling and sim commands, and report what is in use through `show`.

import { Era, type Prices, ZonePick } from '../protocol';
import { fitGroups, type ItemButton, itemButton, lock, showPicture } from './board-item';
import {
  type Category,
  type Item,
  type Option,
  type Picture,
  pictureKey,
  type RoadMode,
  type Tool,
} from './catalog';
import { h, press, setTip, tooltip } from './dom';
import { Find, type Findable } from './find';
import type { HintLine } from './hint-line';
import { factsText, givesText, itemPrice, lockedText, priceText, tagText } from './hints';
import { OptionStrip } from './option-strip';
import { OWN_ROADS, ownRoads } from './own-roads';
import type { Popovers } from './popover';
import { roadLanes } from './road-lanes';
import { diamond } from './signs';
import { unlockEra } from './unlocks';

/** What is in use, for marking the selected buttons. */
export interface Selection {
  tool: Tool | null;
  /** The road tool's shape while a road tool is in use. */
  roadMode: RoadMode | null;
  /** The `Snap` flags that are on. */
  snap: number;
  /** The grid's block size in metres. */
  gridCell: number;
  zonePick: ZonePick;
  /** Whether some land is outlined, so its plan can be varied and built. */
  quarterPlanned: boolean;
}

export interface MenuActions {
  /** Starts the item's tool; null puts every tool away. */
  pick(item: Item | null): void;
  option(option: Option): void;
  /** Opens the board elsewhere that starts a category's tools, by its `home`. */
  openHome(home: string, focus: boolean): void;
}

/** Whether two tools are the same, such as the zone brush for one zone. */
export function sameTool(a: Tool | null, b: Tool | null): boolean {
  if (!a || !b) return a === b;
  const fields = a as unknown as Record<string, unknown>;
  const other = b as unknown as Record<string, unknown>;
  return Object.keys(fields).every((k) => fields[k] === other[k]);
}

/** A single letter shortcut, for `aria-keyshortcuts`; "Z twice" has none. */
export const shortcut = (key?: string) => (key && key.length === 1 ? key : undefined);

export class BuildMenu {
  /** The one-line hint in the strip; the tools write to it. */
  readonly hint: HintLine;
  /** The category bar, which undo and redo join at its end. */
  readonly bar: HTMLElement;
  /** The open category. Its board shows while `unfolded`, else its tool's strip. */
  private open: string | null = null;
  private unfolded = false;
  private selection: Selection = {
    tool: null,
    roadMode: null,
    snap: 0,
    gridCell: 0,
    zonePick: ZonePick.Block,
    quarterPlanned: false,
  };
  private readonly categories: Category[];
  private readonly bulldoze: Item;
  private readonly actions: MenuActions;
  private readonly items: ItemButton[] = [];
  private readonly categoryButtons = new Map<string, HTMLElement>();
  private readonly boards = new Map<string, HTMLElement>();
  /** Figures such as the power used, by category, on the row over the open board. */
  private readonly overBoard = h('div', { class: 'over-board', hidden: true });
  private readonly figures = new Map<string, HTMLElement>();
  /** What the padlocks on the open board wait for, said once beside its figure. */
  private readonly eraText = h('span');
  private readonly eraNote = h('p', { class: 'sign info era-note', hidden: true }, lock());
  /** Yellow diamonds on a category, with the items they stand for. */
  private readonly needs: { mark: HTMLElement; items: string[] }[] = [];
  private readonly images: [Picture, HTMLImageElement][] = [];
  private urls = new Map<string, string>();
  private readonly strip: OptionStrip;
  private readonly find: Find;
  /** Everything `find` looks through. */
  private readonly findable: Findable[];
  private prices: Prices | null = null;
  private era: Era | null = null;
  private needed = 0;
  /** The items that answer what the town lacks. */
  private lacking = new Set<string>();

  constructor(
    root: HTMLElement,
    categories: Category[],
    bulldoze: Item,
    actions: MenuActions,
    popovers: Popovers,
  ) {
    // A category with no items is not shown.
    this.categories = categories.filter((c) => c.items.length > 0);
    this.bulldoze = bulldoze;
    this.actions = actions;
    this.strip = new OptionStrip(this.categories, popovers, {
      option: (o) => actions.option(o),
      pick: (item) => this.pick(item),
      unfold: () => this.unfold(),
      art: (item) => this.art(item),
    });
    this.hint = this.strip.hint;
    this.findable = this.categories.flatMap((c) => c.items.map((i): Findable => [i, c.label]));
    this.findable.push([bulldoze, 'Bulldozer']);
    this.find = new Find(this.findable, popovers, (item) => {
      if (!sameTool(item.tool, this.selection.tool)) actions.pick(item);
    });
    const own = this.categories.filter((c) => !c.home);
    this.bar = h(
      'nav',
      { class: 'sign category-bar', 'aria-label': 'Build' },
      ...own.map((c) => this.categoryButton(c)),
      h('span', { class: 'divider', 'aria-hidden': 'true' }),
      this.bulldozeButton(),
    );
    for (const c of this.categories) {
      const figure = c.figure && document.getElementById(c.figure);
      if (figure) this.figures.set(c.id, figure);
    }
    this.eraNote.append(this.eraText);
    this.overBoard.append(this.find.button, ...this.figures.values(), this.eraNote);
    root.append(this.overBoard, ...own.map((c) => this.board(c)), this.strip.el, this.bar);
    this.render();
    if (typeof ResizeObserver !== 'undefined') new ResizeObserver(() => this.fit()).observe(root);
  }

  private fit() {
    const groups = this.boards.get(this.open ?? '')?.querySelector<HTMLElement>('.groups');
    if (!groups || !this.unfolded) return;
    fitGroups(groups);
  }

  /** Marks what is in use. A new tool folds its board to the strip; putting it away closes
   * the board. */
  show(selection: Selection) {
    const was = this.selection.tool;
    this.selection = selection;
    if (selection.tool) {
      this.open = this.categoryOf(selection.tool);
      if (!sameTool(was, selection.tool)) this.unfolded = false;
    } else if (was) {
      this.open = null;
      this.unfolded = false;
    }
    this.render();
  }

  /** Opens a category's board, putting away a tool from another category. `focus` moves the
   * keyboard on into the items that just appeared. */
  openCategory(id: string, focus = false) {
    const using = this.categoryOf(this.selection.tool);
    if (this.selection.tool && using !== id) this.actions.pick(null);
    this.open = id;
    this.unfolded = true;
    this.render();
    if (focus) this.boards.get(id)?.querySelector<HTMLElement>('button.item')?.focus();
  }

  /** Closes the open board; false if none was open. */
  closeCategory(): boolean {
    if (this.open === null) return false;
    this.open = null;
    this.unfolded = false;
    this.render();
    return true;
  }

  /** Swaps the strip for its board and back; false without a tool that has one. `focus`, for
   * the Tab key, moves the keyboard onto the item in use, so Tab goes on from there. */
  unfold(focus = false): boolean {
    if (!this.selection.tool || this.open === null) return false;
    const home = this.homeOf(this.open);
    if (home) {
      this.actions.openHome(home, focus);
      return true;
    }
    this.unfolded = !this.unfolded;
    this.render();
    if (focus && this.unfolded)
      this.boards.get(this.open)?.querySelector<HTMLElement>('[aria-pressed="true"]')?.focus();
    return true;
  }

  private homeOf(id: string) {
    return this.categories.find((c) => c.id === id)?.home;
  }

  /** The / key: finds anything by name. */
  openFind() {
    this.find.open(this.find.button.hidden ? this.bar : this.find.button);
  }

  /** Marks the items and categories that answer what the town lacks (ADR 0061). */
  setNeeds(ids: Set<string>) {
    this.lacking = ids;
    this.markNeeds();
  }

  /** An item its era still locks is no answer, so it goes unmarked. */
  private markNeeds() {
    const ids = new Set(
      this.items
        .filter(({ item }) => this.lacking.has(item.id) && !this.locked(item))
        .map(({ item }) => item.id),
    );
    const mark = (el: HTMLElement, on: boolean) => {
      if (el.hidden === on) el.hidden = !on;
    };
    for (const { item, need } of this.items) mark(need, ids.has(item.id));
    for (const n of this.needs)
      mark(
        n.mark,
        n.items.some((id) => ids.has(id)),
      );
  }

  /** Every picture model the menu shows, once each. */
  get pictures(): Picture[] {
    // Tools that start elsewhere show theirs in the strip only.
    const away = this.categories.filter((c) => c.home).flatMap((c) => c.items);
    const all = [...this.images.map(([p]) => p), ...away.map((i) => i.picture)];
    const unique = new Map(all.map((p) => [pictureKey(p), p]));
    return [...unique.values()];
  }

  /** Puts the drawn pictures in place; a picture that failed to draw keeps only its label. */
  setPictures(urls: Map<string, string>) {
    this.urls = urls;
    for (const [picture, img] of this.images) showPicture(img, urls.get(pictureKey(picture)));
    this.strip.repaint();
  }

  private pick(item: Item) {
    if (!sameTool(item.tool, this.selection.tool)) return this.actions.pick(item);
    // Bulldoze is a switch; an item already in use only folds its board again.
    if (item === this.bulldoze) return this.actions.pick(null);
    this.unfolded = false;
    this.render();
  }

  /** The category holding `tool`; the open one first, in case two hold the same tool. */
  private categoryOf(tool: Tool | null): string | null {
    if (!tool) return null;
    const holds = (c: Category) => c.items.some((i) => sameTool(i.tool, tool));
    const open = this.categories.find((c) => c.id === this.open);
    if (open && holds(open)) return open.id;
    return this.categories.find(holds)?.id ?? null;
  }

  private render() {
    const s = this.selection;
    const focused = document.activeElement as HTMLElement | null;
    const holder = [...this.boards].find(([, el]) => el.contains(focused))?.[0];
    const was = this.strip.category;
    for (const [id, button] of this.categoryButtons) {
      const open = String(id === this.open);
      if (button.getAttribute('aria-expanded') !== open) button.setAttribute('aria-expanded', open);
    }
    for (const [id, board] of this.boards) board.hidden = id !== this.open || !this.unfolded;
    this.find.button.hidden = this.open === null || !this.unfolded;
    this.overBoard.hidden = this.find.button.hidden;
    for (const [id, el] of this.figures) el.hidden = id !== this.open || !this.unfolded;
    this.eraNote.hidden = !this.open || !this.hasLocked(this.open);
    for (const { item, button } of this.items) press(button, sameTool(item.tool, s.tool));
    const using = this.categoryOf(s.tool);
    // The hint stays up without a tool when it says why a locked tool was refused.
    const c = this.categories.find((x) => x.id === using);
    const item = c?.items.find((i) => sameTool(i.tool, s.tool)) ?? null;
    this.strip.show(item, using, s, s.tool ? !this.unfolded : !this.hint.empty);
    // Focus in a board that just closed moves to its category, so the keyboard keeps its place.
    // A panel closed with the strip has handed its focus to the strip, so look again.
    const now = document.activeElement as HTMLElement | null;
    const from = holder ?? (this.strip.el.contains(now) ? was : null);
    if (from && now?.closest('[hidden]')) {
      const home = this.homeOf(from);
      (home ? document.getElementById(home) : this.categoryButtons.get(from))?.focus();
    }
  }

  private picture(p: Picture, alt: string) {
    const img = h('img', { class: 'picture', alt, draggable: 'false', hidden: true });
    this.images.push([p, img]);
    return img;
  }

  /** An item's picture, or a road's lanes, for the strip. */
  private art(item: Item): HTMLElement {
    if (item.picture.kind === 'road')
      return roadLanes(item.picture.roadClass, this.era === Era.Village);
    const img = h('img', { class: 'picture', alt: '', draggable: 'false', hidden: true });
    showPicture(img, this.urls.get(pictureKey(item.picture)));
    return img;
  }

  /** A button in the bar: a small picture over its label, with a hidden warning diamond. */
  private barButton(
    id: string,
    label: string,
    icon: Picture,
    need: HTMLElement,
    props: Record<string, string | undefined>,
  ) {
    return h(
      'button',
      { type: 'button', id, class: 'bar-button', 'aria-label': label, ...props },
      this.picture(icon, label),
      h('span', { class: 'label' }, label),
      need,
    );
  }

  private categoryButton(c: Category) {
    const b = this.barButton(`category-${c.id}`, c.label, c.icon, this.needMark(c.items), {
      'data-tip': tooltip(c.label, c.tip),
      'aria-expanded': 'false',
      'aria-controls': `items-${c.id}`,
    });
    b.onclick = (e?: MouseEvent) => {
      if (this.open !== c.id) return this.openCategory(c.id, e?.detail === 0);
      // With its tool in use the board folds and unfolds; without one it closes.
      if (!this.unfold()) this.closeCategory();
    };
    this.categoryButtons.set(c.id, b);
    return b;
  }

  private bulldozeButton() {
    const item = this.bulldoze;
    const need = diamond();
    need.hidden = true;
    const button = this.barButton(item.id, item.label, item.picture, need, {
      'data-tip': tooltip(item.label, item.tip, item.key),
      'aria-pressed': 'false',
      'aria-keyshortcuts': shortcut(item.key),
    });
    button.onclick = () => this.pick(item);
    this.items.push({ item, button, price: null, need });
    return button;
  }

  /** A diamond that shows while the town needs one of `items`. */
  private needMark(items: Item[]) {
    const mark = diamond();
    mark.hidden = true;
    this.needs.push({ mark, items: items.map((i) => i.id) });
    return mark;
  }

  /** Shows the sim's prices on the items that place things, and in their tooltips. */
  setPrices(prices: Prices) {
    this.prices = prices;
    this.describe();
  }

  /** Puts the city's own road designs on the road board, in the strip and in Find. */
  setOwnRoads() {
    const c = this.categories.find((x) => x.items.some((i) => i.group === OWN_ROADS));
    const holder = c && this.boards.get(c.id)?.querySelector<HTMLElement>('.own-roads');
    if (!c || !holder) return;
    const mine = (item: Item) => item.group === OWN_ROADS;
    const swap = <T>(list: T[], item: (entry: T) => Item, fresh: T[]) =>
      list.splice(0, list.length, ...list.filter((entry) => !mine(item(entry))), ...fresh);
    swap(c.items, (i) => i, ownRoads());
    swap(
      this.findable,
      ([i]) => i,
      c.items.filter(mine).map((i): Findable => [i, c.label]),
    );
    swap(this.items, (b) => b.item, []);
    const gone = this.images.filter(([, img]) => holder.contains(img));
    this.images.splice(0, this.images.length, ...this.images.filter((i) => !gone.includes(i)));
    holder.replaceChildren(...c.items.filter(mine).map((i) => this.itemButton(i)));
    for (const [picture, img] of this.images) showPicture(img, this.urls.get(pictureKey(picture)));
    this.describe();
    this.render();
  }

  /** Marks the items the city's era has not unlocked (ADR 0059), with the residents still
   * needed in their tooltips. They stay focusable; picking one shows why it is refused. */
  setEra(era: Era, needed: number) {
    if (era === this.era && needed === this.needed) return;
    const repaint = era !== this.era;
    this.era = era;
    this.needed = needed;
    if (repaint) {
      // A village's roads are dirt, on the board as on the ground.
      for (const { item, button } of this.items)
        if (item.picture.kind === 'road')
          button.querySelector('.frame')?.replaceChildren(this.art(item));
      this.strip.repaint();
      this.markNeeds();
    }
    this.describe();
    this.render();
  }

  private hasLocked(category: string) {
    return !!this.categories.find((c) => c.id === category)?.items.some((i) => this.locked(i));
  }

  private locked(item: Item) {
    return this.era !== null && unlockEra(item.tool) > this.era;
  }

  /** Each item's tooltip and price line from the last prices and era. */
  private describe() {
    this.eraText.textContent = lockedText(this.needed);
    for (const { item, button, price: tag } of this.items) {
      const locked = this.locked(item);
      const price = this.prices && itemPrice(this.prices, item.tool);
      if (locked) button.setAttribute('aria-disabled', 'true');
      else button.removeAttribute('aria-disabled');
      const [more, short] = locked
        ? [lockedText(this.needed), '']
        : price
          ? [priceText(price, item.tool), tagText(price)]
          : ['', ''];
      const tip = tooltip(item.label, `${item.tip}${more && `\n${more}`}`, item.key);
      setTip(button, tip);
      if (tag) tag.textContent = short;
      const gives = !locked && price ? givesText(price) : '';
      if (gives) tag?.append(h('span', { class: 'gives' }, gives));
      this.strip.describe(item, tip, locked, locked ? '' : factsText(price, item.tool));
    }
  }

  /** A category's items, standing in their groups. */
  private board(c: Category) {
    const board = h('div', {
      id: `items-${c.id}`,
      class: c.named ? 'sign info board named' : 'sign info board',
      role: 'group',
      'aria-label': c.label,
      hidden: true,
    });
    const names = [...new Set(c.items.map((i) => i.group))];
    const groups = names.map((name) => {
      const items = c.items.filter((i) => i.group === name);
      return h(
        'section',
        { class: 'group', 'aria-label': name },
        ...(c.named ? [h('h3', { 'aria-hidden': 'true' }, name)] : []),
        h(
          'div',
          {
            class: name === OWN_ROADS ? 'items own-roads' : 'items',
            style: c.named && `--columns: ${Math.ceil(items.length / 2)}`,
          },
          ...items.map((i) => this.itemButton(i)),
        ),
      );
    });
    board.append(h('div', { class: 'groups' }, ...groups));
    this.boards.set(c.id, board);
    return board;
  }

  private itemButton(item: Item) {
    const art =
      item.picture.kind === 'road' ? this.art(item) : this.picture(item.picture, item.label);
    const made = itemButton(item, art, () => this.pick(item));
    this.items.push(made);
    return made.button;
  }
}
