// Find anything to build by its name: / opens it from anywhere.
import type { Item } from './catalog';
import { h } from './dom';
import type { Popovers } from './popover';

/** An item and the name of the board it is on. */
export type Findable = [Item, string];

const MOST = 6;

/** Items whose name, then board or description, has every word of `query`; names that start
 * with it come first. */
export function findItems(all: readonly Findable[], query: string): Findable[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return [];
  const rank = ([item, board]: Findable) => {
    const name = item.label.toLowerCase();
    if (name.startsWith(words[0]) && words.every((w) => name.includes(w))) return 0;
    if (words.every((w) => name.includes(w))) return 1;
    const text = `${name} ${board} ${item.tip.split('\n')[0]}`.toLowerCase();
    return words.every((w) => text.includes(w)) ? 2 : 3;
  };
  return all
    .map((found) => ({ found, rank: rank(found) }))
    .filter((f) => f.rank < 3)
    .sort((a, b) => a.rank - b.rank)
    .slice(0, MOST)
    .map((f) => f.found);
}

export class Find {
  /** Opens the panel; sits above the boards. */
  readonly button: HTMLElement;
  private readonly input: HTMLInputElement;
  private readonly results: HTMLElement;
  private readonly none: HTMLElement;
  private readonly panel: HTMLElement;
  private readonly popovers: Popovers;
  private readonly items: Findable[];
  private readonly pick: (item: Item) => void;

  constructor(items: Findable[], popovers: Popovers, pick: (item: Item) => void) {
    this.items = items;
    this.popovers = popovers;
    this.pick = pick;
    this.input = h('input', {
      type: 'text',
      id: 'find-input',
      'aria-label': 'Find something to build',
      autocomplete: 'off',
      spellcheck: 'false',
      placeholder: 'School, pump, shops…',
    });
    this.results = h('div', { class: 'results', id: 'find-results' });
    this.none = h('p', { role: 'status' });
    this.panel = h(
      'section',
      { id: 'find-panel', class: 'sign info panel find', 'aria-label': 'Find', hidden: true },
      this.input,
      this.results,
      this.none,
    );
    document.body.append(this.panel);
    this.button = h(
      'button',
      { type: 'button', id: 'find', class: 'sign info find-button', 'aria-controls': 'find-panel' },
      'Find ',
      h('kbd', {}, '/'),
    );
    popovers.bind(this.button, this.panel, true);
    this.button.onclick = () => this.open(this.button);
    this.input.oninput = () => this.list();
    this.input.onkeydown = (e) => {
      if (e.key === 'Enter') this.choose(findItems(this.items, this.input.value)[0]?.[0]);
    };
  }

  /** Opens above `anchor` with an empty field, ready to type; a second press closes it. */
  open(anchor: HTMLElement) {
    if (this.popovers.isOpen(this.panel)) return void this.popovers.close();
    this.input.value = '';
    this.list();
    this.popovers.show(anchor, this.panel, true);
    this.input.focus();
  }

  private choose(item: Item | undefined) {
    if (!item) return;
    this.popovers.close();
    this.pick(item);
  }

  private list() {
    const found = findItems(this.items, this.input.value);
    this.results.replaceChildren(
      ...found.map(([item, board]) => {
        const b = h('button', { type: 'button' }, item.label, h('small', {}, board));
        b.onclick = () => this.choose(item);
        return b;
      }),
    );
    this.none.textContent =
      this.input.value.trim() && !found.length ? 'Nothing to build by that name.' : '';
    this.popovers.place();
  }
}
