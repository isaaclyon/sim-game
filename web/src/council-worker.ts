// Worker-side reader of the city council (ADR 0098).

import { readDistricts } from './district-worker';
import type { Sim } from './pkg/sim_wasm';
import type { Council, PolicyState } from './protocol';

function readCouncil(data: Int32Array): Omit<Council, 'districts' | 'districtsVersion'> {
  const [left, decisions, nextDay, termDay, riders, busCost, fares, parked, paying] = data;
  const [workStalls, drivers] = data.subarray(9);
  const taxes = Array.from(data.subarray(11, 14));
  const policies: PolicyState[] = [];
  for (let i = 14; i < data.length; i += 3) {
    const [level, held, unlocked] = data.subarray(i, i + 3);
    policies.push({
      level: level < 0 ? null : level,
      heldUntil: held || null,
      unlocked: unlocked === 1,
    });
  }
  return {
    left,
    decisions,
    nextDay,
    termDay,
    riders,
    busCost,
    fares,
    parked,
    paying,
    workStalls,
    drivers,
    taxes,
    policies,
  };
}

/** The council if it changed since `sent`, with the key to remember it by. `districts` is the sim's
 * list, which walks the town and so is read once for all who want it. */
export function changedCouncil(s: Sim, districts: Float32Array, sent: string | null) {
  const data = s.council();
  const districtsVersion = s.districts_version();
  const key = `${data.join()}/${districts.join()}/${districtsVersion}`;
  if (key === sent) return null;
  const council: Council = {
    ...readCouncil(data),
    districts: readDistricts(s, districts),
    districtsVersion,
  };
  return { key, council };
}
