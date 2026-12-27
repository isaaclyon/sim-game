// Which era unlocks what, for the menu and the tools.
import { Era, GarageKind, PlantKind, RoadClass, Zone } from '../protocol';
import { isDesign } from '../road-designs';
import type { Tool } from './catalog';

/** The era that unlocks a tool (ADR 0059): the town brings main roads, one-way
 * streets, bike and bus lanes, buses, townhouses and dense zones. The
 * sim refuses locked tools too; this only lets the menu and tools say so first. */
export function unlockEra(tool: Tool | null): Era {
  if (tool?.kind === 'stop' || tool?.kind === 'design') return Era.Town;
  if (tool?.kind === 'garage' && tool.garage === GarageKind.Garage) return Era.Town;
  if (tool?.kind === 'road' && isDesign(tool.roadClass)) return Era.Town;
  if (tool?.kind === 'plant' && tool.plant === PlantKind.Nuclear) return Era.Town;
  const big: RoadClass[] = [
    RoadClass.Main,
    RoadClass.OneWay,
    RoadClass.Pedestrian,
    RoadClass.BikeLanes,
    RoadClass.BusLanes,
  ];
  if (tool?.kind === 'road' && big.includes(tool.roadClass)) return Era.Town;
  const later: Zone[] = [
    Zone.ResidentialHigh,
    Zone.CommercialHigh,
    Zone.IndustrialHigh,
    Zone.Mixed,
    Zone.Office,
    Zone.Townhouse,
  ];
  if (tool?.kind === 'zone' && later.includes(tool.zone)) return Era.Town;
  return Era.Village;
}
