// The worker's side of growth areas (ADR 0119): it asks the sim.
import type { Sim } from './pkg/sim_wasm';
import type { GrowthArea, GrowthReason, GrowthWait, QuarterKind } from './protocol';

/** The areas as the sim packs them; see `growth_areas` in sim-wasm. */
export function readGrowth(s: Sim): { key: string; areas: GrowthArea[] } {
  const data = s.growth_areas();
  const areas: GrowthArea[] = [];
  let i = 0;
  const next = (n: number) => {
    i += n;
    return data.slice(i - n, i);
  };
  while (i < data.length) {
    const [id, kind, phase, wait, done, blocks, asks, corners, left] = next(9);
    const facts = asks ? next(11) : null;
    const outline = next(corners);
    const roads = next(left);
    let proposal: GrowthArea['proposal'] = null;
    if (facts) {
      const [reason, wanted, lots, cost, affordable, length, strain, x, y, streets, zones] = facts;
      proposal = {
        reason: reason as GrowthReason,
        wanted,
        lots,
        cost,
        affordable: affordable === 1,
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
    });
  }
  return { key: data.join(), areas };
}
