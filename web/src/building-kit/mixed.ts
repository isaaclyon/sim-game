// Flats over shops (ADR 0067): a glazed 4 m shop storey along the street with 3 m floors of
// flats above, and a door to the flats beside the shop window. Party walls stay plain.

import * as THREE from 'three';
import { balconies, door, pane, rooftop, shopfront, windows } from './facade.ts';
import type { MeshBuilder } from './mesh.ts';
import { type Archetype, type Building, clipBox, type Part, pick, trimFor, turn } from './parts.ts';
import { along, convex, edge } from './polygon.ts';
import { flatRoofed, roofed, roofPlanes } from './roof.ts';
import type { Style } from './style.ts';
import { band, cornice, PROUD, plinth } from './trim.ts';
import { blocks } from './upper.ts';

/** Height of the shops, as the sim's `SHOP_STOREY`. */
const SHOP = 4;
const STOREY = 3;
const flats = (top: number) => ({
  storey: STOREY,
  first: SHOP,
  floors: Math.max(0, Math.floor((top - SHOP) / STOREY + 0.01)),
});

/** Metres along a front of length `L` to the flats' own door; null when there is no room. */
export const flatsDoorAt = (L: number) => (L >= 7 ? L - 1.7 : null);

/** The street level: shop windows under an awning, a sign board, and the flats' own door. */
function shops(mb: MeshBuilder, b: Building, style: Style, rand: () => number, striped = false) {
  const e = edge(b.ring, b.front);
  const stone = new THREE.Color(style.plinth);
  plinth(mb, b.ring, 0.35, stone);
  const awning = pick(style.awnings, rand());
  const stripes = striped ? new THREE.Color(0xf2ece0) : null;
  const entrance = flatsDoorAt(e.L);
  shopfront(mb, b.ring, b.front, awning, style, entrance, stripes);
  if (entrance !== null)
    door(mb, b.ring, b.front, entrance, awning.clone().multiplyScalar(0.7), stone, stone);
  mb.box(along(e, e.L / 2, 0.06), 3.5, e.L - 0.8, 0.42, 0.12, turn(e.u), awning);
}

/** Brick over the shops, with a stone course at every floor and a deep cornice. */
const terrace: Part = (mb, b, box, style, rand, glass) => {
  const s = style.resHigh;
  const wall = pick(s.brick, rand());
  const stone = new THREE.Color(s.parapet);
  flatRoofed(mb, b.ring, 0, b.height, wall, new THREE.Color(s.roof), 0.9, stone);
  shops(mb, b, style, rand);
  for (let y = SHOP; y < b.height - 1; y += STOREY)
    band(mb, b.ring, y - 0.05, y + 0.12, 0.06, stone);
  cornice(mb, b.ring, b.height, stone);
  windows(
    mb,
    b.ring,
    () => b.height,
    { ...flats(b.height), sill: 0.8, h: 1.7, w: 1, gap: 1.3 },
    glass,
    stone,
  );
  rooftop(mb, b.ring, box, b.height, 1, true, rand, stone);
};

/** Pale render with balconies over the street and striped awnings. */
const render: Part = (mb, b, box, style, rand, glass) => {
  const s = style.resHigh;
  const wall = pick(style.comLow.walls, rand());
  const cap = new THREE.Color(s.parapet);
  flatRoofed(mb, b.ring, 0, b.height, wall, new THREE.Color(s.roof), 0.7, cap);
  shops(mb, b, style, rand, true);
  const rows = { ...flats(b.height), sill: 0.7, h: 1.6, w: 1.4, gap: 1.3 };
  windows(mb, b.ring, () => b.height, rows, glass, trimFor(wall, style));
  balconies(mb, b.ring, b.front, rows.floors, cap, SHOP);
  rooftop(mb, b.ring, box, b.height, 1, true, rand, cap);
};

/** A slate mansard with dormers, over plain walls. */
const mansard: Part = (mb, b, box, style, rand, glass) => {
  if (!convex(b.ring)) return terrace(mb, b, box, style, rand, glass);
  const wall = pick(style.resHigh.walls, rand());
  const cap = new THREE.Color(style.resHigh.parapet);
  const slate = new THREE.Color(style.resLow.slate);
  const top = roofed(mb, b.ring, 0, roofPlanes('mansard', box, b.height, 14), wall, slate);
  shops(mb, b, style, rand);
  cornice(mb, b.ring, b.height, cap);
  const rows = { ...flats(b.height), h: 1.7, w: 1.1, gap: 1.5 };
  windows(mb, b.ring, top, rows, glass, trimFor(wall, style));
  const e = edge(b.ring, b.front);
  const n = Math.floor((e.L - 2) / 3.2);
  const start = (e.L - (n - 1) * 3.2) / 2;
  for (let k = 0; k < n; k++) {
    const s = start + k * 3.2;
    mb.box(along(e, s, -0.75), b.height, 1.3, 2, 1.3, turn(e.u), wall);
    const [p, q] = [along(e, s - 0.4, -0.1 + PROUD), along(e, s + 0.4, -0.1 + PROUD)];
    pane(mb, p, q, b.height + 0.4, b.height + 1.6, glass, e.n, rows.floors);
  }
};

/** Bay windows stand out over the shop windows. */
const bays: Part = (mb, b, box, style, rand, glass) => {
  const s = style.resHigh;
  const wall = pick([...s.walls, ...s.brick], rand());
  const cap = new THREE.Color(s.parapet);
  flatRoofed(mb, b.ring, 0, b.height, wall, new THREE.Color(s.roof), 0.7, cap);
  shops(mb, b, style, rand);
  const rows = { ...flats(b.height), h: 1.5, w: 1.2, gap: 1.4 };
  windows(mb, b.ring, () => b.height, rows, glass, trimFor(wall, style));
  const e = edge(b.ring, b.front);
  const bay = wall.clone().lerp(new THREE.Color(0xffffff), 0.35);
  for (let at = 1.4; at + 2.8 <= e.L - 0.8; at += 5) {
    mb.box(along(e, at + 1.4, 0.45), SHOP + 0.1, 2.8, b.height - SHOP - 0.5, 0.9, turn(e.u), bay);
    for (let f = 0; f < rows.floors; f++) {
      const [p, q] = [along(e, at + 0.45, 0.9 + PROUD), along(e, at + 2.35, 0.9 + PROUD)];
      pane(mb, p, q, SHOP + STOREY * f + 0.8, SHOP + STOREY * f + 2.3, glass, e.n, f);
    }
  }
  rooftop(mb, b.ring, box, b.height, 1, true, rand, cap);
};

/** The top floor steps back behind a roof garden. */
const garden: Part = (mb, b, box, style, rand, glass) => {
  const inner = convex(b.ring) && box.W > 6 ? clipBox(b.ring, box, 2.2) : [];
  if (inner.length < 3) return render(mb, b, box, style, rand, glass);
  const s = style.resHigh;
  const wall = pick(s.walls, rand());
  const cap = new THREE.Color(s.parapet);
  const body = b.height - STOREY;
  flatRoofed(mb, b.ring, 0, body, wall, new THREE.Color(s.garden), 1, cap);
  shops(mb, b, style, rand, true);
  const rows = { ...flats(body), sill: 0.6, h: 1.8, w: 1.6, gap: 1.1 };
  windows(mb, b.ring, () => body, rows, glass, trimFor(wall, style));
  const light = wall.clone().lerp(new THREE.Color(0xffffff), 0.45);
  flatRoofed(mb, inner, body, b.height, light, new THREE.Color(s.roof), 0.4, cap);
  const attic = { storey: STOREY, first: body, floors: 1, sill: 0.3, h: 2, w: 2.2, gap: 0.8 };
  windows(mb, inner, () => b.height, attic, glass, null);
};

const highStreet = blocks(SHOP, STOREY, shops);

export const MIXED: Archetype[] = [
  highStreet('corner-house', 'hip', 24, 'frame', 1.5),
  highStreet('avenue', 'flat', 0, 'shelves', 2.1, 2),
  highStreet('merchants', 'gable', 28, 'plain', 1.1),
  highStreet('shophouse', 'saltbox', 36, 'balconies', 1.5),
  highStreet('arcade', 'barrel', 0, 'shelves', 1.7),
  highStreet('boarding-house', 'jerkinhead', 31, 'balconies', 1.2, 1.5),
  highStreet('mews', 'shed', 12, 'frame', 1.6, 2.4),
  highStreet('esplanade', 'mansard', 9, 'shelves', 1.1, 1.8),
  highStreet('quarter', 'hip', 18, 'balconies', 1.9, 2.8),
  highStreet('guildhall', 'gable', 18, 'frame', 1.9, 1.6),
  { name: 'terrace', draw: terrace },
  { name: 'render', draw: render },
  { name: 'mansard', draw: mansard },
  { name: 'bays', draw: bays },
  { name: 'garden', draw: garden },
];
