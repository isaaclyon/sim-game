// One thing to build on a board: its picture, colour, name and price, and the padlock it wears
// until its era comes (ADR 0059).

import { shortcut } from './build-menu';
import type { Item } from './catalog';
import { h, tooltip } from './dom';
import { iconSvg } from './icons';
import { diamond } from './signs';

/** An item's button on its board, with what changes on it. */
export interface ItemButton {
  item: Item;
  button: HTMLElement;
  price: HTMLElement | null;
  need: HTMLElement;
}

export function itemButton(item: Item, art: HTMLElement, pick: () => void): ItemButton {
  const price = h('span', { class: 'price' });
  const need = diamond();
  need.hidden = true;
  const stripe = h('span', { class: 'stripe', 'aria-hidden': 'true', hidden: !item.stripe });
  stripe.style.background = item.stripe ?? '';
  const button = h(
    'button',
    {
      type: 'button',
      id: item.id,
      class: 'item',
      'aria-label': item.label,
      'aria-pressed': 'false',
      'aria-keyshortcuts': shortcut(item.key),
      'data-tip': tooltip(item.label, item.tip, item.key),
    },
    h('span', { class: 'frame' }, art),
    lock(),
    stripe,
    h('span', { class: 'label' }, item.label),
    price,
    need,
  );
  button.onclick = pick;
  return { item, button, price, need };
}

/** A padlock; on an item it shows only while its era is still to come. */
export function lock() {
  const el = h('span', { class: 'lock', 'aria-hidden': 'true' });
  el.innerHTML = iconSvg('lock');
  return el;
}

/** A board whose groups wrap is as wide as its longest row, not as wide as the window. */
export function fitGroups(groups: HTMLElement) {
  groups.style.width = '';
  const left = groups.getBoundingClientRect().left;
  const rights = [...groups.children].map((g) => g.getBoundingClientRect().right);
  groups.style.width = `${Math.ceil(Math.max(...rights) - left)}px`;
}

export function showPicture(img: HTMLImageElement, url: string | undefined) {
  if (!url) return;
  img.src = url;
  img.hidden = false;
}
