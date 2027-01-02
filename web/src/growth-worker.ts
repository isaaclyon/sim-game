// The worker's side of growth areas (ADR 0119): it asks the sim.
import type { Sim } from './pkg/sim_wasm';
import type { GrowthArea, GrowthCommand, GrowthReason, GrowthWait, QuarterKind } from './protocol';

/** Whether the town took it. */
export function growthCommand(s: Sim, msg: GrowthCommand): boolean {
  if (msg.type === 'letGrow') return s.let_grow(msg.area, msg.steady);
  if (msg.type === 'keepReserve') return s.keep_reserve(msg.dollars);
  return s.answer_area(msg.area, msg.phase, msg.answer);
}

/** The areas as the sim packs them; see `growth_areas` in sim-wasm. */
export function readGrowth(s: Sim): { key: string; areas: GrowthArea[]; reserve: number } {
  const reserve = s.growth_reserve();
  const data = s.growth_areas();
  const areas: GrowthArea[] = [];
  let i = 0;
  const next = (n: number) => {
    i += n;
    return data.slice(i - n, i);
  };
  while (i < data.length) {
    const [id, kind, phase, wait, done, blocks, asks, corners, left, ...own] = next(14);
    const [steady, blocksToday, costToday, blocksBefore, costBefore] = own;
    const facts = asks ? next(12) : null;
    const outline = next(corners);
    const roads = next(left);
    let proposal: GrowthArea['proposal'] = null;
    if (facts) {
      const [reason, wanted, lots, cost, affordable, length, strain, x, y, streets, zones, leaves] =
        facts;
      proposal = {
        reason: reason as GrowthReason,
        wanted,
        lots,
        cost,
        affordable: affordable === 1,
        leavesReserve: leaves === 1,
        length,
        strain,
        at: [x, y],
        roads: next(streets),
        zones: next(zones),
      };
    }
    areas.push({
      id,
      kind: kind as QuarterKind,
      phase,
      wait: wait as GrowthWait,
      done,
      blocks,
      outline,
      roads,
      proposal,
      steady: steady
        ? {
            today: { blocks: blocksToday, cost: costToday },
            yesterday: { blocks: blocksBefore, cost: costBefore },
          }
        : null,
    });
  }
  return { key: `${reserve},${data.join()}`, areas, reserve };
}
