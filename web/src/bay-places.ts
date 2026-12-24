// Where turn lanes lie on the roads (ADR 0095), display only: the sim says where each begins and ends.
import { BayBit, StripKind } from './protocol-designs.ts';
import type { Laid, Look } from './road-designs.ts';

/** A turn lane on one segment: for cars going along it or back, on their left or right. */
export interface Bay {
  back: boolean;
  right: boolean;
  /** Where it begins, metres along the segment; outside it if that is on another. */
  begins: number;
}

const known = new WeakMap<Float32Array, Float32Array>();

/** Keeps `[until, from, hands]` per segment, see `World::write_road_bays`. */
export function setBays(segments: Float32Array, bays: Float32Array) {
  known.set(segments, bays);
}

/** The turn lanes that take the room of strip `s` on `segment`. */
export function baysOf(segments: Float32Array, segment: number, look: Look, s: Laid): Bay[] {
  const all = known.get(segments);
  const hands = all?.[3 * segment + 2] ?? 0;
  if (!all || !hands || !s.bays) return [];
  const [until, from] = all.subarray(3 * segment, 3 * segment + 2);
  const out: Bay[] = [];
  for (const back of [false, true]) {
    if (!(s.bays & (back ? BayBit.Back : BayBit.On))) continue;
    // Beside the lanes it is for; on their left, unless it lies outside them.
    const lane = look.strips.find((l) => l.kind === StripKind.Car && l.back === back);
    if (!lane) continue;
    const right = lane.left > s.left === !back;
    const there = (hands >> (back ? 2 : 0)) & (right ? 2 : 1);
    if (there) out.push({ back, right, begins: back ? until : from });
  }
  return out;
}

/** The part of a segment where the strip still stands, up to where the taper begins. */
export function standing(bays: Bay[]): [number, number] {
  let [lo, hi] = [-Infinity, Infinity];
  for (const b of bays) {
    if (b.back) lo = Math.max(lo, b.begins);
    else hi = Math.min(hi, b.begins);
  }
  return [lo, hi];
}
