import * as THREE from 'three';
import { isCorner, type RoadEnd, roadEnds, turn } from './road-bends.ts';
import { junctions, outline, type Pt } from './road-junctions.ts';
import { beyond, roadHalfWidth } from './road-widths.ts';

// `RoadClass` values, inlined so this module loads in Node tests without a bundler.
const ALLEY = 2;
const PEDESTRIAN = 6;
/** What is drawn over what where roads overlap: the wider road shows whole. */
const layer = (cls: number) =>
  cls === ALLEY || cls === PEDESTRIAN ? 0 : roadHalfWidth(cls) > 4 ? 2 : 1;
/** For a bend between two roads, where the pad is the visible outside of the corner. */
const CORNER_SIDES = 48;

/** Flat asphalt from `[ax, ay, bx, by, class]`: a ribbon per segment, then what joins them.
 * Where three or more roads meet, or two classes, that is the junction's own surface with
 * rounded corners (`road-junctions.ts`); where one road bends, a wedge or a round pad.
 * This is display geometry only; the sim remains responsible for joining roads.
 * `extra` widens every road on both sides (sidewalks); `colors`, indexed by class, adds a
 * vertex colour attribute.
 */
export function buildRoadGeometry(
  segments: Float32Array,
  extra = 0,
  colors?: THREE.Color[],
): THREE.BufferGeometry {
  const positions: number[] = [];
  const rgb: number[] = [];
  // Everything lies in one plane, so what is indexed later shows on top.
  const layers: number[][] = [[], [], []];
  const joins: number[] = [];
  /** Adds points in the colour of `cls`; the index of the first. */
  const add = (points: Pt[], cls: number) => {
    const c = colors?.[cls] ?? colors?.[0];
    const first = positions.length / 3;
    for (const [x, z] of points) {
      positions.push(x, 0, z);
      if (c) rgb.push(c.r, c.g, c.b);
    }
    return first;
  };
  /** A closed outline, counterclockwise, filled from a point that sees all of it. */
  const fan = (centre: Pt, outline: Pt[], cls: number) => {
    const j = add([centre, ...outline], cls);
    const n = outline.length;
    for (let i = 0; i < n; i++) joins.push(j, j + 1 + ((i + 1) % n), j + 1 + i);
  };

  for (let i = 0; i < segments.length; i += 5) {
    const [ax, az, bx, bz, cls] = segments.subarray(i, i + 5);
    const [dx, dz] = [bx - ax, bz - az];
    const length = Math.hypot(dx, dz);
    if (length === 0) continue;
    const [left, right] = [beyond(cls, extra, true), beyond(cls, extra, false)];
    const [nx, nz] = [-dz / length, dx / length];
    // Counterclockwise from above: front faces point toward world +y.
    const ribbon: Pt[] = [
      [ax + nx * left, az + nz * left],
      [bx + nx * left, bz + nz * left],
      [ax - nx * right, az - nz * right],
      [bx - nx * right, bz - nz * right],
    ];
    const j = add(ribbon, cls);
    layers[layer(cls)].push(j, j + 1, j + 2, j + 2, j + 1, j + 3);
  }

  for (const [key, at] of roadEnds(segments)) {
    if (at.length !== 2 || at[0].cls !== at[1].cls) continue;
    const comma = key.indexOf(',');
    const [x, z] = [Number(key.slice(0, comma)), Number(key.slice(comma + 1))];
    const [left, right] = [true, false].map((side) => beyond(at[0].cls, extra, side));
    if (!isCorner(at)) {
      // Looking out along the second piece, the way the first comes in.
      const onward = leaves(segments, at[1]);
      const j = add(wedge(x, z, onward ? [left, right] : [right, left], at), at[0].cls);
      joins.push(j, j + 1, j + 2, j, j + 2, j + 3);
      continue;
    }
    // Circumscribed, so the bend has no wedge-shaped gaps.
    const radius = Math.max(left, right) / Math.cos(Math.PI / CORNER_SIDES);
    const round = Array.from({ length: CORNER_SIDES }, (_, i): Pt => {
      const a = (i / CORNER_SIDES) * Math.PI * 2;
      return [x + Math.cos(a) * radius, z + Math.sin(a) * radius];
    });
    fan([x, z], round, at[0].cls);
  }
  for (const j of junctions(segments)) fan([j.x, j.z], outline(j, extra), j.cls);

  const geometry = new THREE.BufferGeometry();
  geometry.setIndex(layers.flat().concat(joins));
  geometry.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  if (colors) geometry.setAttribute('color', new THREE.Float32BufferAttribute(rgb, 3));
  return geometry;
}

/** Whether the segment an end belongs to starts there. */
function leaves(segments: Float32Array, end: RoadEnd): boolean {
  const [ax, az, bx, bz] = segments.subarray(end.segment * 5, end.segment * 5 + 4);
  return end.x * (bx - ax) + end.z * (bz - az) > 0;
}

/** The gap two segments of a curve leave on its outside, facing up. A round pad here would
 * poke past the kerb and make it ragged; this reaches the point where the kerbs, and the
 * lines painted beside them, meet. */
function wedge(x: number, z: number, [left, right]: number[], [a, b]: RoadEnd[]): Pt[] {
  const half = turn(-a.x, -a.z, b.x, b.z) > 0 ? right : left;
  const side = turn(-a.x, -a.z, b.x, b.z) > 0 ? -half : half;
  const first: Pt = [x + a.z * side, z - a.x * side];
  const second: Pt = [x - b.z * side, z + b.x * side];
  const [mx, mz] = [(first[0] + second[0]) / 2 - x, (first[1] + second[1]) / 2 - z];
  const out = (half * half) / (mx * mx + mz * mz);
  const mitre: Pt = [x + mx * out, z + mz * out];
  return side < 0 ? [[x, z], second, mitre, first] : [[x, z], first, mitre, second];
}
