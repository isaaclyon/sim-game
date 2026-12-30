// Townhouses for cold and for arid maps (ADR 0102). The stoop, windows and party walls are those
// of every row; what ends the front above them differs.
import * as THREE from 'three';
import { beamEnds, slab } from './details.ts';
import type { MeshBuilder } from './mesh.ts';
import { type Archetype, type Building, frontBox, pick, seeded, turn, turned } from './parts.ts';
import { along, convex, edge, obb } from './polygon.ts';
import { roofed, roofPlanes } from './roof.ts';
import type { Style } from './style.ts';
import { house, type Look, PARAPET } from './townhouses.ts';

type Finish = (mb: MeshBuilder, b: Building, style: Style, wall: THREE.Color) => void;

const FRONT_SEED = 0x66726f6e;

/** A house whose palette comes from the climate, with its own top over the shared front. */
function row(
  name: string,
  look: (style: Style) => { walls: number[]; trim: number; rear: number[]; bay?: number },
  finish: Finish,
): Archetype {
  return {
    name,
    draw(mb, b, box, style, rand, glass) {
      const { walls, trim, rear, bay } = look(style);
      const wall = walls[Math.floor(seeded(b.ring, FRONT_SEED)() * walls.length)];
      const own: Look = { walls: () => [wall], trim: () => trim, cornice: null, rear, bay };
      house(own)(mb, b, box, style, rand, glass);
      finish(mb, b, style, new THREE.Color(wall));
    },
  };
}

/** A steep gable to the street, flush with the neighbours on both sides. */
const gable =
  (form: 'gable' | 'jerkinhead'): Finish =>
  (mb, b, style, wall) => {
    const a = style.alpine;
    const e = edge(b.ring, b.front);
    const rb = turned(frontBox(b, obb(b.ring)));
    const y = b.height + PARAPET;
    if (!convex(b.ring) || e.L < 3) return;
    const pitch = Math.min(52, (Math.atan(4.4 / rb.W) * 180) / Math.PI);
    const planes = roofPlanes(form, rb, y, pitch);
    const r = seeded(b.ring, FRONT_SEED);
    r();
    const top = roofed(mb, b.ring, y, planes, wall, pick(a.roofs, r()));
    // Boards up both slopes and a loft window, inside the party lines.
    const beam = new THREE.Color(a.beam);
    const m = e.L / 2;
    if (mb.far || top(along(e, m)) < y + 1.8) return;
    slab(mb, e, [0.05, e.L - 0.05], [0, 0.28], [y - 0.2, y], beam);
    mb.box(
      along(e, m, 0.05),
      y + 0.5,
      0.95,
      1.15,
      0.06,
      turn(e.u),
      new THREE.Color(style.trim.light),
    );
    mb.box(along(e, m, 0.09), y + 0.6, 0.7, 0.95, 0.06, turn(e.u), new THREE.Color(style.glass));
  };

/** Earth or limewash under a stepped parapet, with beam ends and a shaded top floor. */
const parapet =
  (steps: number[]): Finish =>
  (mb, b, style, wall) => {
    const e = edge(b.ring, b.front);
    if (e.L < 3) return;
    const w = (e.L - 0.1) / steps.length;
    for (const [k, h] of steps.entries())
      if (h)
        mb.box(
          along(e, 0.05 + (k + 0.5) * w, -0.2),
          b.height + PARAPET,
          w,
          h,
          0.42,
          turn(e.u),
          wall,
        );
    beamEnds(mb, b.ring, b.height - 0.35, new THREE.Color(style.desert.beam), b.front, true);
  };

const alpine = (bay?: number) => (s: Style) => ({
  walls: s.alpine.painted,
  trim: s.trim.light,
  rear: s.alpine.render,
  bay,
});
const earth = (bay?: number) => (s: Style) => ({
  walls: s.desert.adobe,
  trim: s.desert.stucco[0],
  rear: s.desert.adobe,
  bay,
});
const lime = (bay?: number) => (s: Style) => ({
  walls: s.desert.stucco,
  trim: s.desert.beam,
  rear: s.desert.stucco,
  bay,
});

export const ALPINE_ROWS: Archetype[] = [
  row('painted-gable', alpine(), gable('gable')),
  row('painted-bay', alpine(2), gable('gable')),
  row('clipped-gable', alpine(), gable('jerkinhead')),
];
export const DESERT_ROWS: Archetype[] = [
  row('earth-row', earth(), parapet([0, 0.5, 1, 0.5, 0])),
  row('medina', lime(2), parapet([0.55, 0, 0.55, 0, 0.55])),
  row('medina-plain', lime(), parapet([0.7, 0.35, 0, 0.35, 0.7])),
];
