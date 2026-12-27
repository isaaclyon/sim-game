// What the road design screen does to a layout, and the words for what the sim says of it
// (ADR 0084). The sim decides what is a road; here a new strip only goes where it usually fits.
import {
  type DesignQuote,
  Fault,
  type Layout,
  Note,
  packStrip,
  type Strip,
  StripKind,
} from '../protocol-designs.ts';
import { divides } from '../road-designs.ts';

export const STRIP_NAMES = [
  'Car',
  'Bus',
  'Bike',
  'Trees',
  'Median',
  'Barrier',
  'Sidewalk',
  'Platform',
  'Parking',
];
export const BETWEEN_STRIPS: StripKind[] = [
  StripKind.Trees,
  StripKind.Median,
  StripKind.Barrier,
  StripKind.Platform,
  StripKind.Parking,
];
const LANES: StripKind[] = [StripKind.Car, StripKind.Bus, StripKind.Bike];

const lastIndex = (strips: Strip[], test: (s: Strip) => boolean) =>
  strips.reduce((last, s, i) => (test(s) ? i : last), -1);

/** Where a strip goes: lanes on the side of their direction, buses outside cars and bikes
 * outside both; what stands between lanes right of the strip `at`, or between the directions. */
export function placeFor(strips: Strip[], strip: Strip, at: number | null): number {
  const outward = (s: Strip) => LANES.indexOf(s.kind);
  const firstOn = strips.findIndex((s) => !divides(s.kind) && !s.back);
  const lastBack = lastIndex(strips, (s) => !divides(s.kind) && s.back);
  if (strip.kind === StripKind.Platform) {
    // To the right of the inner bus lane, seen the way its buses go.
    const free = (i: number) => strips[i]?.kind !== StripKind.Platform;
    if (strips[firstOn]?.kind === StripKind.Bus && free(firstOn + 1)) return firstOn + 1;
    if (strips[lastBack]?.kind === StripKind.Bus && free(lastBack - 1)) return lastBack;
  }
  if (divides(strip.kind)) {
    if (at !== null) return at + 1;
    return lastBack >= 0 ? lastBack + 1 : Math.max(firstOn, 0);
  }
  if (strip.back) {
    const beside = strips.findIndex((s) => s.back && outward(s) <= outward(strip));
    if (beside >= 0) return beside;
    return lastBack >= 0 ? lastBack + 1 : 0;
  }
  const beside = lastIndex(
    strips,
    (s) => !divides(s.kind) && !s.back && outward(s) <= outward(strip),
  );
  if (beside >= 0) return beside + 1;
  return firstOn >= 0 ? firstOn : strips.length;
}

const walks = (strips: Strip[]) => strips[0]?.kind === StripKind.Sidewalk;

/** The first and last place for a strip that is no sidewalk. */
export const between = (strips: Strip[]): [number, number] =>
  walks(strips) ? [1, strips.length - 2] : [0, strips.length - 1];

/** The strips with a sidewalk of this many decimetres at either end. */
export const withWalks = (strips: Strip[], width: number): Strip[] => {
  const walk = { kind: StripKind.Sidewalk, back: false, width };
  return walks(strips) ? strips : [{ ...walk }, ...strips, { ...walk }];
};

export const withoutWalks = (strips: Strip[]) =>
  strips.filter((s) => s.kind !== StripKind.Sidewalk);

/** Adds a strip where it belongs; the new list and the strip's place in it. */
export function insert(strips: Strip[], strip: Strip, at: number | null): [Strip[], number] {
  const [lo, hi] = between(strips);
  const place = Math.min(Math.max(placeFor(strips, strip, at), lo), hi + 1);
  return [[...strips.slice(0, place), strip, ...strips.slice(place)], place];
}

/** Decimetres between the pavements of a main road and of the widest road, as the sim has them. */
const ROOM = [120, 260];
/** And between the outer edges of its pavements. */
const GROUND = [160, 300];

/** Takes what does not fit in a main road's ground, or the widest road's if that is too little, out of the widest strips, none below its `usual` width, so one more
 * strip needs no narrowing by hand. Sidewalks wider than the ground then left give way too. */
export function makeRoom(strips: Strip[], usual: (kind: StripKind) => number, step: number) {
  const out = strips.map((s) => ({ ...s }));
  const taken = () => withoutWalks(out).reduce((sum, s) => sum + s.width, 0);
  const least = withoutWalks(out).reduce((sum, s) => sum + usual(s.kind), 0);
  const size = least > ROOM[0] ? 1 : 0;
  let over = taken() - ROOM[size];
  while (over > 0) {
    const roomy = withoutWalks(out).filter((s) => s.width - step >= usual(s.kind));
    if (!roomy.length) break;
    roomy.reduce((a, b) => (b.width > a.width ? b : a)).width -= step;
    over -= step;
  }
  const left = Math.floor((GROUND[size] - taken()) / 2 / step) * step;
  for (const s of out)
    if (s.kind === StripKind.Sidewalk) s.width = Math.max(Math.min(s.width, left), usual(s.kind));
  return out;
}

/** The direction with the fewest lanes of a kind, for the next one; along the road in a tie. */
export function barer(strips: Strip[], kind: StripKind): boolean {
  const count = (back: boolean) => strips.filter((s) => s.kind === kind && s.back === back).length;
  return count(true) < count(false);
}

/** Moves the strip at `from` to `to`, both kept on the road. */
export function move(strips: Strip[], from: number, to: number): [Strip[], number] {
  if (strips[from].kind === StripKind.Sidewalk) return [strips, from];
  const out = [...strips];
  const [lo, hi] = between(strips);
  const place = Math.min(Math.max(to, lo), hi);
  const [strip] = out.splice(from, 1);
  out.splice(place, 0, strip);
  return [out, place];
}

/** Turns a lane to go the other way, on that side of the road. */
export function flip(strips: Strip[], at: number): [Strip[], number] {
  const strip = { ...strips[at], back: !strips[at].back };
  return insert(
    strips.filter((_, i) => i !== at),
    strip,
    null,
  );
}

const packed = ({ strips }: Layout) => strips.map((s) => [s.kind, packStrip(s), s.width]).join();

export const sameLayout = (a: Layout, b: Layout) => a.main === b.main && packed(a) === packed(b);

/** A name for a road nobody named, such as `Main road 2+1, bus`. */
export function plainName({ main, strips }: Layout): string {
  const lanes = (back: boolean) =>
    strips.filter((s) => s.kind <= StripKind.Bus && s.back === back).length;
  const has = (kind: StripKind) => strips.some((s) => s.kind === kind);
  const [on, back] = [lanes(false), lanes(true)];
  if (!on && !back) return main ? 'New main road' : 'New street';
  const ways = on && back ? `${on}+${back}` : `one-way ${on + back}`;
  const extra = has(StripKind.Bus)
    ? ', bus'
    : has(StripKind.Bike)
      ? ', bikes'
      : has(StripKind.Trees)
        ? ', trees'
        : '';
  return `${main ? 'Main' : 'Street'} ${ways}${extra}`;
}

/** `name`, or the first of `name 2`, `name 3`… that no design has. */
export function freeName(name: string, taken: string[]): string {
  if (!taken.includes(name)) return name;
  let n = 2;
  while (taken.includes(`${name.slice(0, 20)} ${n}`)) n++;
  return `${name.slice(0, 20)} ${n}`;
}

const metres = (m: number) => `${Math.round(m * 10) / 10}`;

/** Why a design is no road; empty when it is one. */
export function faultText({ fault, strip, width, room, reach, beyond }: DesignQuote): string {
  switch (fault) {
    case Fault.None:
      return '';
    case Fault.NoCars:
      return 'A road needs a lane for cars';
    case Fault.TooWide:
      return `Too wide: ${metres(width)} of ${metres(room)} m. Narrow a strip or take one out`;
    case Fault.TooManyLanes:
      return 'Four lanes for cars and buses each way at most';
    case Fault.Crossed:
      return 'Traffic keeps right: this lane is on the wrong side';
    case Fault.BusAlone:
      return 'A bus lane needs a lane for cars going the same way';
    case Fault.BusInside:
      return 'A bus lane is the outer lane, or the inner one with a platform beside it';
    case Fault.TwoBikeLanes:
      return 'One bike lane each way at most';
    case Fault.StripWidth:
      return 'This strip is too narrow or too wide';
    case Fault.TooManyStrips:
      return 'Too many strips: 24 at most';
    case Fault.TooManyDesigns:
      return 'This town has as many road designs as it can keep';
    case Fault.WalkTooWide:
      return `The ${strip === 0 ? 'left' : 'right'} sidewalk ends ${metres(beyond)} m too far out: a road reaches ${metres(reach)} m to either side of its middle. Narrow it or a lane`;
    case Fault.PlatformPlace:
      return 'A platform belongs beside a bus lane in the middle of the road, on its right';
    case Fault.TurnLanePlace:
      return 'A turn lane needs 2.8 m beside a lane for cars that it is for';
    case Fault.Arrows:
      return 'These arrows send cars across each other, or leave a turn to no lane';
    case Fault.WalkPlace:
      return 'Sidewalks belong along both edges';
  }
}

/** What to know before building it: a `+ ` or `− ` line each, or plain. */
export function noteLines({ notes }: DesignQuote): string[] {
  const lines: [number, string][] = [
    [Note.Buses, '+ Buses and fire trucks pass the queue in their own lane'],
    [Note.Trees, '+ Trees soak up noise and make the land beside the road worth more'],
    [
      Note.SideLanes,
      '+ Side lanes: cars stop at the door there, out of the way of the rest. Fewer drive through them',
    ],
    [Note.OneWay, '− Cars go one way only'],
    [Note.SingleFile, '− Where there is one lane for cars, all wait behind one that turns'],
    [Note.BikesOneSide, '− Riders have a lane one way only'],
    [Note.BikesInside, '− Cars from the lanes outside a bike lane cross it when they turn'],
    [Note.Wide, '− As wide as a main road: replacing a street can demolish buildings beside it'],
    [
      Note.Widest,
      '− Wider than a main road: junctions need longer blocks, and it can demolish buildings beside it',
    ],
    [Note.Wider, '− Wider than a street: replacing one can demolish buildings beside it'],
    [
      Note.Uneven,
      'Its sides differ: draw it the way ↑ points, or use Upgrade on it again to turn it round',
    ],
    [
      Note.Parted,
      'Cars keep to their side of a divider until the next junction: right from the kerb side, left from the inner one',
    ],
    [Note.RightOverBuses, '− Cars that turn right cross the bus lane'],
    [
      Note.Platforms,
      '+ Buses in the middle pass the queues and stop at platforms. Each stop needs a crossing within 100 m',
    ],
    [
      Note.Stages,
      notes & Note.TurnLanes
        ? '+ People cross it in stages and wait on the islands, but not where a turn lane takes an island’s place'
        : '+ People cross it in stages and wait on the islands, so each light is shorter',
    ],
    [
      Note.TurnLanes,
      '+ Turn lanes near junctions: cars that turn wait out of the way of the rest, and get a light of their own',
    ],
    [Note.Parking, '+ Kerb parking: cars can park along the street'],
    [Note.Walled, '− People cross it only at junctions and crosswalks'],
  ];
  return lines.filter(([bit]) => notes & bit).map(([, text]) => text);
}
