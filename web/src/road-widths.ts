// How wide roads are drawn, shared by everything that stands on or beside them.
import { lookOf, sectionOf } from './road-designs.ts';

/** The pavement beside a street or a main road, which road paint was drawn for. */
const SIDEWALK = 2;

/** Whether it is a main road, bus lanes or not: four lanes, and lights where four roads meet. */
export const isMain = (cls: number): boolean =>
  cls === 1 || cls === 8 || (lookOf(cls)?.main ?? false);

/** From the middle to the edge of the asphalt, metres. */
export const roadHalfWidth = (cls: number): number => (sectionOf(cls) ?? sectionOf(0))?.half ?? 0;

/** From the middle to the outer edge of the pavement. */
export const roadKerb = (cls: number): number => (sectionOf(cls) ?? sectionOf(0))?.kerb ?? 0;

/** `extra` metres outside the asphalt of a preset, and as far across a design's pavement. */
export const beyond = (cls: number, extra: number): number => {
  const half = roadHalfWidth(cls);
  return extra ? half + (extra * (roadKerb(cls) - half)) / SIDEWALK : half;
};
