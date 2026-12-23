// One strip of the road on the design screen, and what each kind of strip is for (ADR 0084).
import type { Strip } from '../protocol-designs.ts';
import { divides } from '../road-designs.ts';
import { STRIP_NAMES } from './design-edits.ts';
import { h } from './dom.ts';

/** Tooltips of the buttons that add a strip, by `StripKind`. */
export const ADD_TIPS = [
  'For cars, buses and trucks.',
  'Only buses and fire trucks use it.\n− Cars keep the other lane',
  'Riders keep out of the way of cars.\n+ More people cycle',
  'A row of trees in a bed between lanes, or along the edge.\n+ Soak up noise and make land worth more\n− Take room',
  'A low island. It changes only how the road looks.',
  'A concrete wall. It changes only how the road looks.',
];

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
