// Draws the inspector card (see `cards.ts`) into index.html's parts. Each part is touched only
// when its own content changes, and rows are reused in place, so a card that refreshes with
// every frame can still be read and clicked.
import type { BudgetPlate, Card, FarePlate, PersonRow, Reach, TripPlate } from './cards';
import { h, setTip } from './dom';
import { iconSvg } from './icons';
import { diamond, put } from './signs';

export interface CardActions {
  /** Opens the card of a person listed on a building's. */
  pickCitizen(id: number): void;
  /** Gives the station, school or bus line on the card this many trucks, wings or buses. */
  setUnits(units: number): void;
  /** Sets what a ride costs on every bus line, by its place in the list of prices. */
  setFare(fare: number): void;
}

/** Name and what it does, true to the sim, per fare from free up. */
const FARES = [
  ['Free buses', '+ Most people ride\n− The city pays the whole cost of its buses'],
  [
    'Standard fare',
    '+ Riders pay toward the buses\n− Some walk, cycle or drive instead, lower earners first',
  ],
  ['High fare', '+ More money from each rider\n− Keeps the most people off the bus'],
];

export class CardView {
  private readonly byId: (id: string) => HTMLElement;
  private readonly actions: CardActions;
  /** Each part's content as last drawn. */
  private drawn: Record<string, string> = {};
  /** The fare button just pressed, to keep the keyboard on it. */
  private refocus: number | null = null;

  constructor(byId: (id: string) => HTMLElement, actions: CardActions) {
    this.byId = byId;
    this.actions = actions;
  }

  /** Hides and empties the card, so the next subject's is read in full. */
  hide() {
    this.byId('inspector').hidden = true;
    this.byId('inspector-title').textContent = '';
    this.byId('inspector-sub').textContent = '';
    this.byId('inspector-people').replaceChildren();
    this.byId('inspector-facts').replaceChildren();
    this.drawn = {};
  }

  draw(card: Card) {
    this.byId('inspector').hidden = false;
    put(this.byId('inspector-title'), card.title);
    put(this.byId('inspector-sub'), card.sub);
    const alert = this.byId('inspector-alert');
    alert.hidden = !card.alert;
    put(alert, card.alert ?? '');
    this.part('trip', card.trip, (t) => tripPlate(t));
    this.part('land', card.land, (l) => [
      h('div', { class: 'head' }, h('span', {}, l.words), h('small', {}, `Land value ${l.value}`)),
      h('div', { class: 'reach' }, ...l.reach.map(reachTile)),
      ...(l.spoiled ? [h('div', { class: 'spoiled' }, l.spoiled)] : []),
    ]);
    this.budget(card.budget);
    this.part('fare', card.fare ?? null, (f) => this.fare(f));
    this.people(card.people, card.more);
    this.part('facts', card.facts, (facts) =>
      facts.flatMap(([name, value]) => [h('dt', {}, name), h('dd', {}, value)]),
    );
  }

  /** Redraws one part if its content changed; nothing to show hides it. */
  private part<T>(name: string, content: T | null, build: (content: T) => HTMLElement[]) {
    const key = JSON.stringify(content);
    if (this.drawn[name] === key) return;
    this.drawn[name] = key;
    const el = this.byId(`inspector-${name}`);
    el.hidden = content === null;
    el.replaceChildren(...(content === null ? [] : build(content)));
  }

  /** The buttons stay in place, so one can be pressed again and again. */
  private budget(b: BudgetPlate | null) {
    const el = this.byId('inspector-budget');
    el.hidden = b === null;
    if (!b) return;
    put(this.byId('budget-words'), b.words);
    put(this.byId('budget-cost'), `${b.cost}, ${b.each}`);
    for (const [id, by, word] of [
      ['budget-less', -1, 'fewer'],
      ['budget-more', 1, 'more'],
    ] as const) {
      const button = this.byId(id) as HTMLButtonElement;
      const units = b.units + by;
      button.disabled = units < b.min || units > b.max;
      button.onclick = () => this.actions.setUnits(units);
      const label = `One ${b.unit} ${word}`;
      if (button.getAttribute('aria-label') !== label) {
        button.setAttribute('aria-label', label);
      }
      setTip(button, `${label}\n${b.each}`);
    }
  }

  private fare(f: FarePlate): HTMLElement[] {
    const buttons = f.prices.map((price, i) => {
      const [name, says] = FARES[i];
      const button = h(
        'button',
        { type: 'button', 'aria-pressed': String(i === f.now) },
        price ? `$${price}` : 'Free',
      );
      button.setAttribute('aria-label', `${name}, ${price ? `$${price} a ride` : 'free'}`);
      setTip(button, `${name}\n${says}`);
      button.onclick = () => {
        this.actions.setFare(i);
        // The buttons are drawn again once the sim has answered.
        this.refocus = i;
      };
      return button;
    });
    const from = this.refocus;
    this.refocus = null;
    if (from !== null) queueMicrotask(() => buttons[from]?.focus());
    return [
      h('div', {}, h('strong', {}, 'Fare on every line'), h('small', {}, f.income)),
      h('div', { class: 'fares', role: 'group', 'aria-label': 'Fare on every line' }, ...buttons),
    ];
  }

  private people(rows: PersonRow[], more: number) {
    const root = this.byId('inspector-people');
    const key = JSON.stringify([rows, more]);
    if (this.drawn.people === key) return;
    this.drawn.people = key;
    const buttons = root.querySelectorAll<HTMLButtonElement>('button');
    const els: HTMLElement[] = rows.map((row, i) => {
      const button = buttons[i] ?? personButton();
      button.onclick = () => this.actions.pickCitizen(row.id);
      const face = button.querySelector<HTMLElement>('.face');
      if (face && face.dataset.icon !== row.icon) {
        face.dataset.icon = row.icon;
        face.innerHTML = iconSvg(row.icon);
      }
      put(button.querySelector('strong') as HTMLElement, row.name);
      put(button.querySelector('small') as HTMLElement, row.doing);
      (button.querySelector('.diamond') as HTMLElement).hidden = !row.warn;
      (button.querySelector('.go') as HTMLElement).hidden = row.warn;
      return button;
    });
    if (more > 0) els.push(h('p', { class: 'more' }, `and ${more.toLocaleString('en-US')} more`));
    const same =
      els.length === root.children.length && els.every((el, i) => el === root.children[i]);
    if (!same) root.replaceChildren(...els);
  }
}

function personButton(): HTMLButtonElement {
  const go = h('span', { class: 'go', 'aria-hidden': 'true' });
  go.innerHTML = iconSvg('next');
  return h(
    'button',
    { type: 'button' },
    h('span', { class: 'face', 'aria-hidden': 'true' }),
    h('span', {}, h('strong'), h('small')),
    h('span', {}, diamond(), go),
  );
}

/** The trip under way as a line between two stops, with the traveller on it. */
function tripPlate(t: TripPlate): HTMLElement[] {
  const at = `${Math.round(t.done * 100)}%`;
  const behind = h('span', { class: 'behind' });
  behind.style.width = at;
  const mover = h('span', { class: 'mover' });
  mover.innerHTML = iconSvg(t.icon);
  mover.style.left = at;
  return [
    h('div', { class: 'ends' }, h('span', {}, t.doing), h('span', {}, t.left)),
    h(
      'div',
      { class: 'rail', 'aria-hidden': 'true' },
      behind,
      h('span', { class: 'stop start' }),
      h('span', { class: 'stop end' }),
      mover,
    ),
    h('div', { class: 'ends' }, h('span', {}, t.from), h('span', {}, t.to)),
  ];
}

function reachTile(r: Reach): HTMLElement {
  const icon = h('i', { 'aria-hidden': 'true' });
  icon.innerHTML = iconSvg(r.icon);
  const name = r.has ? r.name : `No ${r.none}`;
  const tip = `${name}\n${r.has ? 'One reason this spot is worth more.' : 'This spot would be worth more with it nearby.'}`;
  return h('span', { class: r.has ? undefined : 'missing', 'data-tip': tip }, icon, name);
}

/** The card's text, one line per fact: what a screen reader finds on it, and what tests read. */
export function cardLines(card: Card): string[] {
  const { trip, land, budget } = card;
  return [
    card.title,
    card.sub,
    card.alert,
    trip && `${trip.doing}: ${trip.from} to ${trip.to}, ${trip.left}`,
    ...card.people.map((p) => `${p.name}: ${p.doing}`),
    card.more ? `and ${card.more} more` : '',
    land && `${land.words}: land value ${land.value}`,
    ...(land?.reach.map((r) => (r.has ? r.name : `No ${r.none}`)) ?? []),
    land?.spoiled,
    budget && `${budget.words}: ${budget.cost}, ${budget.each}`,
    ...card.facts.map(([name, value]) => `${name}: ${value}`),
  ].filter((line): line is string => !!line);
}
