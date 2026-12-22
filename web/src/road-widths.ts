// How wide roads are drawn, shared by everything that stands on or beside them.

/** Asphalt half-widths in metres, indexed by `RoadClass`: street, main road, alley, tree-lined,
 * one-way, one-way turned round and pedestrian. */
const HALF_WIDTHS = [4, 6, 4, 4, 4, 4, 4];

export const roadHalfWidth = (cls: number): number => HALF_WIDTHS[cls] ?? HALF_WIDTHS[0];
