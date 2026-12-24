// One strip of the road on the design screen, and what each kind of strip is for (ADR 0084).
import { type Strip, StripKind } from '../protocol-designs.ts';
import { divides } from '../road-designs.ts';
import { STRIP_NAMES } from './design-edits.ts';
import { h, press, setTip, tooltip } from './dom.ts';

/** Tooltips of the buttons that add a strip, by `StripKind`. */
export const ADD_TIPS = [
  'For cars, buses and trucks.',
  'Only buses and fire trucks use it.\n− Cars keep the other lane',
  'Riders keep out of the way of cars.\n+ More people cycle',
  'A row of trees in a bed between lanes, or along the edge.\n+ Soak up noise and make land worth more\n− Take room',
  'A low island. It changes only how the road looks.',
  'A concrete wall. It changes only how the road looks.',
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

/** A pavement that fills what the lanes leave; `set` gives it a width of its own. */
export function usualWalk(right: boolean, set: () => void): HTMLElement {
  const name = `${right ? 'Right' : 'Left'} sidewalk`;
  const tip = tooltip(name, 'Click to set its width. The other side can differ.');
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
