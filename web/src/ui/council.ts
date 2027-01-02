// The council board (ADR 0098): a card per policy with how it stands, what each choice brings and
// costs, and today's figures, then one per district. The sim says what may be decided.
import type { DistrictMode } from '../district-tool';
import type { Council, Policy, ToWorker } from '../protocol';
import { DistrictCards } from './council-districts';
import { h, press } from './dom';
import { fmt } from './figures';
import type { IconName } from './icons';
import { type Choice, PolicyCard } from './policy-card';
import type { Popovers } from './popover';
import { put } from './signs';

interface Words {
  title: string;
  icon: IconName;
  choices: Choice[];
  facts(c: Council): string;
}

const FEE_GOOD = 'Drivers pay each time they park on the street or in a public lot';
const FEE_BAD = 'Changes little while homes and workplaces have free stalls';

/** A tax at its three levels: what each brings, and what it costs the town. */
const taxChoices = (on: string, low: string, high: string): Choice[] => [
  { name: 'Low', as: `low taxes on ${on}`, good: low, bad: 'A quarter less comes in' },
  {
    name: 'Normal',
    as: `normal taxes on ${on}`,
    good: 'Nobody complains about taxes',
    bad: 'Brings in less than high taxes would from the same town',
  },
  { name: 'High', as: `high taxes on ${on}`, good: 'A quarter more from each who pays', bad: high },
];

/** By `Policy` code, then by level. True to the sim, and no promises. */
const POLICIES: Words[] = [
  {
    title: 'Bus fares',
    icon: 'bus',
    choices: [
      {
        name: 'Free',
        as: 'free buses',
        good: 'Nobody stays off the bus because of the price',
        bad: 'Taxes pay for every bus',
      },
      {
        name: '$8',
        as: 'an $8 fare',
        good: 'Riders pay toward the buses',
        bad: 'Some walk, cycle or drive instead, lower earners first',
      },
      {
        name: '$16',
        as: 'a $16 fare',
        good: 'Twice as much from each rider',
        bad: 'Keeps the most people off the bus',
      },
    ],
    facts: (c) =>
      c.busCost === 0
        ? 'No buses run yet.'
        : `${fmt(c.riders)} rides yesterday. Buses cost $${fmt(c.busCost)} an hour, fares bring in about $${fmt(c.fares)}.`,
  },
  {
    title: 'Parking fees',
    icon: 'parking',
    choices: [
      {
        name: 'Free',
        as: 'free parking',
        good: 'Nobody has to pay to stop somewhere',
        bad: 'Streets and public lots earn nothing from parked cars',
      },
      { name: '$4', as: 'a $4 fee', good: FEE_GOOD, bad: FEE_BAD },
      { name: '$8', as: 'an $8 fee', good: FEE_GOOD, bad: FEE_BAD },
    ],
    facts: (c) =>
      c.parked === 0
        ? 'No cars are parked now.'
        : `${fmt(c.paying)} of ${fmt(c.parked)} parked cars stand on the street or in a public lot.`,
  },
  {
    title: 'Required parking',
    icon: 'building',
    choices: [
      {
        name: 'All buildings',
        as: 'parking at all new buildings',
        good: 'Most new homes and workplaces come with parking of their own',
        bad: 'More people drive, and new homes lose room to cars',
      },
      {
        name: 'Homes only',
        as: 'parking at new homes only',
        good: 'Parking at new workplaces is harder, so some go another way',
        bad: 'Those who still drive look for a place on the street',
      },
      {
        name: 'None',
        as: 'no required parking',
        good: 'New houses and flats have more room for people',
        bad: 'New residents look for a place on the street too',
      },
    ],
    facts: (c) =>
      `Workplaces have ${fmt(c.workStalls)} stalls and ${fmt(c.drivers)} workers own a car. What stands keeps its stalls.`,
  },
  {
    title: 'Home taxes',
    icon: 'home',
    choices: taxChoices(
      'homes',
      'Adults are happier, and a happy town draws people in',
      'Adults are less happy, and fewer people want to move in',
    ),
    facts: (c) => `Homes pay $${fmt(c.taxes[0])} an hour.`,
  },
  {
    title: 'Shop and office taxes',
    icon: 'shop',
    choices: taxChoices(
      'shops and offices',
      'More shops and offices want to open',
      'Fewer shops and offices want to open. Those that stand stay',
    ),
    facts: (c) => `Shops, offices and services pay $${fmt(c.taxes[1])} an hour.`,
  },
  {
    title: 'Industry taxes',
    icon: 'work',
    choices: taxChoices(
      'industry',
      'More industry wants to open',
      'Less industry wants to open. What stands stays',
    ),
    facts: (c) => `Farms and industry pay $${fmt(c.taxes[2])} an hour.`,
  },
];

/** What this session has left, beside the board's title. */
function leftText(c: Council): string {
  if (c.left === 0) return 'No decisions left';
  return `${c.left} ${c.left === 1 ? 'decision' : 'decisions'} left`;
}

export class CouncilBoard {
  private council: Council | null = null;
  private readonly count: HTMLElement;
  private readonly left = h('p', { class: 'council-left' });
  private readonly next = h('p', { class: 'council-next' });
  /** Scrolls under the title and tabs, which stay. */
  private readonly body: HTMLElement;
  private readonly cards: PolicyCard[];
  private readonly districts: DistrictCards;
  /** Which half of the board shows: what holds for the whole town, or its districts. */
  private readonly tabs: { button: HTMLElement; page: HTMLElement }[];
  private tab = 0;
  private readonly showOnMap: (on: boolean) => void;
  /** Opens the board at the districts; `focus` moves the keyboard to drawing one. */
  readonly openDistricts: (focus: boolean) => void;

  constructor(
    button: HTMLElement,
    count: HTMLElement,
    popovers: Popovers,
    actions: {
      send(msg: ToWorker): void;
      districts: { start(mode: DistrictMode): void; showFor(on: boolean): void };
    },
  ) {
    this.count = count;
    this.cards = POLICIES.map(
      (words, code) =>
        new PolicyCard(words, (level, until) =>
          actions.send({ type: 'enact', policy: code as Policy, level, until }),
        ),
    );
    this.districts = new DistrictCards(actions.send, (mode) => {
      popovers.close();
      actions.districts.start(mode);
    });
    const town = h('div', { class: 'council-town' }, ...this.cards.map((c) => c.el));
    this.tabs = [
      { name: 'Whole town', page: town },
      { name: 'Districts', page: this.districts.el },
    ].map(({ name, page }, i) => {
      const tab = h('button', { type: 'button', 'aria-pressed': 'false' }, name);
      tab.onclick = () => this.pick(i);
      return { button: tab, page };
    });
    this.showOnMap = (on) => actions.districts.showFor(on);
    this.body = h('div', { class: 'council-body' }, ...this.tabs.map((t) => t.page));
    const board = h(
      'section',
      {
        id: 'council-panel',
        class: 'sign info panel council',
        'aria-label': 'Council',
        hidden: true,
      },
      h('div', { class: 'council-head' }, h('h2', {}, 'Council'), this.left, this.next),
      h(
        'div',
        { class: 'policy-choices council-tabs', role: 'group', 'aria-label': 'What to decide on' },
        ...this.tabs.map((t) => t.button),
      ),
      this.body,
    );
    document.body.append(board);
    popovers.bind(button, board);
    popovers.watch(board, (open) => this.showOnMap(open && this.tab === 1));
    this.pick(0);
    this.openDistricts = (focus) => {
      popovers.show(button, board);
      this.pick(1);
      if (focus) this.districts.draws.focus();
    };
  }

  /** The districts show on the map only while the board is about them. */
  private pick(tab: number) {
    this.tab = tab;
    this.tabs.forEach(({ button, page }, i) => {
      press(button, i === tab);
      page.hidden = i !== tab;
    });
    this.body.scrollTop = 0;
    this.showOnMap(tab === 1);
  }

  /** Another city: nothing is in hand. */
  reset() {
    for (const card of this.cards) card.reset();
    this.districts.reset();
    this.council = null;
  }

  receive(council: Council) {
    this.council = council;
    this.draw();
  }

  private draw() {
    const c = this.council;
    if (!c) return;
    put(this.count, String(c.left));
    if (this.count.hidden !== (c.left === 0)) this.count.hidden = c.left === 0;
    put(this.left, leftText(c));
    put(this.next, `Next session on day ${c.nextDay}`);
    this.cards.forEach((card, code) => {
      card.draw(c, c.policies[code], POLICIES[code].facts(c));
    });
    this.districts.draw(c);
  }
}
