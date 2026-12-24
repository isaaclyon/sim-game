// Turn lanes near junctions (ADR 0095), display only: what is left of the median as one begins, the
// lines along it and its arrows.
import * as THREE from 'three';
import type { Bay } from './bay-places.ts';
import { MARKINGS } from './palette.ts';
import type { Laid, Look } from './road-designs.ts';
import type { Pen } from './road-lines.ts';

/** From where a turn lane begins to where it has its full width, metres: the sim's `BAY_TAPER`. */
export const TAPER = 8;
const LINE = 0.15;
const ARROW = { length: 4, first: 5, every: 14 };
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
export function paintBay(
  pen: Pen,
  look: Look,
  s: Laid,
  bay: Bay,
  quad: (corners: number[][], color: THREE.Color) => void,
) {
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
  // Back from the stop line, as many as fit.
  const [a, b] = reach(middle);
  const [end, start] = bay.back ? [a, b] : [b, a];
  // On a curve the junction may lie past this segment.
  const cut = bay.back ? pen.from(middle) > -1e3 : pen.to(middle) < 1e3;
  if (!cut) return;
  for (let k = 0; k < 2; k++) {
    const tip = end - way * (ARROW.first + k * ARROW.every);
    if (way * (tip - start) < ARROW.length) break;
    turnArrow(pen, tip, middle, way, bay.right, quad);
  }
}

/** An arrow that bends to one side, its tip `at` metres along. */
function turnArrow(
  pen: Pen,
  at: number,
  middle: number,
  way: number,
  right: boolean,
  quad: (corners: number[][], color: THREE.Color) => void,
) {
  const side = right ? -1 : 1;
  // `d` metres back from the tip and `o` metres towards the way it bends.
  const p = (d: number, o: number) => pen.point(at - way * d, middle + way * side * o);
  const put = (a: number[], b: number[], c: number[], d: number[]) => {
    const area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    // Whichever way it bends, its face is up.
    quad(area > 0 ? [a, b, c, d] : [c, d, a, b], WHITE);
  };
  const w = 0.12;
  put(p(ARROW.length, 0.3 + w), p(0.6, 0.3 + w), p(ARROW.length, 0.3 - 3 * w), p(0.6, 0.3 - 3 * w));
  put(p(0.6 + 2 * w, 0), p(0.6 + 2 * w, 0.6), p(0.6 - 2 * w, 0), p(0.6 - 2 * w, 0.6));
  put(p(1.4, 0.6), p(0.6, 1.25), p(-0.2, 0.6), p(0.6, 1.25));
}
