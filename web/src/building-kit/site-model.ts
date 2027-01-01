// What a building site looks like while work goes on (ADR 0117): bare ground and a digger, a slab, a
// frame that climbs a floor at a time, walls that follow it inside scaffolding, then the finished colours.
import * as THREE from 'three';
import { Zone } from '../protocol.ts';
import { buildBuildingGeometry } from './index.ts';
import type { MeshBuilder, V3 } from './mesh.ts';
import type { Region } from './parts.ts';
import { along, type Box, edge, obb, type Pt } from './polygon.ts';
import { scaffold } from './scaffold.ts';
import { openCorner, openSpans, type Span } from './site-room.ts';
import { footing, standOnLand } from './stand.ts';
import type { Style } from './style.ts';

const color = (hex: number) => new THREE.Color(hex);
const DIRT = color(0x9a7b58);
const MOUND = color(0x86684a);
const CONCRETE = color(0xbdb9b0);
const CORE = color(0xa9a59c);
const TIMBER = color(0xd8b078);
const STEEL = color(0xb5563c);
const FENCE = color(0xe5802e);
const HOARDING = color(0x4f8f8b);
const YELLOW = color(0xe8b423);
const DARK = color(0x3c3f42);
const INSIDE = color(0xcfc6b6);
/** Fresh render and board, before the paint, on the bytes' sRGB scale. */
const FRESH = [0.9, 0.86, 0.8];
/** Metres the worked ground and its fence reach past the walls. */
const YARD = 1.6;
/** From this height a building gets a tower crane and a closed hoarding. */
const TALL = 12;

type Frame = 'timber' | 'concrete' | 'steel';

export interface SitePlan {
  ring: Pt[];
  /** The stretches of each edge with room in front of them. */
  open: Span[][];
  box: Box;
  height: number;
  front: number;
  /** The floor it will stand on and the lowest ground under it. */
  base: number;
  low: number;
  /** Heights of its floors above `base`, the last one its roof. */
  levels: number[];
  frame: Frame;
  /** The finished building, standing on its land. */
  shell: THREE.BufferGeometry;
  /** Its highest point above `base`. */
  top: number;
  /** Steps its look changes in from start to end. */
  steps: number;
}

const span = (p: number, from: number, to: number) =>
  Math.min(Math.max((p - from) / (to - from), 0), 1);

function floorHeights(zone: number, height: number): number[] {
  if (zone === Zone.IndustrialLow || zone === Zone.IndustrialHigh) return [0, height];
  const storey = ([Zone.CommercialLow, Zone.CommercialHigh, Zone.Office] as number[]).includes(zone)
    ? 4
    : 3;
  const levels = [0];
  let y = zone === Zone.Mixed ? 4 : storey;
  for (; y < height - 1; y += storey) levels.push(y);
  levels.push(height);
  return levels;
}

/** Everything that stays the same while the building of one snapshot record goes up. */
export function planSite(record: Float32Array, style?: Style, region?: Region): SitePlan {
  const [zone, height, , front, , n] = record;
  const ring: Pt[] = [];
  for (let i = 0; i < n; i++) ring.push([record[6 + 2 * i], record[7 + 2 * i]]);
  const [base, low] = footing(record);
  const shell = standOnLand(
    buildBuildingGeometry(record, style, { compact: true, region }),
    record,
  );
  shell.computeBoundingBox();
  const levels = floorHeights(zone, height);
  const steel = zone === Zone.IndustrialLow || zone === Zone.IndustrialHigh;
  return {
    ring,
    open: openSpans(ring, []),
    box: obb(ring),
    height,
    front,
    base,
    low,
    levels,
    frame: steel ? 'steel' : height < 10 ? 'timber' : 'concrete',
    shell,
    top: Math.max(shell.boundingBox?.max.y ?? 0, base + height) - base,
    steps: 24 + 4 * levels.length,
  };
}

/** Where its tower crane stands, if it has one: behind the building. */
export function craneSpot(plan: SitePlan): Pt | null {
  if (plan.height < TALL) return null;
  const front = edge(plan.ring, plan.front).n;
  let best = -1;
  let least = Infinity;
  plan.ring.forEach((_, i) => {
    const e = edge(plan.ring, i);
    const towards = e.n[0] * front[0] + e.n[1] * front[1] - e.L / 200;
    const free = plan.open[i].some(([from, to]) => from < e.L / 2 - 1.5 && to > e.L / 2 + 1.5);
    if (free && e.L > 5 && towards < least) [best, least] = [i, towards];
  });
  if (best < 0) return null;
  const e = edge(plan.ring, best);
  return along(e, e.L / 2, 2.6);
}

const turn = (u: Pt) => Math.atan2(-u[1], u[0]);

function ground(mb: MeshBuilder, plan: SitePlan, p: number) {
  const { ring, open, base, low, height, front } = plan;
  const y = base + 0.07;
  mb.prism(ring, low - 0.4, y, DIRT, true);
  for (let i = 0; i < ring.length; i++) {
    const e = edge(ring, i);
    const rot = turn(e.u);
    for (const [start, end] of open[i]) {
      const before = start === 0 && openCorner(ring, open, (i + ring.length - 1) % ring.length);
      const f = start - (before ? YARD : 0);
      const t = end + (end === e.L && openCorner(ring, open, i) ? YARD : 0);
      const yard = [along(e, t), along(e, f), along(e, f, YARD), along(e, t, YARD)];
      mb.prism(yard, low - 0.4, y, DIRT, true);
      if (p > 0.93) continue;
      // The way in is left open.
      const gate = i === front ? Math.min(4, (end - start) / 2) / 2 : 0;
      const mid = (start + end) / 2;
      const parts: Span[] = gate
        ? [
            [f, mid - gate],
            [mid + gate, t],
          ]
        : [[f, t]];
      for (const [from, to] of parts) {
        if (height >= TALL) {
          mb.box(along(e, (from + to) / 2, YARD), y, to - from, 1.9, 0.08, rot, HOARDING);
          continue;
        }
        const posts = Math.max(1, Math.round((to - from) / 2.5));
        for (let k = 0; k <= posts; k++)
          mb.box(along(e, from + ((to - from) * k) / posts, YARD), y, 0.1, 1.1, 0.1, rot, DARK);
        mb.box(along(e, (from + to) / 2, YARD), y + 0.45, to - from, 0.5, 0.04, rot, FENCE);
      }
    }
  }
}

/** A digger and what it has dug out. */
function digging(mb: MeshBuilder, { box, base }: SitePlan, p: number) {
  const rot = turn(box.u) + 0.4;
  const at = (a: number, b: number): Pt => [
    box.c[0] + box.u[0] * a + box.v[0] * b,
    box.c[1] + box.u[1] * a + box.v[1] * b,
  ];
  const y = base + 0.07;
  const heap = 1 + 1.4 * span(p, 0, 0.08);
  mb.cylinder(at(-box.L * 0.55, 0), y, heap * 1.5, heap, 7, MOUND, 0);
  const [cs, sn] = [Math.cos(rot), Math.sin(rot)];
  const c = at(box.L * 0.25, 0);
  const on = (x: number, z: number): Pt => [c[0] + x * cs + z * sn, c[1] - x * sn + z * cs];
  for (const side of [-0.9, 0.9]) mb.box(on(0, side), y, 3.2, 0.7, 0.5, rot, DARK);
  mb.box(on(0.2, 0), y + 0.7, 2.6, 1, 2, rot, YELLOW);
  mb.box(on(-0.4, 0.4), y + 1.7, 1.2, 1.1, 1, rot, DARK);
  const arm = (x0: number, y0: number, x1: number, y1: number, w: number) => {
    const v = (x: number, h: number, z: number): V3 => {
      const q = on(x, z);
      return [q[0], y + h, q[1]];
    };
    for (const z of [-0.2, 0.2])
      mb.quad(v(x0, y0, z), v(x1, y1, z), v(x1, y1 + w, z), v(x0, y0 + w, z), YELLOW, [
        sn * z,
        0,
        cs * z,
      ]);
    mb.quad(
      v(x0, y0 + w, -0.2),
      v(x1, y1 + w, -0.2),
      v(x1, y1 + w, 0.2),
      v(x0, y0 + w, 0.2),
      YELLOW,
      [0, 1, 0],
    );
  };
  arm(-1, 1.4, -3, 3.2, 0.45);
  arm(-3, 3.2, -4.2, 0.6, 0.4);
  mb.box(on(-4.1, 0), y + 0.2, 0.8, 0.7, 1, rot, DARK);
}

/** Posts round the walls of one storey and the floor or beams over it. */
function storey(mb: MeshBuilder, plan: SitePlan, k: number, decked: boolean) {
  const { ring, base, levels, frame } = plan;
  const [y0, y1] = [base + levels[k], base + levels[k + 1]];
  const [every, wide, col] = {
    timber: [1.3, 0.14, TIMBER],
    concrete: [5, 0.45, CONCRETE],
    steel: [5.5, 0.3, STEEL],
  }[frame] as [number, number, THREE.Color];
  for (let i = 0; i < ring.length; i++) {
    const e = edge(ring, i);
    const posts = Math.max(1, Math.round(e.L / every));
    const rot = turn(e.u);
    for (let j = 0; j < posts; j++)
      mb.box(along(e, (e.L * j) / posts + wide / 2, -0.35), y0, wide, y1 - y0, wide, rot, col);
    if (frame !== 'concrete')
      mb.box(along(e, e.L / 2, -0.35), y1 - 0.25, e.L - 0.5, 0.22, wide, rot, col);
  }
  if (!decked) return;
  if (frame === 'steel') {
    // Roof beams from one long side to the other.
    const { c, u, L, W } = plan.box;
    const beams = Math.max(1, Math.round((2 * L) / every));
    for (let j = 1; j < beams; j++) {
      const a = -L + (2 * L * j) / beams;
      const at: Pt = [c[0] + u[0] * a, c[1] + u[1] * a];
      mb.box(at, y1 - 0.4, 0.25, 0.4, 2 * W - 0.8, turn(u), col);
    }
    return;
  }
  mb.prism(ring, y1 - 0.22, y1 - 0.02, frame === 'timber' ? TIMBER : CONCRETE, true);
}

const tint = new THREE.Color();

/** The finished building up to `height` above its floor, its paint `paint` of the way there. */
function walls(mb: MeshBuilder, { shell, base }: SitePlan, height: number, paint: number) {
  const at = shell.getAttribute('position');
  const colors = shell.getAttribute('color');
  const index = shell.index;
  if (!index) return;
  const limit = base + height;
  const v = (i: number): V3 => [at.getX(i), at.getY(i), at.getZ(i)];
  const mix = (k: number, c: number) => FRESH[k] + (c - FRESH[k]) * paint;
  for (let t = 0; t < index.count; t += 3) {
    const [i, j, k] = [index.getX(t), index.getX(t + 1), index.getX(t + 2)];
    let face = [v(i), v(j), v(k)];
    if (face.every((c) => c[1] >= limit)) continue;
    const whole = face.every((c) => c[1] <= limit);
    if (!whole) face = below(face, limit);
    tint.setRGB(
      mix(0, colors.getX(i)),
      mix(1, colors.getY(i)),
      mix(2, colors.getZ(i)),
      THREE.SRGBColorSpace,
    );
    for (let f = 2; f < face.length; f++) {
      mb.tri(face[0], face[f - 1], face[f], tint);
      // Walls are open at the top, so they need an inside.
      if (Number.isFinite(height)) mb.tri(face[0], face[f], face[f - 1], INSIDE);
    }
  }
}

/** The part of a triangle at or under `limit`. */
function below(face: V3[], limit: number): V3[] {
  const out: V3[] = [];
  face.forEach((a, i) => {
    const b = face[(i + 1) % face.length];
    if (a[1] <= limit) out.push(a);
    if (a[1] <= limit !== b[1] <= limit) {
      const t = (limit - a[1]) / (b[1] - a[1]);
      out.push([a[0] + (b[0] - a[0]) * t, limit, a[2] + (b[2] - a[2]) * t]);
    }
  });
  return out;
}

/** How far each part of the work is when the whole is `p` of the way: storeys framed, of them with a floor
 * over them, the share of the walls, and metres of scaffolding. */
export function stageOf({ levels, height, frame }: SitePlan, p: number) {
  const storeys = levels.length - 1;
  const framed = span(p, 0.14, 0.58) * storeys;
  const clad = span(p, 0.4, 0.8);
  // Scaffolding goes up ahead of the walls and comes down from the top.
  const rising = clad > 0 ? Math.min(clad * height + 2, height) : 0;
  const lifts = p < 0.88 ? rising : height * span(p, 1, 0.88);
  return { storeys, framed, decks: frame === 'steel' ? 0 : Math.floor(framed + 0.4), clad, lifts };
}

/** Draws the site `p` of the way from 0 to 1. */
export function drawSite(mb: MeshBuilder, plan: SitePlan, p: number) {
  const { ring, base, low, height, frame } = plan;
  ground(mb, plan, p);
  if (p < 0.12) return digging(mb, plan, p);
  mb.prism(ring, low - 0.4, base + 0.25, CONCRETE, true);
  const { storeys, framed, clad, lifts } = stageOf(plan, p);
  const open = clad < 1;
  if (open) {
    for (let k = 0; k < Math.ceil(framed); k++) storey(mb, plan, k, framed - k > 0.6);
    if (frame === 'concrete' && framed < storeys) {
      const up = Math.min(Math.ceil(framed) + 0.5, storeys);
      const size = Math.min(5, plan.box.W);
      mb.box(plan.box.c, base, size, (height * up) / storeys, size, turn(plan.box.u), CORE);
    }
  }
  if (clad > 0) walls(mb, plan, open ? clad * height : Infinity, span(p, 0.78, 0.94));
  if (lifts >= 2) scaffold(mb, ring, plan.open, base, lifts);
}
