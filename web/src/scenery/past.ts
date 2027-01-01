// What was here before the town (ADR 0113): the sim's old farm lanes, field edges and river crossing.
// Roads along them cost less, so unlike the rest of the countryside these are drawn where the sim has
// them. They go as roads, zones and lots take their place.
import * as THREE from 'three';
import { MeshBuilder, type V3 } from '../building-kit/mesh.ts';
import type { Pt } from '../building-kit/polygon.ts';
import { liftAt } from '../relief.ts';
import type { Biome } from './biome.ts';
import { cropOf, type Field } from './fields.ts';
import { hash2 } from './noise.ts';
import type { River } from './river.ts';
import { WATER_Y } from './river-bed.ts';

/** `Old` in the sim. */
const Kind = { Lane: 0, Edge: 1, Crossing: 2 } as const;
/** Lines are drawn in steps this long, each only where the ground is open, metres. */
const STEP = 8;
/** Two ruts this far from a lane's middle, and how wide each is, on trodden ground this wide. */
const RUTS = [-0.95, 0.95];
const RUT = 0.75;
const LANE = 4.6;
const LAP = 1.2;
/** The rough grass between two fields, and how far crops keep from their edge. */
const EDGE = 2.6;
const INSET = 1.6;
/** A field stays until a road comes nearer to its middle than along its edge. */
const CORE = 17;
/** Woods keep this far from lines, metres. */
const CLEAR = 7;
/** Posts of the old bridge: how far apart along it and from its middle, and how many are left. */
const POSTS = { along: 11, aside: 2.1, left: 0.72 };
const TIMBER = 0x6f5f4c;
const CELL = 64;

const key = (i: number, k: number) => (i + 32768) * 65536 + k + 32768;
const apart = (a: Pt, b: Pt) => Math.hypot(b[0] - a[0], b[1] - a[1]);
const along = (a: Pt, b: Pt, t: number): Pt => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];

interface Line {
  kind: number;
  points: Pt[];
}

/** A rectangle's corners, each moved `by` metres in from both its sides. */
function shrunk(corners: Field['corners'], by: number): Field['corners'] {
  return corners.map((p, i): Pt => {
    const [next, before] = [corners[(i + 1) % 4], corners[(i + 3) % 4]];
    const q = along(p, next, Math.min(by / apart(p, next), 0.45));
    const t = Math.min(by / apart(p, before), 0.45);
    return [q[0] + (before[0] - p[0]) * t, q[1] + (before[1] - p[1]) * t];
  }) as Field['corners'];
}

export class Past {
  readonly lines: Line[] = [];
  private readonly corners: Field['corners'][] = [];
  private readonly edges: ArrayLike<number>;
  /** Per square, the straight pieces near it. */
  private readonly near = new Map<number, [Pt, Pt][]>();

  /** `lines` and `fields` as in the `land` message, `edges` the map's. */
  constructor(
    lines: ArrayLike<number> = [],
    fields: ArrayLike<number> = [],
    edges: ArrayLike<number> = [],
  ) {
    this.edges = edges;
    for (let i = 0; i < lines.length; i += 2 + 2 * lines[i + 1]) {
      const points: Pt[] = [];
      for (let k = 0; k < lines[i + 1]; k++)
        points.push([lines[i + 2 + 2 * k], lines[i + 3 + 2 * k]]);
      this.lines.push({ kind: lines[i], points });
      for (let k = 1; k < points.length; k++) this.index(points[k - 1], points[k]);
    }
    for (let i = 0; i + 7 < fields.length; i += 8) {
      const p = (k: number): Pt => [fields[i + 2 * k], fields[i + 2 * k + 1]];
      this.corners.push([p(0), p(1), p(2), p(3)]);
    }
  }

  private index(a: Pt, b: Pt) {
    const at = (v: number) => Math.floor(v / CELL);
    for (let u = at(Math.min(a[0], b[0]) - CLEAR); u <= at(Math.max(a[0], b[0]) + CLEAR); u++)
      for (let v = at(Math.min(a[1], b[1]) - CLEAR); v <= at(Math.max(a[1], b[1]) + CLEAR); v++) {
        const list = this.near.get(key(u, v));
        if (list) list.push([a, b]);
        else this.near.set(key(u, v), [[a, b]]);
      }
  }

  /** Whether the sim knows the farms on the map, so no others may be made up there. */
  owns(x: number, y: number): boolean {
    const [x0, y0, x1, y1] = Array.from(this.edges);
    return this.edges.length === 4 && x > x0 - 20 && x < x1 + 20 && y > y0 - 20 && y < y1 + 20;
  }

  /** Whether an old line runs here, where nothing wild grows. */
  trodden(x: number, y: number): boolean {
    const list = this.near.get(key(Math.floor(x / CELL), Math.floor(y / CELL)));
    return !!list?.some(([a, b]) => {
      const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
      const t = ((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy || 1);
      return apart(along(a, b, Math.min(Math.max(t, 0), 1)), [x, y]) < CLEAR;
    });
  }

  /** The fields as the countryside draws them, a hedge along some. */
  fields({ snowLine }: Biome): Field[] {
    return this.corners
      .filter(([[x, y]]) => snowLine === null || liftAt(x, y) < snowLine - 3)
      .map((ring) => {
        const [a, b, c, d] = ring;
        const r = hash2(Math.round(a[0]), Math.round(a[1]));
        const long = apart(a, b) >= apart(b, c) ? ring : ([b, c, d, a] as Field['corners']);
        const hedge: Pt[] = [];
        const [p, q] = [long[3], long[2]];
        if (r * 10 - Math.floor(r * 10) < 0.45)
          for (let s = 5; s < apart(p, q) - 3; s += 8)
            if (hash2(Math.round(p[0]) + s, Math.round(p[1])) < 0.75)
              hedge.push(along(p, q, s / apart(p, q)));
        return { corners: shrunk(long, INSET), core: shrunk(long, CORE), crop: cropOf(r), hedge };
      });
  }

  /** Lanes and field edges wherever the ground is `open`, for the ground's flat layer. */
  geometry(open: (x: number, y: number) => boolean, { ground }: Biome, river: River | null) {
    const mb = new MeshBuilder();
    const color = (hex: number, to: number, t: number) =>
      new THREE.Color(hex).lerp(new THREE.Color(to), t);
    const trodden = color(ground.meadow, ground.dirt, 0.35);
    const rut = color(ground.dirt, ground.meadow, 0.12);
    const rough = color(ground.grassDark, ground.meadow, 0.3);
    const dry = (x: number, y: number) => open(x, y) && !(river && river.distance(x, y) < 1.5);
    const order = (k: number) => (k === Kind.Edge ? 0 : 1);
    for (const { kind, points } of [...this.lines].sort((a, b) => order(a.kind) - order(b.kind))) {
      const at = stations(points);
      const band = (from: number, to: number, tone: THREE.Color) => {
        for (let i = 1; i < at.length; i++) {
          const [a, b] = [at[i - 1], at[i]];
          if (!dry(...along(a.p, b.p, 0.5))) continue;
          const side = ({ p, n }: Station, m: number): V3 => [p[0] + n[0] * m, 0, p[1] + n[1] * m];
          mb.quad(side(a, to), side(b, to), side(b, from), side(a, from), tone, [0, 1, 0]);
        }
      };
      if (kind === Kind.Edge) band(-EDGE / 2, EDGE / 2, rough);
      else {
        band(-LANE / 2, LANE / 2, trodden);
        for (const m of RUTS) band(m - RUT / 2, m + RUT / 2, rut);
      }
    }
    return mb.geometry();
  }

  /** What is left of the old bridge: posts in the water where no road goes over them. */
  posts(open: (x: number, y: number) => boolean, river: River | null): THREE.BufferGeometry {
    const mb = new MeshBuilder();
    const timber = new THREE.Color(TIMBER);
    for (const { kind, points } of this.lines) {
      if (kind !== Kind.Crossing || !river) continue;
      const [a, b] = points;
      const l = apart(a, b);
      const [ux, uy] = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
      for (let s = 4, i = 0; s < l; s += POSTS.along, i++)
        for (const side of [-POSTS.aside, POSTS.aside]) {
          const p: Pt = [a[0] + ux * s - uy * side, a[1] + uy * s + ux * side];
          const r = hash2(i * 5 + 3, side > 0 ? 7 : 2);
          if (r > POSTS.left || river.distance(...p) > 1 || !open(...p)) continue;
          mb.cylinder(p, WATER_Y - 2, 0.42, 3.4 + r * 2.4, 6, timber, 0.36);
        }
    }
    return mb.geometry();
  }
}

/** A point of a line and the unit vector to its left there, longer at a bend. */
interface Station {
  p: Pt;
  n: Pt;
}

function stations(points: Pt[]): Station[] {
  const normal = (a: Pt, b: Pt): Pt => {
    const l = apart(a, b) || 1;
    return [-(b[1] - a[1]) / l, (b[0] - a[0]) / l];
  };
  const out: Station[] = [];
  // A little past its ends, where it meets another.
  const on = (p: Pt, q: Pt) => along(p, q, 1 + LAP / (apart(p, q) || 1));
  for (let i = 0; i < points.length; i++) {
    const [before, p, next] = [points[i - 1], points[i], points[i + 1]];
    const from = before ? normal(before, p) : normal(p, next);
    const to = next ? normal(p, next) : from;
    const sum: Pt = [from[0] + to[0], from[1] + to[1]];
    const size = (sum[0] * from[0] + sum[1] * from[1]) / Math.hypot(...sum) || 1;
    const long = Math.hypot(...sum) * Math.max(size, 0.5) || 1;
    out.push({
      p: before ? (next ? p : on(before, p)) : on(next, p),
      n: [sum[0] / long, sum[1] / long],
    });
    if (!next) break;
    const n = Math.ceil(apart(p, next) / STEP);
    for (let k = 1; k < n; k++) out.push({ p: along(p, next, k / n), n: to });
  }
  return out;
}
