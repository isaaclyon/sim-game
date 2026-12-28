// Worker-side reader of the city council (ADR 0098).
import type { Sim } from './pkg/sim_wasm';
import type { Council, PolicyState } from './protocol';

export function readCouncil(data: Int32Array): Council {
  const [left, decisions, nextDay, termDay, riders, busCost, fares, parked, paying] = data;
  const [workStalls, drivers] = data.subarray(9);
  const policies: PolicyState[] = [];
  for (let i = 11; i < data.length; i += 3) {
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
    policies,
  };
}

/** The council if it changed since `sent`, with the key to remember it by. */
export function changedCouncil(s: Sim, sent: string | null) {
  const data = s.council();
  const key = data.join();
  return key === sent ? null : { key, council: readCouncil(data) };
}
