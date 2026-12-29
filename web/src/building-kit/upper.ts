// Street blocks with a continuous window grid. A setback trades the top storey
// for a smaller one, never adding occupied floors to the sim's height.
import * as THREE from 'three';
import { balconies, windows } from './facade.ts';
import type { MeshBuilder } from './mesh.ts';
import {
  type Archetype,
  type Building,
  clipBox,
  frontBox,
  pick,
  trimFor,
  turn,
  turned,
} from './parts.ts';
import { along, convex, edge, obb } from './polygon.ts';
import { flatRoofed, type RoofForm, roofed, roofPlanes } from './roof.ts';
import type { Style } from './style.ts';

type Street = (mb: MeshBuilder, b: Building, style: Style, rand: () => number) => void;
type Face = 'balconies' | 'shelves' | 'frame' | 'plain';

/** The use supplies the ground floor; all upper floors follow its storey height. */
export function blocks(first: number, storey: number, street: Street) {
  const office = storey === 4;
  return (
    name: string,
    form: RoofForm,
    pitch: number,
    face: Face,
    width: number,
    inset = 0,
  ): Archetype => ({
    name,
    draw(mb, b, box, style, rand, glass) {
      const stone = face === 'frame' || face === 'plain';
      const palette = office
        ? stone
          ? style.comHigh.stone
          : style.comHigh.walls
        : stone
          ? style.resHigh.brick
          : style.resHigh.walls;
      const wall = pick(palette, rand());
      const trim = trimFor(wall, style);
      const roof = new THREE.Color(office ? style.comHigh.copper : style.resLow.slate);
      const floors = Math.max(0, Math.floor((b.height - first + 0.01) / storey));
      const inner =
        inset && floors >= 2 && convex(b.ring) && box.W > inset + 2
          ? clipBox(b.ring, box, inset)
          : [];
      const setback = inner.length >= 3;
      const body = setback ? b.height - storey : b.height;
      const ring = setback ? inner : b.ring;
      const rb = frontBox(b, setback ? obb(inner) : box);
      const axis = stone ? turned(rb) : rb;
      const rows = {
        storey,
        w: width,
        gap: office ? 0.55 : 1.1,
        sill: 0.75,
        h: office ? 2.45 : 1.6,
      };
      const frame = office ? null : trim;
      if (setback)
        flatRoofed(mb, b.ring, 0, body, wall, new THREE.Color(style.rooftop), 0.55, trim);
      if (form === 'flat' || !convex(ring))
        flatRoofed(mb, ring, setback ? body : 0, b.height, wall, roof, 0.65, trim);
      else
        roofed(mb, ring, setback ? body : 0, roofPlanes(form, axis, b.height, pitch), wall, roof);
      if (setback)
        windows(mb, inner, () => b.height, { ...rows, first: body, floors: 1 }, glass, frame);
      const count = setback ? floors - 1 : floors;
      windows(mb, b.ring, () => body, { ...rows, first, floors: count }, glass, frame);
      street(mb, b, style, rand);
      const e = edge(b.ring, b.front);
      const rot = turn(e.u);
      if (face === 'balconies') balconies(mb, b.ring, b.front, count, trim, first);
      if (face === 'shelves' && e.L > 2)
        for (let i = 1; i <= count; i++)
          mb.box(
            along(e, e.L / 2, 0.4),
            first + i * storey - 0.23,
            e.L - 0.4,
            0.21,
            0.8,
            rot,
            trim,
          );
      if (face === 'frame' && e.L > 2 && body > first) {
        for (const x of [0.28, e.L - 0.28])
          mb.box(along(e, x, 0.24), first, 0.46, body - first, 0.48, rot, trim);
        mb.box(along(e, e.L / 2, 0.26), body - 0.32, e.L - 0.07, 0.31, 0.52, rot, trim);
      }
    },
  });
}
