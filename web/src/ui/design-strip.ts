// One strip of the road on the design screen, and what each kind of strip is for (ADR 0084).
import { type Strip, StripKind, TurnBit } from '../protocol-designs.ts';
import { divides } from '../road-designs.ts';
import { STRIP_NAMES } from './design-edits.ts';
import { h, press, setTip, tooltip } from './dom.ts';

/** Tooltips of the buttons that add a strip, by `StripKind`. */
export const ADD_TIPS = [
  'For cars, buses and trucks.',
  'Only buses and fire trucks use it.\n− Cars keep the other lane',
  'Riders keep out of the way of cars.\n+ More people cycle',
  'A row of trees in a bed between lanes, or along the edge. Cars do not cross it.\n+ Soak up noise and make land worth more\n− Take room',
  'A low island. Cars do not cross it, and people wait on one of 1.2 m or more half way over.\nBetween lanes going the same way, each side has its own turns. A single lane at the kerb becomes a side lane, where cars stop at the door.',
  'A concrete wall. Cars do not cross it.\nBetween lanes going the same way, each side has its own turns. A single lane at the kerb becomes a side lane, where cars stop at the door.',
  '',
  'Where people wait for buses in the middle of the road, to the right of an inner bus lane.\n+ Buses pass the queue and stop out of the way of cars\n− People reach it only over a crossing',
];

/** A road to start a design from. */
export function startTile(
  label: string,
  lanes: HTMLElement,
  own: boolean,
  pressed: boolean,
  start: () => void,
): HTMLElement {
  const b = h('button', { type: 'button', class: 'tile', 'aria-label': label }, lanes);
  const tip = own
    ? 'Yours. Changing it makes another; roads built to it stay.'
    : 'Start again from its lanes.';
  setTip(b, tooltip(label, tip));
  press(b, pressed);
  b.onclick = start;
  return b;
}

/** The strip as a button, to scale, with the line that parts it from the lane before it. */
export function stripButton(strips: Strip[], i: number): HTMLElement {
  const s = strips[i];
  const name = STRIP_NAMES[s.kind];
  const way = divides(s.kind) ? '' : s.back ? '↓' : '↑';
  const before = strips[i - 1];
  const parted = way && before && !divides(before.kind);
  const line = !parted ? '' : before.back !== s.back ? ' meets' : ' beside';
  const said = way && (s.back ? ', towards you' : ', away');
  return h(
    'button',
    {
      type: 'button',
      class: `strip kind-${name.toLowerCase()}${line}`,
      'aria-label': `${name}${said}, ${s.width / 10} m`,
      style: `flex-grow: ${s.width}`,
    },
    h('b', { 'aria-hidden': 'true' }, way),
    h('span', { 'aria-hidden': 'true' }, name),
    h('small', { 'aria-hidden': 'true' }, `${s.width / 10} m`),
  );
}

const TURN_PATHS: [number, string, string][] = [
  [TurnBit.On, 'M16 29V5M10.5 10.5 16 5l5.5 5.5', 'straight on'],
  [TurnBit.Right, 'M16 29V21q0-5 5-5h7M23.5 11.5 28 16l-4.5 4.5', 'right'],
  [TurnBit.Left, 'M16 29V21q0-5-5-5H4M8.5 11.5 4 16l4.5 4.5', 'left'],
];

/** An arrow for each lane, of the turns it allows; `back` has it drawn from the other end. Constant
 * markup only. */
export const turnIcon = (lanes: [number, boolean][]): string =>
  lanes
    .map(([turns, back]) => {
      const lines = TURN_PATHS.filter(([bit]) => turns & bit).map(([, d]) => `<path d="${d}"/>`);
      return `<svg viewBox="0 0 32 32"${back ? ' class="back"' : ''}>${lines.join('')}</svg>`;
    })
    .join('');

/** Shows on the strip's button which turns cars there may make: `[TurnBit`s`, back]` for a lane,
 * or for each turn lane a strip between lanes makes room for. Empty leaves it be. */
export function showTurns(button: Element, lanes: [number, boolean][], says: string) {
  const arrow = button.querySelector('b');
  if (!lanes.length || !arrow) return;
  arrow.innerHTML = turnIcon(lanes);
  const said = button.getAttribute('aria-label')?.split(`, ${says}:`)[0];
  const words = lanes
    .flatMap(([turns]) => TURN_PATHS.filter(([bit]) => turns & bit).map(([, , word]) => word))
    .join(', ');
  button.setAttribute('aria-label', `${said}, ${says}: ${words}`);
}

/** A pavement that fills what the lanes leave; `set` gives it a width of its own. */
export function usualWalk(right: boolean, set: () => void): HTMLElement {
  const name = `${right ? 'Right' : 'Left'} sidewalk`;
  const tip = tooltip(
    name,
    'Click to set its width. The other side can differ.\n+ Where many people walk, a wider one lets them go faster',
  );
  const b = h(
    'button',
    { type: 'button', class: 'walk', 'aria-label': name, 'data-tip': tip },
    h('span', { 'aria-hidden': 'true' }, 'Sidewalk'),
    h('small', { 'aria-hidden': 'true' }),
  );
  b.onclick = set;
  return b;
}

/** What can be done to the strip picked. */
export interface StripActs {
  move(by: number): void;
  flip(): void;
  resize(by: number): void;
  remove(): void;
}

/** The picked strip's name and buttons. `moves` left and right, `sizes` down and up. */
export function pickedStrip(
  { kind, width }: Strip,
  moves: [boolean, boolean],
  sizes: [boolean, boolean],
  act: StripActs,
): HTMLElement[] {
  const button = (label: string, tip: string, key: string, on: boolean, run: () => void) => {
    const b = h('button', { type: 'button', 'data-tip': tooltip(label, tip, key) }, label);
    b.disabled = !on;
    b.onclick = run;
    return b;
  };
  const walk = kind === StripKind.Sidewalk;
  const look = walk
    ? 'People spread over its width. The ground beside the road goes by the wider side.'
    : 'Changes only how the road looks and the room it takes.';
  const lane = [
    button('◄ Move', 'One place to the left.', '←', moves[0], () => act.move(-1)),
    button('Move ►', 'One place to the right.', '→', moves[1], () => act.move(1)),
    button('Flip', 'Traffic goes the other way, on that side.', 'F', !divides(kind), act.flip),
  ];
  const [label, tip] = walk
    ? ['Usual width', 'Both sidewalks fill what the lanes leave again.']
    : ['Remove', 'Takes it off this road.'];
  return [
    h('strong', {}, `${STRIP_NAMES[kind]}, ${width / 10} m`),
    ...(walk ? [] : lane),
    button('Narrower', look, '-', sizes[0], () => act.resize(-1)),
    button('Wider', look, '+', sizes[1], () => act.resize(1)),
    button(label, tip, 'Delete', true, act.remove),
  ];
}

/** The kinds with a button to add them, and the key each has. */
export const ADDS: StripKind[] = Object.values(StripKind).filter((k) => k !== StripKind.Sidewalk);
export const keyOf = (kind: StripKind) => ADDS.indexOf(kind) + 1;
