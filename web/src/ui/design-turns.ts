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
    return strips.map((s, i) => (i === quote.strip ? { ...s, turns: 0 } : s));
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

const ARROWS: [number, string, string][] = [
  [TurnBit.Left, '↰', 'Left'],
  [TurnBit.On, '↑', 'Straight on'],
  [TurnBit.Right, '↱', 'Right'],
];

/** The buttons for the arrows of the lane picked, or the turn lanes of the strip picked; `set`
 * gets the strip as it becomes. */
export function turnButtons(
  strips: Strip[],
  at: number,
  now: number,
  set: (s: Strip) => void,
): HTMLElement[] {
  const s = strips[at];
  const toggle = (label: string, name: string, tip: string, on: boolean, run: () => void) => {
    const attrs = { type: 'button', 'aria-label': name, 'data-tip': tooltip(name, tip) };
    const b = h('button', attrs, label);
    press(b, on);
    b.onclick = run;
    return b;
  };
  if (s.kind === StripKind.Car && now) {
    const arrows = ARROWS.map(([bit, sign, name]) => {
      const tip = 'Whether cars in this lane may do this at a junction. Each turn needs a lane.';
      return toggle(sign, name, tip, (now & bit) !== 0, () => set({ ...s, turns: now ^ bit }));
    });
    // The last one cannot go.
    for (const [i, [bit]] of ARROWS.entries())
      if (now === bit) arrows[i].toggleAttribute('disabled', true);
    if (!s.turns) return arrows;
    const usual = h('button', { type: 'button' }, 'Usual arrows');
    usual.onclick = () => set({ ...s, turns: 0 });
    return [...arrows, usual];
  }
  if (s.kind !== StripKind.Median && s.kind !== StripKind.Trees) return [];
  const has = s.turns ?? 0;
  return [BayBit.On, BayBit.Back]
    .filter((bit) => now & bit)
    .map((bit) => {
      const left = onLeft(strips, at) & bit;
      const name = `${left ? 'Left' : 'Right'}-turn lane ${bit === BayBit.On ? '↑' : '↓'}`;
      const tip =
        'Near junctions this strip gives way to a lane for turning cars, up to 40 m long. A block too short for 15 m gets none.';
      const run = () => set({ ...s, turns: has ^ bit, decided: true } as Edited);
      return toggle(name, name, tip, (has & bit) !== 0, run);
    });
}
