// The signs across the top: clock, speed, population and money on the green one, what the town
// wants on the blue one, and the panels behind them. Power, water and fire keep their figures
// at the head of their boards in the build menu; a figure turns red when something is wrong.

import type { DistrictMode } from '../district-tool';
import {
  type CityStatus,
  Era,
  FIRE_STRIDE,
  type ParkingPolicy,
  type ParkingStats,
  type Stats,
  type ToWorker,
} from '../protocol';
import { CouncilBoard } from './council';
import {
  anHour,
  batteryText,
  clockText,
  demandFill,
  demandLabel,
  dollars,
  fireFigures,
  fmt,
  perHour,
  populationRows,
  powerAdvice,
  powerFigures,
  powerTitle,
  saveBadge,
  taxText,
  wantsText,
  waterAdvice,
  waterFigures,
} from './figures';
import { ParkingPolicyPanel } from './parking-policy';
import type { Popovers } from './popover';
import { put } from './signs';

type Lookup = (id: string) => HTMLElement;

/** What the figures' panels can do outside the top bar. */
export interface TopBarActions {
  setSpeed(speed: number): void;
  /** Opens a build menu category, focusing its first item when asked from the keyboard. */
  openCategory(id: string, focus: boolean): void;
  /** Asks the sim to turn this city's fires on or off. */
  setFires(on: boolean): void;
  /** Moves the camera to a sim point. */
  showPoint(x: number, y: number): void;
  /** Draws districts, and shows them on the map while the council board is open. */
  districts: { start(mode: DistrictMode): void; showFor(board: boolean): void };
  /** Tells the worker what the council decided. */
  send(msg: ToWorker): void;
}
const SPEEDS = [0, 1, 3, 10];
const USES = ['residential', 'commercial', 'offices', 'industrial'] as const;

function show(el: HTMLElement, on: boolean) {
  if (el.hidden === on) el.hidden = !on;
}
function mark(el: HTMLElement, name: string, on: boolean) {
  el.classList.toggle(name, on);
}

export class TopBar {
  private readonly byId: Lookup;
  private readonly speeds: HTMLElement[];
  private city: CityStatus | null = null;
  /** The sim's burning buildings, `[x, y, height, truck]` each, and the next one to show. */
  private fires: Float32Array = new Float32Array();
  private nextFire = 0;
  private firesOn = true;
  private name = '';
  readonly council: CouncilBoard;
  private readonly parkingPanel: ParkingPolicyPanel;

  constructor(byId: Lookup, popovers: Popovers, actions: TopBarActions) {
    this.byId = byId;
    const council = byId('council');
    this.council = new CouncilBoard(council, byId('council-count'), popovers, actions);
    this.parkingPanel = new ParkingPolicyPanel(
      byId('parking'),
      byId('parking-value'),
      popovers,
      council,
    );
    this.speeds = SPEEDS.map((s) => byId(`speed-${s}`));
    this.speeds.forEach((b, i) => {
      b.onclick = () => actions.setSpeed(SPEEDS[i]);
    });
    for (const figure of ['population', 'money', 'wants'])
      popovers.bind(byId(figure), byId(`${figure}-panel`));
    for (const figure of ['power', 'water', 'fire'])
      popovers.bind(byId(figure), byId(`${figure}-panel`), true);
    popovers.bind(byId('menu-button'), byId('menu'), false, byId('save-badge'));
    byId('open-zones').onclick = (e?: MouseEvent) => {
      popovers.close();
      actions.openCategory('zones', e?.detail === 0);
    };
    watchHeight(byId('top-bar'));
    byId('fire-setting').onclick = () => actions.setFires(!this.firesOn);
    byId('show-fire').onclick = () => {
      const at = this.fireToShow();
      if (at) actions.showPoint(at[0], at[1]);
    };
  }

  /** The `fires` list of the latest fire message (see protocol.ts). */
  setFires(fires: Float32Array) {
    this.fires = fires;
  }

  setName(name: string) {
    this.name = name;
  }

  setParking(policy: ParkingPolicy, stats: ParkingStats) {
    this.parkingPanel.update(policy, stats);
  }

  showSpeed(speed: number) {
    this.speeds.forEach((b, i) => {
      b.setAttribute('aria-pressed', String(SPEEDS[i] === speed));
    });
  }

  setCity(status: CityStatus) {
    this.city = status;
  }

  /** Redraws every figure from the latest stats; `now` is the wall clock for "saved 2m ago". */
  draw(s: Stats | undefined, now: number) {
    const $ = this.byId;
    const badge = saveBadge(this.city, now);
    const saveEl = $('save-badge');
    put(saveEl, badge.text);
    show(saveEl, badge.error);
    if (!s) return;
    put($('clock'), clockText(s));
    const people = s.population === 1 ? '1 person' : `${fmt(s.population)} people`;
    put(
      $('population-value'),
      s.population === 0 ? 'Nobody lives here yet' : `${this.name}, ${people}`,
    );
    for (const [id, text] of Object.entries(populationRows(s))) put($(id), text);
    this.drawMoney(s);
    this.drawPower(s);
    this.drawWater(s);
    this.drawFire(s);
    this.drawDemand(s);
  }

  private drawMoney(s: Stats) {
    const $ = this.byId;
    const net = s.taxes + s.fares + s.grant - s.upkeep - s.running - s.utilities;
    const debt = s.balance < 0;
    put($('money-value'), dollars(s.balance));
    put($('money-rate'), debt ? `In debt, ${anHour(net)}` : anHour(net));
    mark($('money'), 'warning', debt);
    put($('money-title'), debt ? 'In debt' : 'Money');
    mark($('money-title'), 'problem', debt);
    put($('money-balance'), dollars(s.balance));
    const adults = s.population - s.children;
    put($('money-home-taxes'), taxText(s.homeTaxes, adults, 'adult'));
    put($('money-job-taxes'), taxText(s.jobTaxes, adults - s.unemployed + s.commuters, 'job'));
    put($('money-fares'), perHour(s.fares));
    put($('money-grant'), perHour(s.grant));
    put($('money-upkeep'), perHour(-s.upkeep));
    put($('money-running'), perHour(-s.running));
    put($('money-utilities'), perHour(-s.utilities));
    put($('money-net'), perHour(net));
    show($('money-debt'), debt);
    $('money').setAttribute(
      'aria-label',
      `Money ${dollars(s.balance)}, ${perHour(net)}${debt ? ', in debt' : ''}`,
    );
  }

  private drawPower(s: Stats) {
    const $ = this.byId;
    const p = s.power;
    const { available, short, warning, text } = powerFigures(p);
    const [title, problem] = powerTitle(p);
    const waitingText = `${fmt(p.waiting)} ${p.waiting === 1 ? 'lot' : 'lots'} waiting for power`;
    put($('power-value'), text);
    mark($('power'), 'warning', problem);
    const lack = p.batteriesCharging && warning ? ', batteries are charging' : '';
    const why = lack || (short ? ', not enough power' : warning ? `, ${waitingText}` : '');
    $('power').setAttribute('aria-label', `Power: ${text} of supply needed${why}`);
    put($('power-title'), title);
    mark($('power-title'), 'problem', problem);
    put($('power-needed'), fmt(p.demand));
    put($('power-available'), `${fmt(available)} (starter ${fmt(p.starter)})`);
    for (const id of ['power-batteries', 'power-batteries-name']) show($(id), p.capacity > 0);
    put($('power-batteries'), batteryText(p));
    for (const id of ['power-fuel', 'power-fuel-name']) show($(id), p.fuel > 0);
    put($('power-fuel'), `${dollars(p.fuel)} an hour`);
    const unpowered = $('power-unpowered');
    put(
      unpowered,
      `${fmt(p.unpowered)} ${p.unpowered === 1 ? 'building' : 'buildings'} without power`,
    );
    show(unpowered, p.unpowered > 0);
    const waiting = $('power-waiting');
    put(waiting, waitingText);
    show(waiting, p.waiting > 0);
    put($('power-advice'), powerAdvice(p));
    // The bar spans the larger of need and supply; the mark is the supply.
    const scale = Math.max(p.demand, available, 1);
    const width = (n: number) => `${((100 * n) / scale).toFixed(1)}%`;
    $('power-meter-fill').style.width = width(Math.min(p.demand, available));
    $('power-meter-over').style.left = width(available);
    $('power-meter-over').style.width = width(Math.max(p.demand - available, 0));
    $('power-meter-mark').style.left = width(available);
  }

  private drawWater(s: Stats) {
    const $ = this.byId;
    const w = s.water;
    const { short, text } = waterFigures(w);
    put($('water-value'), text);
    mark($('water'), 'warning', short);
    $('water').setAttribute(
      'aria-label',
      `Water: ${text} of pump output needed${short ? ', buildings are dry' : ''}`,
    );
    put($('water-title'), short ? 'Not enough water' : 'Water');
    mark($('water-title'), 'problem', short);
    put($('water-needed'), fmt(w.demand));
    put($('water-pumped'), fmt(w.supply));
    put($('water-stored'), `${fmt(w.stored)} of ${fmt(w.capacity)}`);
    const dry = $('water-dry');
    put(dry, `${fmt(w.dry)} dense ${w.dry === 1 ? 'building' : 'buildings'} without water`);
    show(dry, w.dry > 0);
    const waiting = $('water-waiting');
    put(waiting, `${fmt(w.waiting)} ${w.waiting === 1 ? 'lot' : 'lots'} waiting for water`);
    show(waiting, w.waiting > 0);
    put($('water-advice'), waterAdvice(w));
  }

  private drawFire(s: Stats) {
    const $ = this.byId;
    const f = s.fire;
    const { alarm, near, text, advice } = fireFigures(f, s.population);
    this.firesOn = f.enabled;
    put($('fire-value'), text);
    mark($('fire'), 'warning', alarm);
    mark($('fire'), 'caution', near);
    $('fire').setAttribute(
      'aria-label',
      `Fire: ${text}${alarm ? ', a fire has no truck' : near ? ', fires start soon' : ''}`,
    );
    put($('fire-title'), alarm ? 'Fire with no truck' : 'Fire');
    mark($('fire-title'), 'problem', alarm);
    put($('fire-stations'), fmt(f.stations));
    put($('fire-trucks'), `${fmt(f.freeTrucks)} of ${fmt(f.trucks)} free`);
    put($('fire-burning'), fmt(f.burning));
    put($('fire-covered'), fmt(f.covered));
    put($('fire-saved'), fmt(f.saved));
    put($('fire-destroyed'), fmt(f.destroyed));
    put($('fire-advice'), advice);
    show($('show-fire'), f.burning > 0);
    const setting = $('fire-setting');
    put(setting, f.enabled ? 'Turn fires off' : 'Turn fires on');
    setting.setAttribute('aria-pressed', String(!f.enabled));
  }

  /** Each press shows the next burning building, those with no truck first. */
  private fireToShow(): [number, number] | null {
    const f = this.fires;
    const n = f.length / FIRE_STRIDE;
    if (n === 0) return null;
    const order = [...Array(n).keys()].sort(
      (a, b) => f[a * FIRE_STRIDE + 3] - f[b * FIRE_STRIDE + 3],
    );
    const i = order[this.nextFire++ % n] * FIRE_STRIDE;
    return [f[i], f[i + 1]];
  }

  /** ADR 0025: a bar grows right of the middle for demand and left of it for a surplus. */
  private drawDemand(s: Stats) {
    const $ = this.byId;
    put(
      $('wants-label'),
      s.population === 0 ? 'First it needs' : `${this.name || 'The town'} wants`,
    );
    put($('wants-value'), wantsText(s));
    // A village has no offices to want (ADR 0075).
    show($('demand-offices-row'), s.era !== Era.Village);
    for (const use of USES) {
      const f = demandFill(s.demand[use]);
      const style = $(`demand-${use}`).style;
      style.width = `${(Math.abs(f) * 50).toFixed(1)}%`;
      style.left = f >= 0 ? '50%' : `${(50 - Math.abs(f) * 50).toFixed(1)}%`;
      mark($(`demand-${use}`), 'surplus', f < 0);
    }
    const label = demandLabel(s);
    const root = $('demand');
    if (root.getAttribute('aria-label') !== label) {
      root.setAttribute('aria-label', label);
    }
  }
}

/** Keeps what hangs below the top signs clear of them: they wrap in a narrow window. */
function watchHeight(bar: HTMLElement) {
  // Tests run without a layout engine; there is nothing to measure.
  if (typeof ResizeObserver === 'undefined') return;
  new ResizeObserver(() => {
    const below = `${Math.round(bar.getBoundingClientRect().bottom) + 12}px`;
    document.documentElement.style.setProperty('--below-top-bar', below);
  }).observe(bar);
}
