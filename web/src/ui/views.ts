// The Views list (M4.6): one ground overlay at a time (ADR 0037, 0057), plus traffic colours and power, water
// and fire markers as separate switches, combining as before. Display only. P, T and O work as they always have.
import { h, press, tooltip } from './dom';
import type { Popovers } from './popover';

/** `plain` is the everyday look; the rest are the overlays P cycles through. */
export const POLLUTION_VIEWS = [
  'plain',
  'air',
  'ground',
  'noise',
  'land',
  'happiness',
  'traffic',
  'services',
  'schools',
  'taxes',
] as const;
export type PollutionView = (typeof POLLUTION_VIEWS)[number];

const OVERLAY_NAMES: Record<PollutionView, string> = {
  plain: 'None',
  air: 'Air pollution',
  ground: 'Ground pollution',
  noise: 'Noise',
  land: 'Land value',
  happiness: 'Happiness',
  traffic: 'Traffic',
  services: 'Services',
  schools: 'Schools',
  taxes: 'Taxes',
};

/** What the views mean (ADR 0057, 0060); the pollution views explain themselves. */
const OVERLAY_TIPS: Partial<Record<PollutionView, string>> = {
  land: 'Yellow is clean land with nothing nearby. Close shops, fire cover and schools raise it toward green; pollution and noise lower it toward red.',
  taxes:
    'Lots by what each adult or filled job pays: green most, red least, grey nobody. Homes pay more on valuable land, jobs with better educated workers.',
  traffic: 'Roads with cars: green flows, yellow is slow, red is jammed.',
  services:
    'Lots by what their building lacks: green has everything, amber misses power, water or fire cover, red misses more.',
  schools:
    'Homes by the schools in reach: green has a primary and a high school, amber one, red none. Blue roads are inside a school area; a school turns amber, then red, as its seats fill.',
};

export function nextPollutionView(view: PollutionView): PollutionView {
  return POLLUTION_VIEWS[(POLLUTION_VIEWS.indexOf(view) + 1) % POLLUTION_VIEWS.length];
}

/** A service whose markers can show: power grids (ADR 0041), water networks (ADR 0052) or
 * fire coverage (ADR 0053). */
export type Service = 'power' | 'water' | 'fire';

/** Services whose view tints lots by network, as a ground overlay would. */
type Network = 'power' | 'water';
const coversGround = (view: PollutionView) => view !== 'plain' && view !== 'traffic';

const MARKERS: Record<Service, { id: string; label: string; tip: string; key?: string }> = {
  power: {
    id: 'power-view',
    label: 'Power grids',
    tip: "Each lot in its grid's colour; red has no power.",
    key: 'O',
  },
  water: {
    id: 'water-view',
    label: 'Water networks',
    tip: "Pumps, towers and dense lots in their network's colour; red is dry.",
  },
  fire: {
    id: 'fire-view',
    label: 'Fire coverage',
    tip: 'Roads and buildings a fire station reaches in time.',
  },
};

/** What the views draw on; `Renderer` implements it. */
export interface ViewDrawing {
  toggleTrafficView(): boolean;
  setPollutionView(view: PollutionView): void;
  setPowerView(on: boolean): void;
  setWaterView(on: boolean): void;
  setFireView(on: boolean): void;
}

export class Views {
  /** What the player chose, whatever a tool shows meanwhile. */
  private overlay: PollutionView = 'plain';
  private network: Network | null = null;
  private fire = false;
  /** The view the tool in hand asks for, until it is put away or the player picks a view. */
  private tool: Service | null = null;
  /** What is drawn now. */
  private drawn = { overlay: 'plain' as PollutionView, power: false, water: false, fire: false };
  private traffic = false;
  private readonly draw: ViewDrawing;
  private readonly overlayButtons: HTMLElement[];
  private readonly trafficButton: HTMLElement;
  private readonly markerButtons: Record<Service, HTMLElement>;
  private readonly button: HTMLElement;

  /** `button` is the Views button in the category bar; the list opens above it. */
  constructor(button: HTMLElement, draw: ViewDrawing, popovers: Popovers) {
    this.draw = draw;
    this.button = button;
    this.overlayButtons = POLLUTION_VIEWS.map((view) => {
      const tip = OVERLAY_TIPS[view];
      const b = h(
        'button',
        {
          type: 'button',
          id: `view-${view}`,
          'aria-pressed': String(view === 'plain'),
          ...(tip ? { title: tooltip(OVERLAY_NAMES[view], tip) } : {}),
        },
        OVERLAY_NAMES[view],
      );
      b.onclick = () => this.pickOverlay(view);
      return b;
    });
    this.trafficButton = h(
      'button',
      {
        type: 'button',
        id: 'traffic',
        'aria-pressed': 'false',
        'aria-keyshortcuts': 'T',
        title: tooltip('Traffic colours', 'Red stopped, green at the limit.', 'T'),
      },
      'Traffic colours',
    );
    this.trafficButton.onclick = () => this.toggleTraffic();
    const marker = (service: Service) => {
      const m = MARKERS[service];
      const b = h(
        'button',
        {
          type: 'button',
          id: m.id,
          'aria-pressed': 'false',
          ...(m.key ? { 'aria-keyshortcuts': m.key } : {}),
          title: tooltip(m.label, m.tip, m.key),
        },
        m.label,
      );
      b.onclick = () => this.toggleMarkers(service);
      return b;
    };
    this.markerButtons = { power: marker('power'), water: marker('water'), fire: marker('fire') };
    const panel = h(
      'section',
      { id: 'views-panel', class: 'glass panel views', 'aria-label': 'Views', hidden: true },
      h('h2', {}, 'Views'),
      h(
        'div',
        {
          class: 'choices',
          role: 'group',
          'aria-label': 'Ground overlay',
          title: tooltip('Ground overlay', 'One at a time.', 'P cycles'),
        },
        ...this.overlayButtons,
      ),
      h('h2', {}, 'Also show'),
      h(
        'div',
        { class: 'choices' },
        this.trafficButton,
        this.markerButtons.power,
        this.markerButtons.water,
        this.markerButtons.fire,
      ),
    );
    document.body.append(panel);
    button.setAttribute('aria-controls', 'views-panel');
    popovers.bind(button, panel, true);
  }

  /** The player's pick. An overlay that colours the ground replaces a network view. */
  pickOverlay(view: PollutionView) {
    this.overlay = view;
    if (coversGround(view)) {
      this.network = null;
      if (this.tool !== 'fire') this.tool = null;
    }
    this.show();
  }

  toggleTraffic() {
    this.traffic = this.draw.toggleTrafficView();
    press(this.trafficButton, this.traffic);
    this.mark();
  }

  /** The tool in hand shows its service's view; null puts back what the player chose. */
  forTool(service: Service | null) {
    this.tool = service;
    this.show();
  }

  /** The player's choice, by key or button; it stands when the tool is put away. */
  toggleMarkers(service: Service) {
    const on = !this.drawn[service];
    if (this.tool === service) this.tool = null;
    if (service === 'fire') this.fire = on;
    else {
      this.network = on ? service : null;
      if (this.tool !== 'fire') this.tool = null;
    }
    this.show();
  }

  /** Draws the choices. One view colours the ground at a time, so no lot ever shows a blend
   * of two meanings: a network view hides a ground overlay, which comes back after it. Roads
   * (traffic) have their own colours. */
  private show() {
    const network = this.tool === 'power' || this.tool === 'water' ? this.tool : this.network;
    const next = {
      overlay: network && coversGround(this.overlay) ? 'plain' : this.overlay,
      power: network === 'power',
      water: network === 'water',
      fire: this.fire || this.tool === 'fire',
    } as const;
    const was = this.drawn;
    this.drawn = next;
    if (next.overlay !== was.overlay) this.draw.setPollutionView(next.overlay);
    if (next.power !== was.power) this.draw.setPowerView(next.power);
    if (next.water !== was.water) this.draw.setWaterView(next.water);
    if (next.fire !== was.fire) this.draw.setFireView(next.fire);
    POLLUTION_VIEWS.forEach((v, i) => {
      press(this.overlayButtons[i], v === next.overlay);
    });
    for (const service of ['power', 'water', 'fire'] as const)
      press(this.markerButtons[service], next[service]);
    this.mark();
  }

  /** P cycles the ground overlays, T and O switch traffic colours and power markers. */
  key(key: string): boolean {
    const k = key.toLowerCase();
    if (k === 'p') this.pickOverlay(nextPollutionView(this.drawn.overlay));
    else if (k === 't') this.toggleTraffic();
    else if (k === 'o') this.toggleMarkers('power');
    else return false;
    return true;
  }

  /** The Views button reads as on while any view shows. */
  private mark() {
    const { overlay, power, water, fire } = this.drawn;
    const any = overlay !== 'plain' || this.traffic || power || water || fire;
    this.button.classList.toggle('on', any);
  }
}
