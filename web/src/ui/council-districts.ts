// The districts on the council board (ADR 0099): a card for each, with the rule it can have.

import type { DistrictMode } from '../district-tool';
import { type Council, DistrictPolicy, type DistrictState, type ToWorker } from '../protocol';
import { DISTRICTS } from './district-items';
import { h, tooltip } from './dom';
import { fmt } from './figures';
import { type Choice, PolicyCard } from './policy-card';

/** Calm streets, off and on. True to the sim, and no promises. */
const CALM: Choice[] = [
  {
    name: 'Normal streets',
    as: 'normal streets',
    good: 'Everyone may take the shortest way',
    bad: "Some of it leads past people's homes",
  },
  {
    name: 'Calm, 30 km/h',
    as: 'calm streets',
    good: 'Less noise at home and better cycling, as drivers passing through look for another way',
    bad: 'They fill the streets around it, and trips, buses and fire trucks inside are slower',
  },
];

const count = (n: number, one: string, many = `${one}s`) => `${fmt(n)} ${n === 1 ? one : many}`;

function facts(d: DistrictState): string {
  if (d.streets === 0)
    return 'No street lies inside it yet, only along its edge. Add the blocks across the street.';
  const inside = `${count(d.streets, 'street')} inside, ${count(d.residents, 'resident')}.`;
  if (d.cars === 0) return `${inside} Nobody is driving there now.`;
  return `${inside} ${fmt(d.passing)} of ${count(d.cars, 'car')} there now only passing through.`;
}

export class DistrictCards {
  readonly el: HTMLElement;
  private version = 0;
  private readonly cards = new Map<number, PolicyCard>();
  private readonly list = h('div', { class: 'district-list' });
  private readonly none = h(
    'p',
    { class: 'policy-facts' },
    'A district is a part of town with rules of its own, such as calm streets.',
  );
  /** Starts drawing. */
  readonly draws: HTMLElement;
  /** Starts taking blocks out, once there is something to take them from. */
  private readonly erases: HTMLElement;
  private readonly send: (msg: ToWorker) => void;

  constructor(send: (msg: ToWorker) => void, start: (mode: DistrictMode) => void) {
    this.send = send;
    const [draws, erases] = DISTRICTS.items.map((item) =>
      h(
        'button',
        { type: 'button', id: item.id, 'data-tip': tooltip(item.label, item.tip) },
        item.label,
      ),
    );
    draws.onclick = () => start('add');
    erases.onclick = () => start('erase');
    erases.hidden = true;
    this.draws = draws;
    this.erases = erases;
    this.el = h(
      'section',
      { class: 'council-districts', 'aria-label': 'Districts' },
      this.none,
      this.list,
      h('div', { class: 'district-tools' }, draws, erases),
    );
  }

  reset() {
    this.cards.clear();
    this.list.replaceChildren();
    this.none.hidden = false;
    this.erases.hidden = true;
  }

  draw(c: Council) {
    this.version = c.districtsVersion;
    this.none.hidden = c.districts.length > 0;
    this.erases.hidden = !this.none.hidden;
    for (const [id, card] of this.cards)
      if (!c.districts.some((d) => d.id === id)) {
        card.el.remove();
        this.cards.delete(id);
      }
    for (const d of c.districts) {
      let card = this.cards.get(d.id);
      if (!card) {
        card = new PolicyCard({ title: d.name, icon: 'calm', choices: CALM }, (level, until) =>
          this.send({
            version: this.version,
            type: 'enactIn',
            district: d.id,
            policy: DistrictPolicy.CalmStreets,
            level,
            until,
          }),
        );
        this.cards.set(d.id, card);
        this.list.append(card.el);
      }
      card.draw(c, { level: d.calm ? 1 : 0, heldUntil: d.heldUntil, unlocked: true }, facts(d));
    }
  }
}
