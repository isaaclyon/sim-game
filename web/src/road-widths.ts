// How wide roads are drawn, shared by everything that stands on or beside them.
import { OUTSIDE_ROAD } from './protocol-designs.ts';
import { lookOf, sectionOf } from './road-designs.ts';

/** The pavement beside a street or a main road, which road paint was drawn for. */
const SIDEWALK = 2;

/** Whether it is a main road, bus lanes or not: four lanes, and lights where four roads meet. */
export const isMain = (cls: number): boolean =>
  cls === 1 || cls === 8 || cls === OUTSIDE_ROAD || (lookOf(cls)?.main ?? false);

/** Whether the player has built none of these `[ax, ay, bx, by, class]` roads. */
export function isUnbuilt(segments: Float32Array): boolean {
  for (let i = 4; i < segments.length; i += 5) if (segments[i] !== OUTSIDE_ROAD) return false;
  return true;
}

/** From the middle to the edge of the asphalt, metres. */
export const roadHalfWidth = (cls: number): number => (sectionOf(cls) ?? sectionOf(0))?.half ?? 0;

/** From the middle to the outer edge of the pavement on the left, looking along the road, or on
 * the right. */
const edge = (cls: number, left: boolean): number =>
  (sectionOf(cls) ?? sectionOf(0))?.[left ? 'leftEdge' : 'rightEdge'] ?? 0;

/** The same on the side where it lies farther out. */
export const roadKerb = (cls: number): number => Math.max(edge(cls, true), edge(cls, false));

/** `extra` metres outside the asphalt of a preset, and as far across a design's pavement on the
 * left or right side of the road. */
export const beyond = (cls: number, extra: number, left: boolean): number => {
  const half = roadHalfWidth(cls);
  return extra ? half + (extra * (edge(cls, left) - half)) / SIDEWALK : half;
};
