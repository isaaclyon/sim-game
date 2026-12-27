import { GarageKind } from '../protocol';
import type { Item } from './catalog';

export const PARKING_ITEMS: Item[] = [
  {
    id: 'parking-lot',
    group: 'Parking',
    label: 'Parking lot',
    tip: 'Surface parking lot (36 stalls, $800).\n+ Cheap off-street parking from the village era\n− Takes land beside the road',
    picture: { kind: 'icon', name: 'roads' },
    tool: { kind: 'garage', garage: GarageKind.SurfaceLot },
  },
  {
    id: 'parking-garage',
    group: 'Parking',
    label: 'Parking garage',
    tip: 'Multi-storey parking deck (180 stalls, $6,000).\n+ High capacity in a compact footprint\n− Costs upkeep every hour',
    picture: { kind: 'icon', name: 'roads' },
    tool: { kind: 'garage', garage: GarageKind.Garage },
  },
];
