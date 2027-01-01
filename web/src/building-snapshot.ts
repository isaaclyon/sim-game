// Hands one buildings message to the layers that draw them: sites, buildings, gardens and smoke.
import { study } from './building-kit/condition.ts';
import type { BuildingLayer } from './building-kit/layer.ts';
import type { LotLayer } from './lot-scenery/layer.ts';
import type { BuildingMessage } from './protocol.ts';
import type { SmokeLayer } from './smoke-layer.ts';

/** `grown` is false for a city just opened; `now` in seconds eases what changed, null shows it at once. */
export function showBuildings(
  on: { buildings: BuildingLayer; lotScenery: LotLayer; smoke: SmokeLayer },
  message: BuildingMessage,
  grown: boolean,
  now: number | null,
) {
  const { sites, layout } = on.buildings;
  if (message.paintOnly) {
    const looks = study(layout, sites.finished(message.looks));
    on.buildings.setLooks(looks, now);
    on.lotScenery.setLooks(looks, now !== null);
    return;
  }
  const open = sites.split(message, grown);
  const { data, ids, stalls } = open;
  const looks = study(open, open.looks);
  on.buildings.update(data, ids, now, looks);
  on.smoke.update(data, ids, now);
  on.lotScenery.setBuildings(data, looks, now !== null, ids, stalls);
}
