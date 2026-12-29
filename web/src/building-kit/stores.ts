// Stores: a shopping street of one or two tall floors, wall to wall along the pavement. Every
// design has shop windows across its whole front, a sign board over them and, on two-storey
// stores, large display windows above. Side walls meet the neighbours and stay plain.
import * as THREE from 'three';
import { pane, rooftop, shopfront } from './facade.ts';
import type { MeshBuilder } from './mesh.ts';
import { type Archetype, type Building, frontBox, type Part, pick, turn, turned } from './parts.ts';
import { along, convex, edge } from './polygon.ts';
import { flatRoofed, lowRoof, type RoofForm, roofed } from './roof.ts';
import { skyline } from './skyline.ts';
import type { Style } from './style.ts';
import { cornice, PROUD, plinth } from './trim.ts';

/** Height of a two-storey store, as the sim's `STORE_MAX_HEIGHT`; one storey is 4 m less. */
export const STORE_MAX_HEIGHT = 9;
/** Where the upper floor of a two-storey store starts. */
const UPPER = 5;

interface Front {
  awning: THREE.Color | null;
  stripes?: THREE.Color;
  sign: THREE.Color;
  /** Width of an upper window and the wall between two. */
  bay: [number, number];
}

const white = () => new THREE.Color(0xf4efe4);

/** The street side every store shares. */
function trading(mb: MeshBuilder, b: Building, style: Style, glass: THREE.Color, f: Front) {
  plinth(mb, b.ring, 0.35, new THREE.Color(style.plinth));
  shopfront(mb, b.ring, b.front, f.awning, style, null, f.stripes ?? null);
  const e = edge(b.ring, b.front);
  if (e.L < 3) return;
  const rot = turn(e.u);
  // The board along the front, with a pale name plate lit at night.
  mb.box(along(e, e.L / 2, 0.1), 3.55, e.L - 0.6, 0.85, 0.2, rot, f.sign);
  const plate = Math.min(e.L * 0.45, 7);
  mb.glow.set(0xb08d5a);
  mb.wall(
    along(e, (e.L - plate) / 2, 0.24),
    along(e, (e.L + plate) / 2, 0.24),
    3.72,
    4.23,
    white(),
    e.n,
  );
  mb.glow.set(0x000000);
  if (b.height < STORE_MAX_HEIGHT) return;
  const [w, gap] = f.bay;
  const n = Math.max(1, Math.floor((e.L - 1 + gap) / (w + gap)));
  const wide = Math.min(w, e.L - 1);
  const start = (e.L - (n * wide + (n - 1) * gap)) / 2;
  for (let k = 0; k < n; k++) {
    const s = start + k * (wide + gap);
    pane(mb, along(e, s, PROUD), along(e, s + wide, PROUD), UPPER + 0.5, 8.1, glass, e.n, 1);
  }
}

const roofOf = (style: Style) => new THREE.Color(style.comLow.roof);

/** Plain render with a coloured board and awning. */
const parade: Part = (mb, b, box, style, rand, glass) => {
  const wall = pick(style.comLow.walls, rand());
  flatRoofed(mb, b.ring, 0, b.height, wall, roofOf(style), 0.5, wall.clone().multiplyScalar(0.88));
  const colour = pick(style.awnings, rand());
  trading(mb, b, style, glass, { awning: colour, sign: colour, bay: [2.2, 0.9] });
  rooftop(mb, b.ring, box, b.height, 2, false, rand, new THREE.Color(style.rooftop));
};

/** Brick with a stone cornice and a striped awning. */
const brick: Part = (mb, b, box, style, rand, glass) => {
  const stone = new THREE.Color(style.resHigh.parapet);
  flatRoofed(mb, b.ring, 0, b.height, pick(style.resHigh.brick, rand()), roofOf(style), 0.6, stone);
  cornice(mb, b.ring, b.height, stone);
  const colour = pick(style.awnings, rand());
  trading(mb, b, style, glass, {
    awning: colour,
    stripes: white(),
    sign: colour,
    bay: [1.5, 1.1],
  });
  rooftop(mb, b.ring, box, b.height, 1, false, rand, new THREE.Color(style.rooftop));
};

/** A department store: stone piers between tall windows. */
const piers: Part = (mb, b, box, style, rand, glass) => {
  const wall = pick(style.comHigh.stone, rand());
  const cap = wall.clone().multiplyScalar(0.86);
  flatRoofed(mb, b.ring, 0, b.height, wall, roofOf(style), 0.8, cap);
  cornice(mb, b.ring, b.height, cap);
  trading(mb, b, style, glass, { awning: null, sign: pick(style.awnings, rand()), bay: [2.6, 1] });
  const e = edge(b.ring, b.front);
  const n = Math.max(1, Math.round(e.L / 6));
  for (let k = 0; k <= n; k++) {
    const s = Math.min(Math.max((e.L * k) / n, 0.3), e.L - 0.3);
    mb.box(along(e, s, 0.15), 0, 0.55, b.height, 0.3, turn(e.u), cap);
  }
  rooftop(mb, b.ring, box, b.height, 2, false, rand, new THREE.Color(style.rooftop));
};

/** A tall painted front that hides the roof, with a big lit sign standing on it. */
const billboard: Part = (mb, b, box, style, rand, glass) => {
  const wall = pick(style.comHigh.walls, rand());
  const colour = pick(style.awnings, rand());
  flatRoofed(mb, b.ring, 0, b.height, wall, roofOf(style), 0.4, colour);
  trading(mb, b, style, glass, { awning: null, sign: colour, bay: [3.4, 0.5] });
  const e = edge(b.ring, b.front);
  const w = Math.min(e.L * 0.6, 9);
  const rot = turn(e.u);
  mb.box(along(e, e.L / 2, -0.3), b.height, w, 2.4, 0.4, rot, colour);
  mb.glow.set(0xb08d5a);
  mb.wall(
    along(e, (e.L - w) / 2 + 0.6, -0.05),
    along(e, (e.L + w) / 2 - 0.6, -0.05),
    b.height + 0.7,
    b.height + 1.7,
    white(),
    e.n,
  );
  mb.glow.set(0x000000);
  rooftop(mb, b.ring, box, b.height, 2, false, rand, new THREE.Color(style.rooftop));
};

/** Pale walls under one long flat canopy, and a sign fin that stands over the pavement. */
const fin: Part = (mb, b, box, style, rand, glass) => {
  const wall = pick(style.comLow.walls, rand()).lerp(new THREE.Color(0xffffff), 0.4);
  const colour = pick(style.awnings, rand());
  flatRoofed(mb, b.ring, 0, b.height, wall, roofOf(style), 0.4, wall.clone().multiplyScalar(0.9));
  trading(mb, b, style, glass, { awning: null, sign: colour, bay: [4.2, 0.6] });
  const e = edge(b.ring, b.front);
  const rot = turn(e.u);
  mb.box(along(e, e.L / 2, 0.85), 3.2, e.L - 0.4, 0.2, 1.7, rot, pick([style.comLow.canopy], 0));
  mb.glow.set(0x8a6d48);
  mb.box(along(e, Math.min(1, e.L / 4), 0.6), 4.6, 0.3, b.height - 3.6, 1.2, rot, colour);
  mb.glow.set(0x000000);
  rooftop(mb, b.ring, box, b.height, 2, false, rand, new THREE.Color(style.rooftop));
};

function emporium(
  name: string,
  form: RoofForm,
  pitch: number,
  bay: Front['bay'],
  profile?: number[],
): Archetype {
  return {
    name,
    draw(mb, b, box, style, rand, glass) {
      const wall = pick(style.comHigh.stone, rand());
      const roof = new THREE.Color(style.comHigh.copper);
      const sign = pick(style.awnings, rand());
      if (form === 'flat' || !convex(b.ring))
        flatRoofed(mb, b.ring, 0, b.height, wall, roof, 0.4, wall);
      else
        roofed(
          mb,
          b.ring,
          0,
          lowRoof(form, turned(frontBox(b, box)), b.height, pitch, 4.5),
          wall,
          roof,
        );
      trading(mb, b, style, glass, {
        awning: bay[0] < 3 ? sign : null,
        stripes: white(),
        sign,
        bay,
      });
      if (profile) skyline(mb, b, profile, sign, white());
    },
  };
}

export const STORES: Archetype[] = [
  emporium('exchange', 'hip', 18, [2.6, 1]),
  emporium('food-hall', 'barrel', 0, [3, 0.6]),
  emporium('market-hall', 'gable', 24, [2, 0.6]),
  emporium('gallery', 'shed', 10, [3.2, 0.5]),
  emporium('grand', 'mansard', 8, [1.6, 1]),
  emporium('warehouse', 'gambrel', 12, [2.4, 1]),
  emporium('cinema', 'flat', 0, [4, 1], [0.8, 1.8, 3.2, 1.8, 0.8]),
  emporium('bookshop', 'flat', 0, [1.5, 0.8], [2, 0.6, 2, 0.6, 2]),
  emporium('showroom', 'flat', 0, [4, 0.4], [3.5, 1.4, 0.7, 0.7]),
  emporium('theatre', 'flat', 0, [2.8, 0.8], [2.8, 0.8, 1.6, 0.8, 2.8]),
  { name: 'parade', draw: parade },
  { name: 'brick', draw: brick },
  { name: 'piers', draw: piers },
  { name: 'billboard', draw: billboard },
  { name: 'fin', draw: fin },
];
