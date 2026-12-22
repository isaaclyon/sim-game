// The game's own tooltips: a small white tag beside whatever the pointer rests on or the keyboard
// reaches. Anything with a `data-tip` has one (see `tooltip` in `dom.ts`): its first line is the
// name, a last `Key: X` line its key. A `dd` shares the tip of the `dt` that names it.
import { h, setTip } from './dom';

/** The pointer rests this long before the first tip. */
const REST_MS = 350;
/** Moving on within this long of the last tip shows the next one at once. */
const WARM_MS = 400;
/** How often an open tip checks that its owner still stands and says the same. */
const CHECK_MS = 120;
const GAP_PX = 9;
const EDGE_PX = 12;

export class Tips {
  private readonly el = h('div', { id: 'tip', class: 'tip', 'aria-hidden': 'true', hidden: true });
  /** What the pointer or the keyboard is on, whether or not its tip shows. */
  private owner: HTMLElement | null = null;
  private text = '';
  private rest: ReturnType<typeof setTimeout> | undefined;
  private check: ReturnType<typeof setInterval> | undefined;
  private hiddenAt = Number.NEGATIVE_INFINITY;

  constructor() {
    document.body.append(this.el);
    // Tips written in the page itself.
    for (const el of document.querySelectorAll('[data-tip]')) {
      const tip = el.getAttribute('data-tip') ?? '';
      el.removeAttribute('data-tip');
      setTip(el, tip);
    }
    document.addEventListener('pointerover', (e) => {
      // A button held down is a drag, which only passes over things.
      if (e.pointerType !== 'touch' && !e.buttons) this.over(ownerOf(e.target));
    });
    // Leaving the window altogether.
    document.addEventListener('pointerout', (e) => {
      if (!e.relatedTarget) this.over(null);
    });
    document.addEventListener('focusin', (e) => {
      const target = e.target as HTMLElement;
      if (!target.matches(':focus-visible')) return;
      this.over(ownerOf(target), 0);
    });
    document.addEventListener('focusout', () => this.over(null));
    // Using a thing puts its tip away until the pointer comes back to it.
    document.addEventListener('pointerdown', () => this.hide(), true);
    document.addEventListener('keydown', () => this.hide(), true);
    document.addEventListener('scroll', () => this.hide(), true);
  }

  private over(owner: HTMLElement | null, wait = REST_MS) {
    if (owner === this.owner) return;
    // Redrawn under the pointer: the tip stays up for what took its place.
    const redrawn = !this.el.hidden && owner && this.owner && !this.owner.isConnected;
    if (redrawn) {
      this.hide();
      this.owner = owner;
      return this.show();
    }
    this.hide();
    this.owner = owner;
    if (!owner) return;
    const warm = performance.now() - this.hiddenAt < WARM_MS;
    this.rest = setTimeout(() => this.show(), warm ? 0 : wait);
  }

  private hide() {
    clearTimeout(this.rest);
    clearInterval(this.check);
    if (this.el.hidden) return;
    this.hiddenAt = performance.now();
    this.el.hidden = true;
  }

  private show() {
    const { owner } = this;
    // What it opens already says more.
    if (!owner || owner.getAttribute('aria-expanded') === 'true') return;
    this.write();
    if (!this.text) return;
    this.el.hidden = false;
    this.place();
    this.check = setInterval(() => {
      const gone = !owner.isConnected || owner.getClientRects().length === 0;
      if (gone || !owner.getAttribute('data-tip')) return this.over(null);
      if (this.write()) this.place();
    }, CHECK_MS);
  }

  /** False if it says so already. */
  private write(): boolean {
    const text = this.owner?.getAttribute('data-tip') ?? '';
    if (text === this.text) return false;
    this.text = text;
    this.el.replaceChildren(...tipParts(text));
    return true;
  }

  /** Beside the panel its owner is in, or above its board, so the rows and pictures around it
   * stay in sight. Elsewhere above its owner in the lower half of the window, else below. */
  private place() {
    if (!this.owner) return;
    const r = this.owner.getBoundingClientRect();
    const { offsetWidth: w, offsetHeight: height } = this.el;
    const left = Math.max(EDGE_PX, Math.min(r.left + (r.width - w) / 2, innerWidth - w - EDGE_PX));
    const board = this.owner.closest('.board')?.getBoundingClientRect();
    if (board && board.top - height - GAP_PX > EDGE_PX)
      return this.at(left, board.top - height - GAP_PX);
    const panel = this.owner.closest('.panel, .card')?.getBoundingClientRect();
    if (panel) {
      const [before, after] = [panel.left - w - GAP_PX, panel.right + GAP_PX];
      const middle = r.top + (r.height - height) / 2;
      const top = Math.max(EDGE_PX, Math.min(middle, innerHeight - height - EDGE_PX));
      if (after + w + EDGE_PX <= innerWidth) return this.at(after, top);
      if (before >= EDGE_PX) return this.at(before, top);
    }
    const above = r.top > innerHeight / 2 && r.top - height - GAP_PX > EDGE_PX;
    this.at(left, above ? r.top - height - GAP_PX : r.bottom + GAP_PX);
  }

  private at(left: number, top: number) {
    this.el.style.left = `${left}px`;
    this.el.style.top = `${top}px`;
  }
}

/** The nearest thing around `target` with a tip. */
function ownerOf(target: EventTarget | null): HTMLElement | null {
  if (!(target instanceof Element)) return null;
  const own = target.closest<HTMLElement>('[data-tip]');
  if (own) return own;
  const term = target.closest('dd')?.previousElementSibling;
  return term instanceof HTMLElement && term.hasAttribute('data-tip') ? term : null;
}

/** Lines that weigh a choice: what it is good for, and what it costs you. */
const SIDES: Record<string, string> = { '+ ': 'pro', '− ': 'con' };

/** A tip's name and key on one line, and the rest below. */
export function tipParts(text: string): HTMLElement[] {
  const [name, ...rest] = text.split('\n');
  const key = rest.at(-1)?.startsWith('Key: ') ? rest.pop()?.slice(5) : undefined;
  return [
    h('span', { class: 'tip-name' }, h('b', {}, name), ...(key ? [h('kbd', {}, key)] : [])),
    ...rest.filter(Boolean).map((line) => {
      const side = SIDES[line.slice(0, 2)];
      return side
        ? h('span', { class: side }, h('i', {}, line.slice(0, 1)), h('span', {}, line.slice(2)))
        : h('span', {}, line);
    }),
  ];
}
