// One policy's card on the council board (ADR 0098): how it stands, what each choice brings and costs,
// and today's figures. The sim says what may be decided; this only words it.
import type { Council, PolicyState } from '../protocol';
import { h, press } from './dom';
import { type IconName, iconSvg } from './icons';
import { put } from './signs';

export interface Choice {
  name: string;
  /** Finishes "Decide on …". */
  as: string;
  good: string;
  bad: string;
}

/** What a card shows, worked out from the sim's answer and the choice in hand. */
function describe(choices: Choice[], state: PolicyState, c: Council, picked: number | null) {
  const shown = picked ?? state.level;
  const change = picked !== null && picked !== state.level;
  let status = '';
  if (!state.unlocked) status = 'Once you are a town';
  else if (state.heldUntil !== null) status = `Decided until day ${state.heldUntil}`;
  let refusal = '';
  if (state.heldUntil !== null) refusal = `This stands until day ${state.heldUntil}.`;
  else if (c.left === 0) refusal = `No decisions left. The next session opens on day ${c.nextDay}.`;
  return {
    status,
    shown,
    good: shown === null ? '' : `+ ${choices[shown].good}`,
    bad: shown === null ? 'A mix from before the council.' : `− ${choices[shown].bad}`,
    /** The button's words, or null while what is shown is how it stands. */
    decide: change ? `Decide on ${choices[picked].as} until day ${c.termDay}` : null,
    refusal: change ? refusal : '',
  };
}

export class PolicyCard {
  readonly el: HTMLElement;
  /** The choice in hand, not decided yet. */
  private picked: number | null = null;
  private last: { c: Council; state: PolicyState; facts: string } | null = null;
  private readonly choices: Choice[];
  private readonly status = h('span', { class: 'policy-status' });
  private readonly lines: HTMLElement[];
  private readonly decide = h(
    'button',
    { type: 'button', class: 'primary', hidden: true },
    'Decide',
  );
  private readonly buttons: HTMLElement[];

  constructor(
    words: { title: string; icon: IconName; choices: Choice[] },
    decided: (level: number, until: number) => void,
  ) {
    this.choices = words.choices;
    this.lines = ['', '', 'policy-facts', 'policy-refusal'].map((name) => h('p', { class: name }));
    this.decide.onclick = () => {
      const until = this.last?.c.termDay;
      if (this.picked !== null && until) decided(this.picked, until);
    };
    this.buttons = words.choices.map((choice, level) => {
      const b = h('button', { type: 'button', 'aria-pressed': 'false' }, choice.name);
      b.onclick = () => {
        const back = level === this.last?.state.level || level === this.picked;
        this.picked = back ? null : level;
        this.redraw();
        this.reveal();
      };
      return b;
    });
    // What is so today comes before the choice, and what a choice brings right after it.
    const icon = h('span', { class: 'policy-icon', 'aria-hidden': 'true' });
    icon.innerHTML = iconSvg(words.icon);
    const [good, bad, facts, refusal] = this.lines;
    this.el = h(
      'article',
      { class: 'policy', 'aria-label': words.title },
      icon,
      h('h3', {}, words.title),
      this.status,
      facts,
      h(
        'div',
        { class: 'policy-choices', role: 'group', 'aria-label': words.title },
        ...this.buttons,
      ),
      h('div', { class: 'policy-says', 'aria-live': 'polite' }, good, bad),
      refusal,
      this.decide,
    );
  }

  /** Another city: nothing is in hand. */
  reset() {
    this.picked = null;
    this.last = null;
  }

  draw(c: Council, state: PolicyState, facts: string) {
    // A decision that went through is no longer in hand.
    if (this.picked === state.level) this.picked = null;
    this.last = { c, state, facts };
    this.redraw();
  }

  /** Brings what a choice leads to into view: it may lie below the edge of the board. */
  private reveal() {
    const last = [this.decide, this.lines[3], this.lines[1]].find((el) => !el.hidden);
    last?.scrollIntoView?.({ block: 'nearest' });
  }

  private redraw() {
    if (!this.last) return;
    const { c, state } = this.last;
    const card = describe(this.choices, state, c, this.picked);
    this.el.classList.toggle('locked', !state.unlocked);
    put(this.status, card.status);
    this.buttons.forEach((b, level) => {
      press(b, level === card.shown);
      b.classList.toggle('now', level === state.level);
    });
    const [good, bad, facts, refusal] = this.lines;
    put(good, card.good);
    put(bad, card.bad);
    put(facts, this.last.facts);
    put(refusal, card.refusal);
    refusal.hidden = card.refusal === '';
    this.decide.hidden = card.decide === null || card.refusal !== '';
    if (card.decide) put(this.decide, card.decide);
  }
}
