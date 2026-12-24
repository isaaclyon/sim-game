// The city's road designs as the page knows them (ADR 0084), and how each class lies on the
// ground. One list, filled from the `designs` message before the roads that use it arrive, so
// everything drawn from `[ax, ay, bx, by, class]` can look a class up. Display only.
//
// Offsets are metres left of the middle, looking along the road, as everywhere in road paint.
import {
  BayBit,
  type DesignMessage,
  type Layout,
  type Strip,
  StripKind,
} from './protocol-designs.ts';

/** Classes from here on are designs: this, plus twice the number, plus 1 when turned round. */
export const DESIGNS = 16;

/** How a road lies on the ground: metres from its middle to the edge of the asphalt, to the outer
 * edge of the pavement on either side, and to the left edge of each strip. */
export interface Section {
  half: number;
  leftEdge: number;
  rightEdge: number;
  lefts: number[];
}

export interface Design extends Layout {
  name: string;
  hidden: boolean;
  section: Section;
}

/** A strip on the ground: `left` and `right` edges, and whether traffic on it runs back. */
export interface Laid {
  kind: StripKind;
  back: boolean;
  left: number;
  right: number;
  /** `BayBit`s of the turn lanes it makes room for, along the road as it is drawn. */
  bays: number;
  /** `TurnBit`s the player drew on a lane; 0 = the usual ones. */
  turns: number;
}

/** A design as one road shows it, turned round or not. */
export interface Look {
  main: boolean;
  /** From the middle to the edge of the asphalt, and to those of the pavements. */
  half: number;
  leftEdge: number;
  rightEdge: number;
  /** 1 or -1 when cars go only along the road, or only against it; else 0. */
  way: number;
  /** The two sides differ, so which way it is drawn matters. */
  uneven: boolean;
  /** Between the pavements. */
  strips: Laid[];
}

export const divides = (kind: StripKind) => kind >= StripKind.Trees;

let presets: Section[] = [];
let designs: Design[] = [];
let looks: (Look | undefined)[] = [];

/** Reads `[main, hidden, n, then kind, packed, width per strip]` per layout. */
export function unpackLayouts(data: Uint8Array): (Layout & { hidden: boolean })[] {
  const out: (Layout & { hidden: boolean })[] = [];
  for (let i = 0; i < data.length; i += 3 + 3 * data[i + 2]) {
    const strips = Array.from({ length: data[i + 2] }, (_, k): Strip => {
      const [kind, packed, width] = data.subarray(i + 3 + 3 * k, i + 6 + 3 * k);
      const strip = { kind: kind as StripKind, back: (packed & 1) === 1, width };
      return packed > 1 ? { ...strip, turns: packed >> 1 } : strip;
    });
    out.push({ main: data[i] === 1, hidden: data[i + 1] === 1, strips });
  }
  return out;
}

/** Reads `[half, left edge, right edge, n, then left per strip]` per road, centimetres right of its middle. */
function unpackSections(data: Int16Array): Section[] {
  const out: Section[] = [];
  for (let i = 0; i < data.length; i += 4 + data[i + 3]) {
    const lefts = [...data.subarray(i + 4, i + 4 + data[i + 3])].map((cm) => (0 - cm) / 100);
    const [half, leftEdge, rightEdge] = [...data.subarray(i, i + 3)].map((cm) => cm / 100);
    out.push({ half, leftEdge, rightEdge, lefts });
  }
  return out;
}

type Sent<T> = Omit<Extract<DesignMessage, { type: T }>, 'type'>;

export function setDesigns({ layouts, names, sections }: Sent<'designs'>) {
  const laid = unpackSections(sections);
  designs = unpackLayouts(layouts).map((l, i) => ({ ...l, name: names[i], section: laid[i] }));
  looks = [];
}

/** The presets' sections, by class. They arrive with every city, before its roads. */
export function setPresets(sections: Int16Array) {
  presets = unpackSections(sections);
}

export const isDesign = (cls: number) => cls >= DESIGNS;
/** The design a class is built to, whichever way it runs. */
export const designOf = (cls: number): Design | undefined => designs[(cls - DESIGNS) >> 1];
/** The designs on the road board, with the class each is drawn with. */
export const listedDesigns = (): [number, Design][] =>
  designs.map((d, i): [number, Design] => [DESIGNS + 2 * i, d]).filter(([, d]) => !d.hidden);

/** The same road seen from its other end. */
const turnedRound = (strips: Strip[]): Strip[] =>
  [...strips].reverse().map((s) => {
    const turns = s.turns ?? 0;
    const swapped = divides(s.kind) ? ((turns & BayBit.On) << 1) | (turns >> 1) : turns;
    return { ...s, back: !divides(s.kind) && !s.back, turns: swapped };
  });

/** How a design lies on the ground along a road, or along one that runs against it. */
export function layOut({ main, strips, section }: Design, turned = false): Look {
  const { half, lefts } = section;
  let edges = [section.leftEdge, section.rightEdge];
  let laid = strips
    .map(({ kind, back, width, turns }, i): Laid => {
      const bays = divides(kind) ? (turns ?? 0) : 0;
      const drawn = kind === StripKind.Car ? (turns ?? 0) : 0;
      return { kind, back, left: lefts[i], right: lefts[i] - width / 10, bays, turns: drawn };
    })
    .filter((s) => s.kind !== StripKind.Sidewalk);
  if (turned) {
    edges = edges.reverse();
    laid = laid.reverse().map(({ kind, back, left, right, bays, turns }) => {
      const other = ((bays & BayBit.On) << 1) | (bays >> 1);
      return {
        kind,
        back: !divides(kind) && !back,
        left: 0 - right,
        right: 0 - left,
        bays: other,
        turns,
      };
    });
  }
  const driven = laid.filter((s) => s.kind === StripKind.Car || s.kind === StripKind.Bus);
  const [back, on] = [driven.some((s) => s.back), driven.some((s) => !s.back)];
  const way = back === on ? 0 : on ? 1 : -1;
  const key = (list: Strip[]) =>
    list.map((s) => `${s.kind}${s.back}${s.width}.${s.turns ?? 0}`).join();
  const uneven = key(strips) !== key(turnedRound(strips));
  const [leftEdge, rightEdge] = edges;
  return { main, half, leftEdge, rightEdge, way, uneven, strips: laid };
}

/** How roads of a class lie on the ground; undefined for a preset. */
export function lookOf(cls: number): Look | undefined {
  if (cls < DESIGNS) return undefined;
  const at = cls - DESIGNS;
  const design = designOf(cls);
  if (!looks[at] && design) looks[at] = layOut(design, (at & 1) === 1);
  return looks[at];
}

export const sectionOf = (cls: number): Section | Look | undefined => lookOf(cls) ?? presets[cls];

/** What is painted where two strips meet: one line, two, or none where something stands. */
export interface Line {
  /** Metres left of the middle. */
  at: number;
  look: 'dashed' | 'solid' | 'double';
  /** Between cars going opposite ways: yellow. */
  centre: boolean;
  /** Along something that stands, and as long as that. */
  beside: boolean;
  /** The strip it is beside, if that makes room for turn lanes. */
  bay?: Laid;
}

export function paintLines({ main, strips, half }: Look): Line[] {
  const out: Line[] = [];
  const edge = (s: Laid | undefined, at: number, beside: boolean, by?: Laid) => {
    // A main road has a line along its kerbs; so has any lane beside something that stands.
    if (!s || divides(s.kind) || s.kind === StripKind.Bike) return;
    out.push({ at, look: 'solid', centre: false, beside, ...(by?.bays ? { bay: by } : {}) });
  };
  if (main) {
    edge(strips[0], half - 0.2, false);
    edge(strips.at(-1), 0.2 - half, false);
  }
  for (let i = 1; i < strips.length; i++) {
    const [a, b] = [strips[i - 1], strips[i]];
    const at = a.right;
    if (divides(a.kind) || divides(b.kind)) {
      if (!divides(b.kind)) edge(b, at - 0.15, true, a);
      if (!divides(a.kind)) edge(a, at + 0.15, true, b);
    } else if (a.kind !== b.kind && a.back === b.back)
      out.push({ at, look: 'solid', centre: false, beside: false });
    else if (a.back !== b.back)
      out.push({ at, look: main ? 'double' : 'dashed', centre: true, beside: false });
    else out.push({ at, look: 'dashed', centre: false, beside: false });
  }
  return out;
}

/** The strips cars, buses or riders come up on, driving towards the start of an arm that looks
 * `outward` along the road, as `[lo, hi]` metres left of the arm, inside to outside. */
export function arriving(look: Look, outward: boolean, kinds: StripKind[]): [number, number][] {
  return look.strips
    .filter((s) => kinds.includes(s.kind) && s.back === outward)
    .map((s): [number, number] => (outward ? [s.right, s.left] : [-s.left, -s.right]))
    .sort((a, b) => a[0] - b[0]);
}
