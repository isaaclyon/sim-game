// The parking panel (ADR 0097): stalls, who is in them, and what the council decided about them.
import type { ParkingPolicy, ParkingStats } from '../protocol';
import { h, tooltip } from './dom';
import type { Popovers } from './popover';
import { put } from './signs';

const price = (dollars: number) => (dollars ? `$${dollars}` : 'Free');
const each = (perTen: number, unit: string) =>
  perTen ? `${(perTen / 10).toFixed(1)} a ${unit}` : 'None';

/** Per row: its name and what it says now. */
const REQUIRED: [string, (p: ParkingPolicy) => string][] = [
  ['Homes', (p) => each(p.res, 'home')],
  ['Shops', (p) => each(p.com, 'job')],
  ['Offices', (p) => each(p.off, 'job')],
  ['Industry', (p) => each(p.ind, 'job')],
];
const FEES: [string, (p: ParkingPolicy) => string][] = [
  ['On the street', (p) => price(p.curbFee)],
  ['Lots and garages', (p) => price(p.garageFee)],
];

export class ParkingPolicyPanel {
  private readonly values: [HTMLElement, (p: ParkingPolicy) => string][] = [];
  private readonly summary = h('div', { class: 'parking-summary' }, 'No parking data yet');
  private readonly badge: HTMLElement;
  private readonly badgeValue: HTMLElement;

  constructor(button: HTMLElement, value: HTMLElement, popovers: Popovers, council: HTMLElement) {
    this.badge = button;
    this.badgeValue = value;
    const open = h('button', { type: 'button', class: 'primary' }, 'Decide in the council');
    open.onclick = () => council.click();
    const panel = h(
      'section',
      {
        id: 'parking-policy-panel',
        class: 'sign info panel parking-panel',
        'aria-label': 'Parking',
        hidden: true,
      },
      h('h2', {}, 'Parking'),
      this.summary,
      h(
        'h3',
        {
          'data-tip': tooltip(
            'New buildings need',
            'Stalls every new building has to come with. They take land, so less gets built.',
          ),
        },
        'New buildings need',
      ),
      this.rows(REQUIRED),
      h(
        'h3',
        {
          'data-tip': tooltip(
            'Parking fees',
            'Paid each time someone parks on the street or in a public lot.',
          ),
        },
        'Parking fees',
      ),
      this.rows(FEES),
      open,
    );
    document.body.append(panel);
    button.setAttribute('aria-controls', 'parking-policy-panel');
    popovers.bind(button, panel, true);
  }

  private rows(rows: typeof REQUIRED) {
    return h(
      'dl',
      { class: 'rows' },
      ...rows.flatMap(([name, says]) => {
        const value = h('dd', {});
        this.values.push([value, says]);
        return [h('dt', {}, name), value];
      }),
    );
  }

  update(policy: ParkingPolicy, stats: ParkingStats) {
    for (const [el, says] of this.values) put(el, says(policy));
    const total = stats.curbStalls + stats.offStalls + stats.garageStalls;
    const used = stats.curbUsed + stats.offUsed + stats.garageUsed;
    const pct = total > 0 ? Math.round((used / total) * 100) : 0;
    this.badgeValue.textContent =
      stats.cruising > 0 ? `${pct}% · ${stats.cruising} cruising` : `${pct}%`;
    this.badge.classList.toggle('warning', stats.cruising >= 3);
    this.badge.classList.toggle('caution', stats.cruising > 0 && stats.cruising < 3);
    this.summary.replaceChildren(
      h('div', {}, `Curb: ${stats.curbUsed} / ${stats.curbStalls}`),
      h('div', {}, `Off-street: ${stats.offUsed} / ${stats.offStalls}`),
      h('div', {}, `Lots & garages: ${stats.garageUsed} / ${stats.garageStalls}`),
      h('div', {}, `Cruising now: ${stats.cruising} · Fees: $${stats.feeIncome}/hr`),
    );
  }
}
