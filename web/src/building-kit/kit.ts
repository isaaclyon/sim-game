// The building grammar: every building is a sim footprint, height, use and front edge.
// Each use has several designs; a hash of the footprint picks one, never sim randomness, so a
// building keeps its look and the sim stays deterministic (ADR 0027). The designs live in one
// file per use: houses, flats, shops, stores, offices, townhouses, industry (workshops) and factories. Village
// buildings draw from their own cottage, shop and workshop lists (ADR 0059), and cold and arid
// maps mix in designs of their own (`climate.ts`, ADR 0102).
import * as THREE from 'three';
import { Era, Zone } from '../protocol.ts';
import { climateDesign } from './climate.ts';
import { FACTORIES } from './factories.ts';
import { FLATS } from './flats.ts';
import { HOUSES, VILLAGE_HOUSES } from './houses.ts';
import {
  barn,
  classic,
  hasStack,
  type Smokestack,
  VILLAGE_WORKSHOPS,
  WORKSHOPS,
  type Works,
} from './industry.ts';
import { LIGHT_SEED, lightSchedule } from './lights.ts';
import type { MeshBuilder } from './mesh.ts';
import { MIXED } from './mixed.ts';
import { OFFICES, STORE_TOWERS } from './offices.ts';
import { type Archetype, type Building, seeded } from './parts.ts';
import { obb } from './polygon.ts';
import { SHOPS, VILLAGE_SHOPS } from './shops.ts';
import { STORE_MAX_HEIGHT, STORES } from './stores.ts';
import type { Style } from './style.ts';
import { townhouseDesign } from './townhouses.ts';

export { houseDoorAt } from './houses.ts';
export type { Smokestack } from './industry.ts';
export { type Building, seeded } from './parts.ts';

// The classic shed takes one of four roof forms from the sim's roof choice. Listing it four
// times makes each of its forms as common as each newer design.
const CLASSIC = [classic, classic, classic, classic];

/** Designs per `Zone` value, 1 to 6. */
const DESIGNS: Archetype[][] = [
  HOUSES,
  FLATS,
  SHOPS,
  STORES,
  [...CLASSIC, ...WORKSHOPS],
  [...CLASSIC, ...FACTORIES],
];
/** Village designs per `Zone` value. A village builds no dense zones; any it has use the town's. */
const VILLAGE_DESIGNS: Archetype[][] = [
  VILLAGE_HOUSES,
  FLATS,
  VILLAGE_SHOPS,
  STORES,
  VILLAGE_WORKSHOPS,
  DESIGNS[5],
];
const DESIGN_SEED = 0x64657369;

function design(b: Building): Archetype {
  if (b.zone === Zone.IndustrialLow && b.roof === 4) return barn;
  const local = climateDesign(b);
  if (local) return local;
  if (b.zone === Zone.Townhouse) return townhouseDesign(b);
  const lists = b.era === Era.Village ? VILLAGE_DESIGNS : DESIGNS;
  const use = b.zone === Zone.Plex ? 1 : b.zone === Zone.WalkUp ? 2 : Math.round(b.zone);
  const list =
    b.zone === Zone.Mixed
      ? MIXED
      : b.zone === Zone.Office
        ? OFFICES
        : // Stores were towers before offices had a zone, and old cities still have some (ADR 0075).
          b.zone === Zone.CommercialHigh && b.height > STORE_MAX_HEIGHT
          ? STORE_TOWERS
          : lists[Math.min(Math.max(use, 1), 6) - 1];
  return list[Math.floor(seeded(b.ring, DESIGN_SEED)() * list.length)];
}

/** The name of the design a building is drawn with, for tests and debugging. */
export function archetype(b: Building): string {
  return design(b).name;
}

export function building(mb: MeshBuilder, b: Building, style: Style) {
  mb.lightSchedule = lightSchedule(b.zone, seeded(b.ring, LIGHT_SEED));
  design(b).draw(mb, b, obb(b.ring), style, seeded(b.ring), new THREE.Color(style.glass));
  mb.lightSchedule = [0, 0];
}

/** Workshops and factories, the only uses with chimneys. */
export const isIndustry = (zone: number) =>
  zone === Zone.IndustrialLow || zone === Zone.IndustrialHigh;

/**
 * The chimney an industrial building draws, if any: the sim's roof choice 3 gives one. Shared
 * with the smoke layer so puffs leave the drawn stack.
 */
export function smokestack(b: Building): Smokestack | null {
  if (!isIndustry(b.zone) || !hasStack(b)) return null;
  return (design(b) as Works).stack(b, obb(b.ring));
}
