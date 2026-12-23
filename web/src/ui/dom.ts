// A small element builder for the interface code that makes its own controls.

type Props = Record<string, string | boolean | undefined>;

/**
 * Makes a `tag` element. Props become attributes (`class`, `aria-*`, `data-tip`, …); `true` sets an
 * empty attribute, `false` and `undefined` skip it. Strings among `children` become text.
 */
export function h<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  props: Props = {},
  ...children: (Node | string)[]
): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  for (const [key, value] of Object.entries(props)) {
    if (value === undefined || value === false) continue;
    if (key === 'hidden') el.hidden = true;
    else if (key === 'data-tip' && typeof value === 'string') setTip(el, value);
    else el.setAttribute(key, value === true ? '' : value);
  }
  el.append(...children);
  return el;
}

/** Sets `aria-pressed` only when it changes. */
export function press(el: HTMLElement, on: boolean) {
  const value = String(on);
  if (el.getAttribute('aria-pressed') !== value) el.setAttribute('aria-pressed', value);
}

/** Gives `el` a tip (`tips.ts`). What it says past the name is there for a screen reader at all
 * times, as a browser's own tooltip would be. */
export function setTip(el: Element, tip: string) {
  if (el.getAttribute('data-tip') === tip) return;
  el.setAttribute('data-tip', tip);
  const about = tip
    .split('\n')
    .slice(1)
    .filter((line) => !line.startsWith('Key: '));
  if (about.length) el.setAttribute('aria-description', about.join(' '));
  else el.removeAttribute('aria-description');
}

/** A control's `data-tip` (`tips.ts`): its name, one line about it and its key. */
export function tooltip(label: string, tip: string, key?: string) {
  return [label, tip, key && `Key: ${key}`].filter(Boolean).join('\n');
}
