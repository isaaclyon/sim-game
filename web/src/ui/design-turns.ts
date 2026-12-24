// Turn lanes and arrows on the road design screen (ADR 0095). The sim says which strips have room
// for a turn lane and which turns are left; here a wide enough median gets one by itself until the
// player decides about it.
import {
  BayBit,
  type DesignQuote,
  Fault,
  type Layout,
  type Strip,
  StripKind,
  TurnBit,
} from '../protocol-designs.ts';
import { divides } from '../road-designs.ts';
import { showTurns, turnIcon } from './design-strip.ts';
import { h, press, tooltip } from './dom.ts';

/** A strip as this screen has it. */
interface Edited extends Strip {
  /** The player decided about its turn lanes, or it came with a road that was there before. */
  decided?: boolean;
}

/** Decimetres a turn lane needs; the sim has the last word. */
const ROOM = 28;

/** The strips of a road to start from: nothing about its turn lanes changes by itself. */
export const asBuilt = (strips: Strip[]): Strip[] =>
  strips.map((s): Edited => (divides(s.kind) && s.width >= ROOM ? { ...s, decided: true } : s));

/** The strips after lanes came, went or moved: arrows drawn for the old ones no longer hold. */
export const usualArrows = (strips: Strip[]): Strip[] =>
  strips.map((s) => (s.kind === StripKind.Car && s.turns ? { ...s, turns: 0 } : s));

/** The ways strip `at` lies on the left of the lanes for, as `BayBit`s. */
function onLeft(strips: Strip[], at: number): number {
  const lane = (back: boolean) => (s: Strip) => !divides(s.kind) && s.back === back;
  const firstOn = strips.findIndex(lane(false));
  const lastBack = strips.map(lane(true)).lastIndexOf(true);
  return (at < firstOn ? BayBit.On : 0) | (lastBack >= 0 && at > lastBack ? BayBit.Back : 0);
}

/** What a quote changes about the turn lanes: a median wide enough gets them on the left, and none
 * stays where it has no place. Null if all is well. */
export function settled({ strips }: Layout, quote: DesignQuote): Strip[] | null {
  if (quote.fault === Fault.TurnLanePlace)
    return strips.map((s, i) => (i === quote.strip ? { ...s, turns: 0, decided: false } : s));
  if (quote.fault !== Fault.None) return null;
  let changed = false;
  const out = strips.map((s: Edited, i) => {
    if (s.kind !== StripKind.Median || s.decided) return s;
    const turns = (quote.turns[i] ?? 0) & onLeft(strips, i);
    if (turns === (s.turns ?? 0)) return s;
    changed = true;
    return { ...s, turns };
  });
  return changed ? out : null;
}

/** The turn lanes strip `at` makes room for: `[TurnBit, back]` each. */
function turnLanes(strips: Strip[], at: number): [number, boolean][] {
  const { kind, turns } = strips[at];
  if (!divides(kind) || !turns) return [];
  return [BayBit.Back, BayBit.On]
    .filter((bit) => turns & bit)
    .map((bit) => [onLeft(strips, at) & bit ? TurnBit.Left : TurnBit.Right, bit === BayBit.Back]);
}

/** Shows on a strip's button the turns the sim answered for a lane, or a strip's turn lanes. */
export function showStrip(button: Element, strips: Strip[], at: number, turns: number) {
  const s = strips[at];
  if (!s) return;
  if (divides(s.kind)) showTurns(button, turnLanes(strips, at), 'turn lanes');
  else if (turns) showTurns(button, [[turns, s.back]], 'turns');
}

const ARROWS: [number, string][] = [
  [TurnBit.Left, 'Left'],
  [TurnBit.On, 'Straight on'],
  [TurnBit.Right, 'Right'],
];

/** What a lane on the right (or left) keeps once the one beside it allows `turns`: nothing that
 * would cross those. */
function beside(kept: number, turns: number, right: boolean): number {
  const [near, far] = right ? [TurnBit.Right, TurnBit.Left] : [TurnBit.Left, TurnBit.Right];
  if (turns & near) return near;
  return turns & TurnBit.On ? kept & ~far || near : kept;
}

/** The strips once lane `at` allows `turns`: the others that go its way keep what they have now,
 * but for what would cross it. 0 gives all of them the usual turns back. */
export function drawn(strips: Strip[], at: number, now: number[], turns: number): Strip[] {
  const { back } = strips[at];
  return strips.map((s, i) => {
    if (s.kind !== StripKind.Car || s.back !== back) return s;
    if (i === at || !turns) return { ...s, turns };
    const kept = s.turns || (now[i] ?? 0);
    return { ...s, turns: kept ? beside(kept, turns, i > at !== back) : kept };
  });
}

/** The buttons for the arrows of the lane picked, or the turn lanes of the strip picked. `turns` is
 * what the sim answered for each strip, empty when it refused; `set` gets the strips after. */
export function turnButtons(
  strips: Strip[],
  at: number,
  turns: number[],
  set: (strips: Strip[]) => void,
): HTMLElement {
  const row = (label: string, buttons: HTMLElement[]) => {
    const all = buttons.length ? [h('span', {}, label), ...buttons] : [];
    return h('div', { class: 'turns', role: 'group', 'aria-label': label }, ...all);
  };
  const s = strips[at];
  const now = turns[at] ?? s.turns ?? 0;
  const toggle = (icon: string, name: string, tip: string, on: boolean, run: () => void) => {
    const attrs = { type: 'button', 'aria-label': name, 'data-tip': tooltip(name, tip) };
    const b = h('button', attrs, icon ? '' : name);
    // Constant markup only.
    if (icon) b.innerHTML = icon;
    press(b, on);
    b.onclick = run;
    return b;
  };
  if (s.kind === StripKind.Car && now) {
    const arrows = ARROWS.map(([bit, name]) => {
      const tip =
        'Whether cars in this lane may do this at a junction. Lanes beside it change so that nobody crosses.';
      return toggle(turnIcon([[bit, s.back]]), name, tip, (now & bit) !== 0, () =>
        set(drawn(strips, at, turns, now ^ bit)),
      );
    });
    // The last one cannot go.
    for (const [i, [bit]] of ARROWS.entries())
      if (now === bit) arrows[i].toggleAttribute('disabled', true);
    if (!s.turns) return row('Arrows', arrows);
    const usual = h('button', { type: 'button' }, 'Usual arrows');
    usual.onclick = () => set(drawn(strips, at, turns, 0));
    return row('Arrows', [...arrows, usual]);
  }
  if (s.kind !== StripKind.Median && s.kind !== StripKind.Trees) return row('', []);
  const has = s.turns ?? 0;
  const lanes = [BayBit.On, BayBit.Back]
    .filter((bit) => now & bit)
    .map((bit) => {
      const left = onLeft(strips, at) & bit;
      const name = `${left ? 'Left' : 'Right'}-turn lane ${bit === BayBit.On ? '↑' : '↓'}`;
      const tip =
        'Near junctions this strip gives way to a lane for turning cars, up to 40 m long. A block too short for 15 m gets none.';
      const mine: Edited = { ...s, turns: has ^ bit, decided: true };
      // The arrows beside it change with it.
      const run = () => set(usualArrows(strips.map((old, i) => (i === at ? mine : old))));
      return toggle('', name, tip, (has & bit) !== 0, run);
    });
  return row('Near junctions', lanes);
}
