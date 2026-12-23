// The player's own designs on the road board (ADR 0084).
import { listedDesigns } from '../road-designs';
import type { Item } from './catalog';

/** The group on the road board for the player's own designs (ADR 0084). */
export const OWN_ROADS = 'My roads';
export const DESIGN_ROAD: Item = {
  id: 'design-road',
  group: OWN_ROADS,
  label: 'Design a road',
  tip: 'Put lanes, bus and bike lanes, trees and medians side by side as you like.',
  picture: { kind: 'icon', name: 'design' },
  tool: { kind: 'design' },
};
/** What that group holds: the city's designs, then the way to make one. */
export const ownRoads = (): Item[] => [
  ...listedDesigns().map(
    ([roadClass, { name }]): Item => ({
      id: `own-road-${roadClass}`,
      group: OWN_ROADS,
      label: name,
      tip: 'Your design. Change it with “Design a road”.',
      picture: { kind: 'road', roadClass },
      tool: { kind: 'road', roadClass },
    }),
  ),
  DESIGN_ROAD,
];
