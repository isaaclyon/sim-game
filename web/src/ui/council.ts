// The council board (ADR 0098): a card per policy with how it stands, what each choice brings and
// costs, and today's figures. The sim says what may be decided; this only words it.
import type { Council, Policy, PolicyState, ToWorker } from '../protocol';
import { h, press } from './dom';
import { fmt } from './figures';
import { type IconName, iconSvg } from './icons';
import type { Popovers } from './popover';
import { put } from './signs';

interface Choice {
  name: string;
  /** Finishes "Decide on …". */
  as: string;
  good: string;
  bad: string;
}
interface Words {
  title: string;
  icon: IconName;
  choices: Choice[];
  facts(c: Council): string;
}

const FEE_GOOD = 'Drivers pay each time they park on the street or in a public lot';
const FEE_BAD = 'Changes little while homes and workplaces have free stalls';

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
];

/** What one card shows, worked out from the sim's answer and the choice in hand. */
function policyCard(code: Policy, c: Council, picked: number | null) {
  const words = POLICIES[code];
  const state: PolicyState = c.policies[code];
  const shown = picked ?? state.level;
  const change = picked !== null && picked !== state.level;
  let status = 'Open';
  if (!state.unlocked) status = 'Once you are a town';
  else if (state.heldUntil !== null) status = `Decided until day ${state.heldUntil}`;
  let refusal = '';
  if (!state.unlocked) refusal = 'There is nothing to decide until you are a town.';
  else if (state.heldUntil !== null) refusal = `This stands until day ${state.heldUntil}.`;
  else if (c.left === 0) refusal = `No decisions left. The next session opens on day ${c.nextDay}.`;
  return {
    status,
    shown,
    good: shown === null ? '' : `+ ${words.choices[shown].good}`,
    bad: shown === null ? 'A mix from before the council.' : `− ${words.choices[shown].bad}`,
    facts: words.facts(c),
    /** The button's words, or null while what is shown is how it stands. */
    decide: change ? `Decide on ${words.choices[picked].as} until day ${c.termDay}` : null,
    refusal: change ? refusal : '',
  };
}

/** How the session stands, under the board's title. */
function sessionText(c: Council): string {
  const next = `The next session opens on day ${c.nextDay}.`;
  if (c.left === 0) return `Nothing left to decide. ${next}`;
  return `${c.left} ${c.left === 1 ? 'decision' : 'decisions'} left to make. ${next}`;
}

export class CouncilBoard {
  private council: Council | null = null;
  /** The choice in hand per policy, not decided yet. */
  private readonly picked: (number | null)[] = POLICIES.map(() => null);
  private readonly count: HTMLElement;
  private readonly session = h('p', { class: 'advice' });
  private readonly cards: ((c: Council) => void)[];

  constructor(
    button: HTMLElement,
    count: HTMLElement,
    popovers: Popovers,
    send: (msg: ToWorker) => void,
  ) {
    this.count = count;
    const made = POLICIES.map((words, code) => this.card(words, code as Policy, send));
    this.cards = made.map((m) => m.draw);
    const board = h(
      'section',
      {
        id: 'council-panel',
        class: 'sign info panel council',
        'aria-label': 'Council',
        hidden: true,
      },
      h('h2', {}, 'Council'),
      this.session,
      ...made.map((m) => m.el),
    );
    document.body.append(board);
    popovers.bind(button, board);
  }

  /** Another city: nothing is in hand. */
  reset() {
    this.picked.fill(null);
    this.council = null;
  }

  receive(council: Council) {
    // A decision that went through is no longer in hand.
    council.policies.forEach((p, i) => {
      if (this.picked[i] === p.level) this.picked[i] = null;
    });
    this.council = council;
    this.draw();
  }

  private draw() {
    const c = this.council;
    if (!c) return;
    put(this.count, String(c.left));
    if (this.count.hidden !== (c.left === 0)) this.count.hidden = c.left === 0;
    put(this.session, sessionText(c));
    for (const draw of this.cards) draw(c);
  }

  private card(words: Words, code: Policy, send: (msg: ToWorker) => void) {
    const status = h('span', { class: 'policy-status' });
    const [good, bad, facts, refusal] = ['', '', 'policy-facts', 'policy-refusal'].map((name) =>
      h('p', { class: name }),
    );
    const decide = h('button', { type: 'button', class: 'primary', hidden: true }, 'Decide');
    decide.onclick = () => {
      const level = this.picked[code];
      const until = this.council?.termDay;
      if (level !== null && until) send({ type: 'enact', policy: code, level, until });
    };
    const choices = words.choices.map((choice, level) => {
      const b = h('button', { type: 'button', 'aria-pressed': 'false' }, choice.name);
      b.onclick = () => {
        const back = level === this.council?.policies[code].level || level === this.picked[code];
        this.picked[code] = back ? null : level;
        this.draw();
      };
      return b;
    });
    const icon = h('span', { class: 'policy-icon', 'aria-hidden': 'true' });
    icon.innerHTML = iconSvg(words.icon);
    const el = h(
      'article',
      { class: 'policy', 'aria-label': words.title },
      icon,
      h('h3', {}, words.title),
      status,
      h('div', { class: 'policy-choices', role: 'group', 'aria-label': words.title }, ...choices),
      h('div', { class: 'policy-says', 'aria-live': 'polite' }, good, bad),
      facts,
      refusal,
      decide,
    );
    const draw = (c: Council) => {
      const card = policyCard(code, c, this.picked[code]);
      el.classList.toggle('locked', !c.policies[code].unlocked);
      put(status, card.status);
      choices.forEach((b, level) => {
        press(b, level === card.shown);
        b.classList.toggle('now', level === c.policies[code].level);
      });
      put(good, card.good);
      put(bad, card.bad);
      put(facts, card.facts);
      put(refusal, card.refusal);
      refusal.hidden = card.refusal === '';
      decide.hidden = card.decide === null || card.refusal !== '';
      if (card.decide) put(decide, card.decide);
    };
    return { el, draw };
  }
}
