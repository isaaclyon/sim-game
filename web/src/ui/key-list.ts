// The menu's Controls page: every key and mouse move, in the order a player needs them.
import { h } from './dom';

/** What it does, then its keys; words in brackets are not keys, such as `(drag)`. */
type Line = [string, ...string[]];

const mac = /Mac|iP(hone|ad)/.test(globalThis.navigator?.userAgent ?? '');
const CTRL = mac ? '⌘' : 'Ctrl';

const GROUPS: [string, Line[]][] = [
  [
    'Look around',
    [
      ['Move', 'W', 'A', 'S', 'D', '(or drag)'],
      ['Turn', 'Q', 'E', '(or right-drag)'],
      ['Zoom', '(mouse wheel)'],
      ['Inspect', '(click anything)'],
      ['Follow them', 'F'],
    ],
  ],
  [
    'Time',
    [
      ['Pause', 'Space'],
      ['Speed', '1', '2', '3'],
    ],
  ],
  [
    'Build',
    [
      ['Find anything', '/'],
      ['Pick something else', 'Tab'],
      ['Undo', CTRL, 'Z'],
      ['Redo', CTRL, 'Shift', 'Z'],
      ['Bulldoze', 'B'],
    ],
  ],
  [
    'Map views',
    [
      ['Next view', 'P'],
      ['Traffic', 'T'],
      ['Power', 'O'],
    ],
  ],
  [
    'Roads and services',
    [
      ['Straight road', 'R'],
      ['Curved road', 'V'],
      ['Main road', 'M'],
      ['Next power plant', 'G'],
      ['Power line', 'L'],
      ['Fire station', 'H'],
    ],
  ],
  [
    'Zones',
    [
      ['Homes: next kind', 'Z'],
      ['Shops: next kind', 'X'],
      ['Industry: next kind', 'C'],
      ['Offices', 'J'],
      ['Unzone', 'U'],
      ['Block, side, lot or area', 'K'],
    ],
  ],
  [
    'Quarters',
    [
      ['Another version', 'K'],
      ['Close the outline, then build', 'Enter'],
    ],
  ],
  [
    'Game',
    [
      ['Cancel', 'Esc', '(or right-click)'],
      ['This menu', 'Esc'],
      ['Sound on or off', 'N'],
      ['Frame timings', '`'],
    ],
  ],
];

export function keyList(): HTMLElement[] {
  return GROUPS.map(([title, lines]) =>
    h(
      'section',
      {},
      h('h3', {}, title),
      h(
        'dl',
        { class: 'keys' },
        ...lines.flatMap(([what, ...keys]) => [
          h('dt', {}, what),
          h(
            'dd',
            {},
            ...keys.map((k) =>
              /^\(.+\)$/.test(k) ? h('span', {}, k.slice(1, -1)) : h('kbd', {}, k),
            ),
          ),
        ]),
      ),
    ),
  );
}
