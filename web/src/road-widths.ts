// How wide roads are drawn, shared by everything that stands on or beside them.
import { lookOf } from './road-designs.ts';

/** Asphalt half-widths in metres, indexed by `RoadClass`: street, main road, alley, tree-lined,
 * one-way, one-way turned round, pedestrian, with bike lanes and with bus lanes. */
const HALF_WIDTHS = [4, 6, 4, 4, 4, 4, 4, 4, 6];
/** The pavement beside a preset. */
const SIDEWALK = 2;

/** Whether it is a main road, bus lanes or not: four lanes, and lights where four roads meet. */
export const isMain = (cls: number): boolean =>
  cls === 1 || cls === 8 || (lookOf(cls)?.main ?? false);

export const roadHalfWidth = (cls: number): number =>
  lookOf(cls)?.half ?? HALF_WIDTHS[cls] ?? HALF_WIDTHS[0];

/** From the middle to the outer edge of the pavement. A design's fills what its lanes leave. */
export const roadKerb = (cls: number): number => lookOf(cls)?.kerb ?? roadHalfWidth(cls) + SIDEWALK;

/** `extra` metres outside the asphalt of a preset, and as far across a design's pavement. */
export const beyond = (cls: number, extra: number): number => {
  const half = roadHalfWidth(cls);
  return extra ? half + (extra * (roadKerb(cls) - half)) / SIDEWALK : half;
};
