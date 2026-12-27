// City-wide parking requirements & pricing panel (ADR 0097).
import type { ParkingPolicy, ParkingStats, ToWorker } from '../protocol';
import { h, tooltip } from './dom';
import type { Popovers } from './popover';

const DEFAULT_POLICY: ParkingPolicy = {
  res: 10,
  com: 5,
  off: 4,
  ind: 4,
  curbFee: 0,
  garageFee: 0,
};

export class ParkingPolicyPanel {
  private policy: ParkingPolicy = { ...DEFAULT_POLICY };
  private readonly inputs = new Map<keyof ParkingPolicy, HTMLInputElement>();
  private readonly values = new Map<keyof ParkingPolicy, HTMLElement>();
  private readonly summary: HTMLElement;
  private readonly badge: HTMLElement;
  private readonly badgeValue: HTMLElement;
  private readonly send: (msg: ToWorker) => void;

  constructor(
    button: HTMLElement,
    value: HTMLElement,
    popovers: Popovers,
    send: (msg: ToWorker) => void,
  ) {
    this.send = send;
    this.badge = button;
    this.badgeValue = value;
    this.summary = h('div', { class: 'parking-summary' }, 'No parking data yet');
    const reqRow = (key: 'res' | 'com' | 'off' | 'ind', label: string, unit: string) => {
      const val = h('span', { class: 'num' }, '0.0');
      const input = h('input', {
        type: 'range',
        min: '0',
        max: '20',
        step: '1',
        value: String(this.policy[key]),
        'aria-label': `${label} parking minimum`,
      }) as HTMLInputElement;
      input.oninput = () => {
        this.policy[key] = Number(input.value);
        val.textContent = `${(this.policy[key] / 10).toFixed(1)} / ${unit}`;
        this.send({ type: 'setParkingPolicy', policy: { ...this.policy } });
      };
      this.inputs.set(key, input);
      this.values.set(key, val);
      return h('label', { class: 'parking-row' }, h('span', {}, label), input, val);
    };

    const feeRow = (key: 'curbFee' | 'garageFee', label: string) => {
      const val = h('span', { class: 'num' }, '$0');
      const input = h('input', {
        type: 'range',
        min: '0',
        max: '20',
        step: '1',
        value: String(this.policy[key]),
        'aria-label': label,
      }) as HTMLInputElement;
      input.oninput = () => {
        this.policy[key] = Number(input.value);
        val.textContent = this.policy[key] === 0 ? 'Free' : `$${this.policy[key]}`;
        this.send({ type: 'setParkingPolicy', policy: { ...this.policy } });
      };
      this.inputs.set(key, input);
      this.values.set(key, val);
      return h('label', { class: 'parking-row' }, h('span', {}, label), input, val);
    };

    const panel = h(
      'section',
      {
        id: 'parking-policy-panel',
        class: 'sign info panel parking-panel',
        'aria-label': 'Parking policy',
        hidden: true,
      },
      h('h3', {}, 'Parking supply'),
      this.summary,
      h(
        'h3',
        {
          'data-tip': tooltip(
            'Parking minimums',
            'Stalls new buildings must provide. Higher minimums reserve surface lot area and shrink density.',
          ),
        },
        'Requirements (new buildings)',
      ),
      reqRow('res', 'Homes', 'home'),
      reqRow('com', 'Shops', 'job'),
      reqRow('off', 'Offices', 'job'),
      reqRow('ind', 'Industry', 'job'),
      h(
        'h3',
        {
          'data-tip': tooltip(
            'Parking fees',
            'Charged when drivers park. Earns city revenue and shifts trips to walking, bikes and buses.',
          ),
        },
        'Public parking fees',
      ),
      feeRow('curbFee', 'On-street meters'),
      feeRow('garageFee', 'Lots & garages'),
    );
    document.body.append(panel);
    button.setAttribute('aria-controls', 'parking-policy-panel');
    popovers.bind(button, panel, true);
    this.syncControls();
  }

  update(policy: ParkingPolicy, stats: ParkingStats) {
    this.policy = { ...policy };
    this.syncControls();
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

  private syncControls() {
    const units: Record<'res' | 'com' | 'off' | 'ind', string> = {
      res: 'home',
      com: 'job',
      off: 'job',
      ind: 'job',
    };
    for (const key of ['res', 'com', 'off', 'ind'] as const) {
      const inp = this.inputs.get(key);
      const val = this.values.get(key);
      if (inp && document.activeElement !== inp) inp.value = String(this.policy[key]);
      if (val) val.textContent = `${(this.policy[key] / 10).toFixed(1)} / ${units[key]}`;
    }
    for (const key of ['curbFee', 'garageFee'] as const) {
      const inp = this.inputs.get(key);
      const val = this.values.get(key);
      if (inp && document.activeElement !== inp) inp.value = String(this.policy[key]);
      if (val) val.textContent = this.policy[key] === 0 ? 'Free' : `$${this.policy[key]}`;
    }
  }
}
