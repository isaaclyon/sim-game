// The views: one way of looking at the town at a time, picked from tiles in three groups, each
// with a key that puts its colours in words (ADR 0037, 0057). Display only. P steps through
// them, T and O switch traffic and power.
import { h, press, tooltip } from './dom';
import { iconSvg } from './icons';
import type { Popovers } from './popover';
import { VIEW_KEYS, type ViewId } from './view-keys';

/** What the ground overlay shows; `plain` is the everyday look. */
export type PollutionView = 'plain' | Exclude<ViewId, Service>;
/** A service whose tools show its view while in use. */
export type Service = 'power' | 'water' | 'fire' | 'buses' | 'fields';

/** In the order P steps through them. */
export const VIEWS = Object.keys(VIEW_KEYS) as ViewId[];
const isService = (v: ViewId | null): v is Service =>
  v === 'power' || v === 'water' || v === 'fire' || v === 'buses' || v === 'fields';

/** What the views draw on; `Renderer` implements it. */
export interface ViewDrawing {
  farms?: { show(on: boolean): void };
  /** Colours cars by speed instead of paint. */
  setTrafficView(on: boolean): void;
  setPollutionView(view: PollutionView): void;
  setPowerView(on: boolean): void;
  setWaterView(on: boolean): void;
  setFireView(on: boolean): void;
  setBusView(on: boolean): void;
}

export class Views {
  /** Runs when another view shows, or none (null). */
  onChange: ((view: ViewId | null) => void) | null = null;
  /** The player's choice, whatever a tool shows meanwhile. */
  private chosen: ViewId | null = null;
  /** The view the tool in hand asks for, until it is put away or the player picks one. */
  private tool: Service | null = null;
  private drawn: ViewId | null = null;
  private readonly draw: ViewDrawing;
  private readonly button: HTMLElement;
  private readonly tiles = new Map<ViewId, HTMLElement>();

  /** `button` opens the tiles below it. */
  constructor(button: HTMLElement, draw: ViewDrawing, popovers: Popovers) {
    this.draw = draw;
    this.button = button;
    const groups = ['Land', 'People', 'Supplies'].flatMap((group) => [
      h('h3', {}, group),
      h(
        'div',
        { class: 'tiles', role: 'group', 'aria-label': group },
        ...VIEWS.filter((v) => VIEW_KEYS[v].group === group).map((v) => this.tile(v, popovers)),
      ),
    ]);
    const panel = h(
      'section',
      { id: 'views-panel', class: 'sign info panel views', 'aria-label': 'Views', hidden: true },
      ...groups,
    );
    document.body.append(panel);
    button.setAttribute('aria-controls', 'views-panel');
    popovers.bind(button, panel);
  }

  private tile(view: ViewId, popovers: Popovers) {
    const { label, about, icon, key } = VIEW_KEYS[view];
    const b = h('button', {
      type: 'button',
      id: `view-${view}`,
      'aria-pressed': 'false',
      'aria-keyshortcuts': key,
      'data-tip': tooltip(label, about, key),
    });
    b.innerHTML = iconSvg(icon);
    b.append(label);
    b.onclick = () => {
      this.toggle(view);
      // The key takes the tiles' place.
      if (this.shown) popovers.close();
    };
    this.tiles.set(view, b);
    return b;
  }

  /** The view that shows now, or null. */
  get shown(): ViewId | null {
    return this.drawn;
  }

  /** The player's pick, by tile or key; it stands when the tool is put away. */
  pick(view: ViewId | null) {
    this.chosen = view;
    this.tool = null;
    this.show();
  }

  /** Picks `view`, or puts it away if it shows. */
  toggle(view: ViewId) {
    this.pick(this.drawn === view ? null : view);
  }

  /** The tool in hand shows its service's view; null puts back what the player chose. */
  forTool(service: Service | null) {
    this.tool = service;
    this.show();
  }

  private show() {
    const was = this.drawn;
    const now = this.tool ?? this.chosen;
    if (now === was) return;
    this.drawn = now;
    const ground = (v: ViewId | null): PollutionView => (v === null || isService(v) ? 'plain' : v);
    if (ground(now) !== ground(was)) this.draw.setPollutionView(ground(now));
    const set = (view: ViewId, draw: (on: boolean) => void) => {
      if ((now === view) !== (was === view)) draw(now === view);
    };
    set('fields', (on) => this.draw.farms?.show(on));
    set('traffic', (on) => this.draw.setTrafficView(on));
    set('power', (on) => this.draw.setPowerView(on));
    set('water', (on) => this.draw.setWaterView(on));
    set('fire', (on) => this.draw.setFireView(on));
    set('buses', (on) => this.draw.setBusView(on));
    for (const [view, b] of this.tiles) press(b, view === now);
    this.button.classList.toggle('on', now !== null);
    this.onChange?.(now);
  }

  /** P steps through the views and back to none; T and O switch traffic and power. */
  key(key: string): boolean {
    const k = key.toLowerCase();
    const at = this.drawn ? VIEWS.indexOf(this.drawn) : -1;
    if (k === 'p') this.pick(VIEWS[at + 1] ?? null);
    else if (k === 't') this.toggle('traffic');
    else if (k === 'o') this.toggle('power');
    else return false;
    return true;
  }
}
