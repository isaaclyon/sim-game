// Turn lanes near junctions (ADR 0095), display only: what is left of the median as one begins, the
// lines along it and its arrows.
import * as THREE from 'three';
import type { Bay } from './bay-places.ts';
import { MARKINGS } from './palette.ts';
import { StripKind, TurnBit } from './protocol-designs.ts';
import type { Laid, Look } from './road-designs.ts';
import type { Pen } from './road-lines.ts';

/** From where a turn lane begins to where it has its full width, metres: the sim's `BAY_TAPER`. */
export const TAPER = 8;
const LINE = 0.15;
const ARROW = { length: 4, first: 5, every: 14 };
type Quad = (corners: number[][], color: THREE.Color) => void;
/** Half the width of an arrow's shaft. */
const W = 0.14;
const WHITE = new THREE.Color(MARKINGS.edge);
const YELLOW = new THREE.Color(MARKINGS.centre);

/** `[left start, left end, right start, right end]` of what is left of the strip beside a taper:
 * cars go over from the lanes on one side of it to the other. */
export function wedge(pen: Pen, s: Laid, bay: Bay, inset: number): number[][] | undefined {
  const way = bay.back ? -1 : 1;
  const [lo, hi] = [pen.from(0, true), pen.to(0, true)];
  const cut = (at: number) => Math.min(Math.max(at, lo), hi);
  const [near, far] = [bay.begins, bay.begins + way * TAPER];
  if (cut(near) === cut(far)) return undefined;
  // The side its own lanes are on is gone first.
  const ownLeft = bay.right === !bay.back;
  const [l, r] = [s.left - inset, s.right + inset];
  const [left, right] = ownLeft ? [near, far] : [far, near];
  return bay.back
    ? [
        pen.point(cut(left), l),
        pen.point(cut(near), l),
        pen.point(cut(right), r),
        pen.point(cut(near), r),
      ]
    : [
        pen.point(cut(near), l),
        pen.point(cut(left), l),
        pen.point(cut(near), r),
        pen.point(cut(right), r),
      ];
}

/** The lines beside a turn lane, yellow towards cars that come the other way, and its arrows. */
export function paintBay(pen: Pen, look: Look, s: Laid, bay: Bay, quad: Quad) {
  const way = bay.back ? -1 : 1;
  const ownLeft = bay.right === !bay.back;
  const middle = (s.left + s.right) / 2;
  const full = bay.begins + way * TAPER;
  const reach = (o: number): [number, number] =>
    bay.back ? [pen.from(o), full] : [full, pen.to(o)];
  const line = (o: number, color: THREE.Color) => {
    const [a, b] = reach(o);
    if (b > a) pen.strip(a, b, o, LINE, color);
  };
  const beyond = look.strips.find((l) => (ownLeft ? l.left === s.right : l.right === s.left));
  const [own, other] = ownLeft ? [s.left, s.right] : [s.right, s.left];
  line(own, WHITE);
  if (beyond) line(other + (ownLeft ? 0.1 : -0.1), beyond.back === bay.back ? WHITE : YELLOW);
  inFront(pen, full, middle, way, bay.right ? TurnBit.Right : TurnBit.Left, quad);
}

/** What cars may do in a lane, painted: an arrow for each of `turns`, its tip `at` metres along. */
function turnArrows(pen: Pen, at: number, middle: number, way: number, turns: number, quad: Quad) {
  for (const [bit, side] of [
    [TurnBit.Left, 1],
    [TurnBit.Right, -1],
    [TurnBit.On, 0],
  ]) {
    if (!(turns & bit)) continue;
    // `d` metres back from the tip and `o` metres towards the way it bends.
    const p = (d: number, o: number) => pen.point(at - way * d, middle + way * (side || 1) * o);
    const put = (a: number[], b: number[], c: number[], d: number[]) => {
      const area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
      // Whichever way it bends, its face is up.
      quad(area < 0 ? [a, b, c, d] : [c, d, a, b], WHITE);
    };
    const bar = (d0: number, d1: number, o0: number, o1: number) =>
      put(p(d0, o0), p(d1, o0), p(d0, o1), p(d1, o1));
    bar(ARROW.length, side ? 0.6 : 1, -W, W);
    if (side) bar(0.6 + 2 * W, 0.6 - 2 * W, 0, 0.6);
    if (side) put(p(1.4, 0.6), p(0.6, 1.3), p(-0.2, 0.6), p(0.6, 1.3));
    else put(p(1.2, 0.5), p(-0.4, 0), p(1.2, -0.5), p(-0.4, 0));
  }
}

/** Those of the lanes whose turns the player drew, at the end each comes to. */
export function paintArrows(pen: Pen, look: Look, quad: Quad) {
  for (const s of look.strips)
    if (s.kind === StripKind.Car && s.turns) {
      const middle = (s.left + s.right) / 2;
      inFront(pen, undefined, middle, s.back ? -1 : 1, s.turns, quad);
    }
}

/** Arrows back from a stop line, as many as fit past `start`; none where the road goes on. */
function inFront(
  pen: Pen,
  start: number | undefined,
  middle: number,
  way: number,
  turns: number,
  quad: Quad,
) {
  const end = pen.stop(middle, way > 0);
  if (end === undefined) return;
  for (let k = 0; k < 2; k++) {
    const tip = end - way * (ARROW.first + k * ARROW.every);
    const tail = tip - way * ARROW.length;
    if (start !== undefined && way * (tail - start) < 0) break;
    // The rest are on other segments of the curve.
    if (Math.min(tip, tail) < 0 || Math.max(tip, tail) > pen.length) continue;
    turnArrows(pen, tip, middle, way, turns, quad);
  }
}
