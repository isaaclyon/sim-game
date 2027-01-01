// Designs that belong to a climate join the ordinary ones on cold and on arid maps (ADR 0102).
// Which buildings get one is a hash of the footprint, so the mix keeps its look; a temperate map
// draws exactly what it would without them.
import { Era, Zone } from '../protocol.ts';
import { ALPINE_HOUSES, ALPINE_VILLAGE_HOUSES } from './alpine-houses.ts';
import { ALPINE_FLATS, DESERT_FLATS, LOW_RISE } from './climate-flats.ts';
import { ALPINE_ROWS, DESERT_ROWS } from './climate-rows.ts';
import { ALPINE_SHOPS, DESERT_SHOPS } from './climate-shops.ts';
import { DESERT_HOUSES, DESERT_VILLAGE_HOUSES } from './desert-houses.ts';
import { type Archetype, type Building, type Region, seeded } from './parts.ts';

/** Share of eligible buildings that take a design of their climate. */
export const CLIMATE_SHARE = 0.5;
const SHARE_SEED = 0x636c696d;
/** Rows of townhouses were built a stretch at a time, as `townhouseDesign` has it. */
const STRETCH = 36;

/** Lists per use: `[town, village]` houses, then flats, shops and rows for either era. */
const LISTS: Record<
  Exclude<Region, 'temperate'>,
  { houses: [Archetype[], Archetype[]]; flats: Archetype[]; shops: Archetype[]; rows: Archetype[] }
> = {
  alpine: {
    houses: [ALPINE_HOUSES, ALPINE_VILLAGE_HOUSES],
    flats: ALPINE_FLATS,
    shops: ALPINE_SHOPS,
    rows: ALPINE_ROWS,
  },
  desert: {
    houses: [DESERT_HOUSES, DESERT_VILLAGE_HOUSES],
    flats: DESERT_FLATS,
    shops: DESERT_SHOPS,
    rows: DESERT_ROWS,
  },
};

/** The design of its climate a building is drawn with, or null for an ordinary one. */
export function climateDesign(b: Building): Archetype | null {
  if (!b.region || b.region === 'temperate') return null;
  const lists = LISTS[b.region];
  if (b.zone === Zone.Townhouse) {
    const [x, z] = b.ring[0];
    const run = seeded([[Math.floor(x / STRETCH), Math.floor(z / STRETCH)]], SHARE_SEED);
    if (run() >= CLIMATE_SHARE) return null;
    const own = seeded(b.ring, SHARE_SEED)();
    return lists.rows[Math.floor((own < 0.35 ? own / 0.35 : run()) * lists.rows.length)];
  }
  const list =
    b.zone === Zone.ResidentialLow || b.zone === Zone.Plex
      ? lists.houses[b.era === Era.Village ? 1 : 0]
      : (b.zone === Zone.ResidentialHigh || b.zone === Zone.WalkUp) && b.height <= LOW_RISE
        ? lists.flats
        : b.zone === Zone.CommercialLow
          ? lists.shops
          : null;
  if (!list) return null;
  const r = seeded(b.ring, SHARE_SEED);
  return r() < CLIMATE_SHARE ? list[Math.floor(r() * list.length)] : null;
}
