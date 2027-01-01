// The key to the view that shows: its colours in words, how to read it, the sign for what the
// town lacks there, and a tag saying what the cursor is over.
import type { Advice, Need } from '../protocol';
import { h } from './dom';
import { ArrowSign, type Bearing, NEED_SIGNS, needText } from './signs';
import { cellText, VIEW_KEYS, type ViewId } from './view-keys';

const css = (hex: number) => `#${hex.toString(16).padStart(6, '0')}`;
type Layout = [number, number, number, number, number];

export interface KeyActions {
  farms?: { describe(p: { x: number; z: number }): string | null };
  close(): void;
  /** The first of `needs` the town lacks, or null. */
  find(...needs: Need[]): Advice | null;
  go(need: Need, focus: boolean): void;
  bearing(x: number, y: number): Bearing;
}

export class ViewKeyPanel {
  private view: ViewId | null = null;
  private sign: { need: Need; arrow: ArrowSign } | null = null;
  private cells = new Uint8Array();
  private mood = new Uint8Array();
  private layout: Layout = [0, 0, 1, 0, 0];
  private readonly byId: (id: string) => HTMLElement;
  private readonly actions: KeyActions;

  constructor(byId: (id: string) => HTMLElement, actions: KeyActions) {
    this.byId = byId;
    this.actions = actions;
    byId('view-close').onclick = () => actions.close();
  }

  /** What its sign says the town lacks, or null. */
  get need(): Need | null {
    return this.sign?.need ?? null;
  }

  show(view: ViewId | null) {
    this.view = view;
    this.byId('view-key').hidden = view === null;
    this.byId('view-tag').hidden = true;
    this.sign = null;
    this.byId('view-advice').replaceChildren();
    if (!view) return;
    const key = VIEW_KEYS[view];
    this.byId('view-title').textContent = key.title;
    this.byId('view-about').textContent = key.about;
    const scale: HTMLElement[] = [];
    if (key.scale) {
      const { colors, words } = key.scale;
      const steps = colors.map((c) => {
        const step = h('span');
        step.style.background = css(c);
        return step;
      });
      scale.push(
        h('div', { class: 'scale', 'aria-hidden': 'true' }, ...steps),
        h('div', { class: 'scale-words' }, ...words.map((w) => h('span', {}, w))),
      );
    }
    if (key.swatches) {
      const rows = key.swatches.flatMap(([color, words]) => {
        const swatch = h('i', { 'aria-hidden': 'true' });
        swatch.style.background = color;
        return [swatch, h('span', {}, words)];
      });
      scale.push(h('div', { class: 'swatches' }, ...rows));
    }
    this.byId('view-scale').replaceChildren(...scale);
  }

  /** `cells`, `layout` and `mood` as in the `pollution` message. */
  setCells(cells: Uint8Array, layout: Layout, mood: Uint8Array) {
    this.cells = cells as Uint8Array<ArrayBuffer>;
    this.layout = layout;
    this.mood = mood as Uint8Array<ArrayBuffer>;
  }

  /** The tag for the ground under the cursor; null when the cursor is off it. */
  hover(p: { x: number; z: number } | null, screen: { clientX: number; clientY: number }) {
    const tag = this.byId('view-tag');
    const text = this.view && p ? this.under(this.view, p) : null;
    tag.hidden = !text;
    if (!text) return;
    if (tag.textContent !== text) tag.textContent = text;
    tag.style.left = `${screen.clientX}px`;
    tag.style.top = `${screen.clientY}px`;
  }

  private under(view: ViewId, p: { x: number; z: number }): string | null {
    if (view === 'fields') return this.actions.farms?.describe(p) ?? null;
    const [x0, y0, size, cols, rows] = this.layout;
    const [c, r] = [Math.floor((p.x - x0) / size), Math.floor((p.z - y0) / size)];
    if (c < 0 || r < 0 || c >= cols || r >= rows) return null;
    const i = r * cols + c;
    return cellText(view, this.cells.subarray(4 * i, 4 * i + 4), this.mood[i] ?? 0);
  }

  /** Each frame: the sign for what the town lacks in this view. */
  draw() {
    if (!this.view) return;
    const a = this.actions.find(...VIEW_KEYS[this.view].needs);
    if (!a) {
      if (this.sign) this.byId('view-advice').replaceChildren();
      this.sign = null;
      return;
    }
    if (this.sign?.need !== a.need) {
      const arrow = new ArrowSign(NEED_SIGNS[a.need].icon);
      arrow.el.onclick = (e?: MouseEvent) => this.actions.go(a.need, e?.detail === 0);
      this.sign = { need: a.need, arrow };
      this.byId('view-advice').replaceChildren(arrow.el);
    }
    this.sign.arrow.say(NEED_SIGNS[a.need].title, needText(a));
    this.sign.arrow.point(a.at && this.actions.bearing(...a.at));
  }
}
