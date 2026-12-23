// How wide roads are drawn, shared by everything that stands on or beside them.

/** Asphalt half-widths in metres, indexed by `RoadClass`: street, main road, alley, tree-lined,
 * one-way, one-way turned round, pedestrian, with bike lanes and with bus lanes. */
const HALF_WIDTHS = [4, 6, 4, 4, 4, 4, 4, 4, 6];

/** Whether it is a main road, bus lanes or not: four lanes, and lights where four roads meet. */
export const isMain = (cls: number): boolean => cls === 1 || cls === 8;

export const roadHalfWidth = (cls: number): number => HALF_WIDTHS[cls] ?? HALF_WIDTHS[0];
