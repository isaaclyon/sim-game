// Which era unlocks what, for the menu and the tools.
import { Era, GarageKind, PlantKind, RoadClass, Zone } from '../protocol.ts';
import { QuarterKind } from '../protocol-quarter.ts';
import { isDesign } from '../road-designs.ts';
import type { Tool } from './catalog';

/** The era that unlocks a tool (ADR 0059): the town brings main roads, one-way
 * streets, bike and bus lanes, buses, townhouses, dense zones and the quarters made of those. The
 * sim refuses locked tools too; this only lets the menu and tools say so first. */
export function unlockEra(tool: Tool | null): Era {
  if (tool?.kind === 'stop' || tool?.kind === 'railStation' || tool?.kind === 'design')
    return Era.Town;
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
    Zone.HomesMixed,
    Zone.Office,
    Zone.Townhouse,
  ];
  if (tool?.kind === 'zone' && later.includes(tool.zone)) return Era.Town;
  const quarters: QuarterKind[] = [
    QuarterKind.TownhouseRows,
    QuarterKind.ApartmentQuarter,
    QuarterKind.ShoppingCenter,
    QuarterKind.OfficePark,
    QuarterKind.Downtown,
    QuarterKind.TransitVillage,
  ];
  if (tool?.kind === 'quarter' && quarters.includes(tool.quarter)) return Era.Town;
  return Era.Village;
}
