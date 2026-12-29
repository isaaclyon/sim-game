import { type Building, ParkKind, type Prices } from '../protocol.ts';
import type { Card } from './cards';
import type { Item } from './catalog';

function park(id: string, label: string, park: ParkKind, good: string, cost: string): Item {
  const tool = { kind: 'park', park } as const;
  return {
    id,
    label,
    group: 'Parks',
    tool,
    picture: tool,
    tip: `Raises land value and lifts spirits within walking reach.\n+ ${good}\n− ${cost}`,
  };
}
export const PARK_ITEMS = [
  park(
    'pocket-park',
    'Pocket park',
    ParkKind.Pocket,
    'Fits a narrow gap beside the road',
    'Only helps land close by',
  ),
  park(
    'park',
    'Park',
    ParkKind.Park,
    'Trees and paths benefit the widest area',
    'Needs a broad stretch of road',
  ),
  park(
    'plaza',
    'Plaza',
    ParkKind.Plaza,
    'A paved meeting place for a busy shopping street',
    'Less shade and quiet than a park',
  ),
  park(
    'playground',
    'Playground',
    ParkKind.Playground,
    'An extra lift for children nearby',
    'Takes more room than a pocket park',
  ),
  {
    id: 'beach',
    label: 'Beach',
    group: 'Parks',
    tool: { kind: 'park', park: ParkKind.Beach },
    picture: { kind: 'park', park: ParkKind.Beach },
    tip: 'Sand and parasols by the sea, with a road close behind.\n+ On warm days people come from all over town\n− Nearly empty on cool days',
  } satisfies Item,
];
export function parkCard(
  {
    park: k = ParkKind.Pocket,
    visitors: here = 0,
    warm,
  }: Pick<Building, 'park' | 'visitors' | 'warm'>,
  prices: Prices,
): Card {
  const { upkeep, open, close, visitors } = prices.parks[k];
  return {
    title: PARK_ITEMS[k].label,
    sub: 'Public space',
    alert: null,
    trip: null,
    people: [],
    more: 0,
    land: null,
    budget: null,
    facts: [
      ...(warm === undefined
        ? []
        : [
            ['Today', warm ? 'Warm, a day for the beach' : 'Too cool for most'] as [string, string],
          ]),
      ['Hours', `${open}:00 – ${close}:00`],
      ['Here now', `${here} of ${visitors} people`],
      ['Upkeep', `$${upkeep} an hour`],
      ['Nearby land', 'More valuable, quieter'],
      [
        'A short walk',
        k === ParkKind.Playground ? 'Happier, especially children' : 'Happier residents',
      ],
    ],
  };
}
