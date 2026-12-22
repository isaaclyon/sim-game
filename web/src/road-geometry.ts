import * as THREE from 'three';
import { endKey, isCorner, type RoadEnd, roadEnds, turn } from './road-bends.ts';
import { roadHalfWidth } from './road-widths.ts';

const PAD_SIDES = 12;
// `RoadClass` value, inlined so this module loads in Node tests without a bundler.
const ALLEY = 2;
const PEDESTRIAN = 6;
/** Drawn under the roads cars use where they meet, and never the colour of their crossing. */
const under = (cls: number) => cls === ALLEY || cls === PEDESTRIAN;
/** For a bend between two roads, where the pad is the visible outside of the corner. */
const CORNER_SIDES = 48;

/** Flat asphalt ribbons and shared-endpoint pads from `[ax, ay, bx, by, class]`.
 * This is display geometry only; the sim remains responsible for joining roads.
 * `extra` widens every road on both sides (sidewalks); `colors`, indexed by class, adds a
 * vertex colour attribute. Pads take the colour of their widest road.
 */
export function buildRoadGeometry(
  segments: Float32Array,
  extra = 0,
  colors?: THREE.Color[],
): THREE.BufferGeometry {
  const positions: number[] = [];
  // Everything lies in one plane, so what is indexed later shows on top: alleys and
  // pedestrian streets go under the roads they join, or one meeting a road at a sharp angle would cover its lanes.
  const alleys: number[] = [];
  const indices: number[] = [];
  const rgb: number[] = [];
  const paint = (cls: number, vertices: number) => {
    const c = colors?.[cls] ?? colors?.[0];
    if (c) for (let i = 0; i < vertices; i++) rgb.push(c.r, c.g, c.b);
  };
  const endpoints = new Map<
    string,
    { x: number; z: number; count: number; half: number; cls: number }
  >();
  function endpoint(x: number, z: number, half: number, cls: number) {
    const key = `${x},${z}`;
    const point = endpoints.get(key);
    if (point) {
      point.count++;
      if (half > point.half || (half === point.half && under(point.cls) && !under(cls)))
        Object.assign(point, { half, cls });
    } else endpoints.set(key, { x, z, count: 1, half, cls });
  }

  for (let i = 0; i < segments.length; i += 5) {
    const [ax, az, bx, bz, cls] = segments.subarray(i, i + 5);
    const dx = bx - ax;
    const dz = bz - az;
    const length = Math.hypot(dx, dz);
    if (length === 0) continue;
    const half = roadHalfWidth(cls) + extra;
    const nx = (-dz / length) * half;
    const nz = (dx / length) * half;
    // Counterclockwise from above: front faces point toward world +y.
    const j = positions.length / 3;
    positions.push(
      ax + nx,
      0,
      az + nz,
      bx + nx,
      0,
      bz + nz,
      ax - nx,
      0,
      az - nz,
      bx - nx,
      0,
      bz - nz,
    );
    (under(cls) ? alleys : indices).push(j, j + 1, j + 2, j + 2, j + 1, j + 3);
    paint(cls, 4);
    endpoint(ax, az, half, cls);
    endpoint(bx, bz, half, cls);
  }

  const ends = roadEnds(segments);
  // Circumscribe the widest road's half-width so even oblique joins have no wedge-shaped gaps.
  // Pads and ribbons share one unlit material and plane; overlaps have identical color.
  for (const { x, z, count, half, cls } of endpoints.values()) {
    if (count < 2) continue;
    const at = ends.get(endKey(x, z)) ?? [];
    if (runsOn(at)) {
      const outer = wedge(x, z, half, at);
      paint(cls, 4);
      const j = positions.length / 3;
      for (const [px, pz] of outer) positions.push(px, 0, pz);
      indices.push(j, j + 1, j + 2, j, j + 2, j + 3);
      continue;
    }
    const sides = isCorner(at) ? CORNER_SIDES : PAD_SIDES;
    // A street that just runs into a pedestrian one ends at the paving.
    const driven = at.filter((e) => e.cls !== PEDESTRIAN).length;
    paint(driven < 2 && driven < at.length ? PEDESTRIAN : cls, sides + 1);
    const centre = positions.length / 3;
    positions.push(x, 0, z);
    const radius = half / Math.cos(Math.PI / sides);
    for (let i = 0; i < sides; i++) {
      const a = (i / sides) * Math.PI * 2;
      positions.push(x + Math.cos(a) * radius, 0, z + Math.sin(a) * radius);
      indices.push(centre, centre + 1 + ((i + 1) % sides), centre + 1 + i);
    }
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setIndex(alleys.concat(indices));
  geometry.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  if (colors) geometry.setAttribute('color', new THREE.Float32BufferAttribute(rgb, 3));
  return geometry;
}

/** Whether one road runs on through this point, as between the segments of a curve. */
const runsOn = (at: RoadEnd[]) => at.length === 2 && at[0].cls === at[1].cls && !isCorner(at);

/** The gap two segments of a curve leave on its outside, facing up. A round pad here would
 * poke past the kerb and make it ragged; this reaches the point where the kerbs, and the
 * lines painted beside them, meet. */
function wedge(x: number, z: number, half: number, [a, b]: RoadEnd[]): [number, number][] {
  const side = turn(-a.x, -a.z, b.x, b.z) > 0 ? -half : half;
  const first: [number, number] = [x + a.z * side, z - a.x * side];
  const second: [number, number] = [x - b.z * side, z + b.x * side];
  const [mx, mz] = [(first[0] + second[0]) / 2 - x, (first[1] + second[1]) / 2 - z];
  const out = (half * half) / (mx * mx + mz * mz);
  const mitre: [number, number] = [x + mx * out, z + mz * out];
  return side < 0 ? [[x, z], second, mitre, first] : [[x, z], first, mitre, second];
}
