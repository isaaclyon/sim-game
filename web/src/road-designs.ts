// The city's road designs as the page knows them (ADR 0084), and how each class lies on the
// ground. One list, filled from the `designs` message before the roads that use it arrive, so
// everything drawn from `[ax, ay, bx, by, class]` can look a class up. Display only.
//
// Offsets are metres left of the middle, looking along the road, as everywhere in road paint.
import { type Layout, type Strip, StripKind } from './protocol-designs.ts';

/** Classes from here on are designs: this, plus twice the number, plus 1 when turned round. */
export const DESIGNS = 16;
/** From the middle to the outer edge of the pavement: of a street and of a main road. */
const KERBS = [6, 8];
const NARROW = 8;

export interface Design extends Layout {
  name: string;
  hidden: boolean;
}

/** A strip on the ground: `left` and `right` edges, and whether traffic on it runs back. */
export interface Laid {
  kind: StripKind;
  back: boolean;
  left: number;
  right: number;
}

/** A design as one road shows it, turned round or not. */
export interface Look {
  main: boolean;
  /** From the middle to the edge of the asphalt, and of the pavement. */
  half: number;
  kerb: number;
  /** 1 or -1 when cars go only along the road, or only against it; else 0. */
  way: number;
  /** The two sides differ, so which way it is drawn matters. */
  uneven: boolean;
  strips: Laid[];
}

export const divides = (kind: StripKind) => kind >= StripKind.Trees;

let designs: Design[] = [];
let looks: (Look | undefined)[] = [];

/** Reads `[main, hidden, n, then kind, back, width per strip]` per design. */
export function unpackDesigns(data: Uint8Array, names: string[] = []): Design[] {
  const out: Design[] = [];
  for (let i = 0; i < data.length; i += 3 + 3 * data[i + 2]) {
    const strips = Array.from({ length: data[i + 2] }, (_, k): Strip => {
      const [kind, back, width] = data.subarray(i + 3 + 3 * k, i + 6 + 3 * k);
      return { kind: kind as StripKind, back: back === 1, width };
    });
    const name = names[out.length] ?? '';
    out.push({ main: data[i] === 1, hidden: data[i + 1] === 1, name, strips });
  }
  return out;
}

export function setDesigns(list: Design[]) {
  designs = list;
  looks = [];
}

export const isDesign = (cls: number) => cls >= DESIGNS;
/** The design a class is built to, whichever way it runs. */
export const designOf = (cls: number): Design | undefined => designs[(cls - DESIGNS) >> 1];
/** The designs on the road board, with the class each is drawn with. */
export const listedDesigns = (): [number, Design][] =>
  designs.map((d, i): [number, Design] => [DESIGNS + 2 * i, d]).filter(([, d]) => !d.hidden);

/** The same road seen from its other end. */
export const turnedRound = (strips: Strip[]): Strip[] =>
  [...strips].reverse().map((s) => ({ ...s, back: !divides(s.kind) && !s.back }));

/** How a layout lies on the ground. */
export function layOut({ main, strips }: Layout): Look {
  const width = strips.reduce((sum, s) => sum + s.width, 0) / 10;
  let left = width / 2;
  const laid = strips.map((s): Laid => {
    const strip = { kind: s.kind, back: s.back, left, right: left - s.width / 10 };
    left = strip.right;
    return strip;
  });
  const driven = strips.filter((s) => s.kind === StripKind.Car || s.kind === StripKind.Bus);
  const [back, on] = [driven.some((s) => s.back), driven.some((s) => !s.back)];
  const way = back === on ? 0 : on ? 1 : -1;
  const key = (list: Strip[]) => list.map((s) => `${s.kind}${s.back}${s.width}`).join();
  const uneven = key(strips) !== key(turnedRound(strips));
  return { main, half: width / 2, kerb: KERBS[width > NARROW ? 1 : 0], way, uneven, strips: laid };
}

/** How roads of a class lie on the ground; undefined for a preset. */
export function lookOf(cls: number): Look | undefined {
  if (cls < DESIGNS) return undefined;
  const at = cls - DESIGNS;
  const design = designOf(cls);
  if (!looks[at] && design)
    looks[at] = layOut(at & 1 ? { ...design, strips: turnedRound(design.strips) } : design);
  return looks[at];
}

/** What is painted where two strips meet: one line, two, or none where something stands. */
export interface Line {
  /** Metres left of the middle. */
  at: number;
  look: 'dashed' | 'solid' | 'double';
  /** Between cars going opposite ways: yellow. */
  centre: boolean;
  /** Along something that stands, and as long as that. */
  beside: boolean;
}

export function paintLines({ main, strips, half }: Look): Line[] {
  const out: Line[] = [];
  const edge = (s: Laid | undefined, at: number, beside: boolean) => {
    // A main road has a line along its kerbs; so has any lane beside something that stands.
    if (!s || divides(s.kind) || s.kind === StripKind.Bike) return;
    out.push({ at, look: 'solid', centre: false, beside });
  };
  if (main) {
    edge(strips[0], half - 0.2, false);
    edge(strips.at(-1), 0.2 - half, false);
  }
  for (let i = 1; i < strips.length; i++) {
    const [a, b] = [strips[i - 1], strips[i]];
    const at = a.right;
    if (divides(a.kind) || divides(b.kind)) {
      if (!divides(b.kind)) edge(b, at - 0.15, true);
      if (!divides(a.kind)) edge(a, at + 0.15, true);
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
