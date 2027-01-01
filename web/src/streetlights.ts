// Streetlights along every road, display only like street trees (ADR 0027). Placement comes
// from the roads snapshot alone; the lamps glow and light a pool on the ground at night.
//
// Models stand on y = 0 with the arm along +x, toward the road; the scene reflects z.

import * as THREE from 'three';
import { dropArrayOnUpload, MeshBuilder } from './building-kit/mesh.ts';
import { nearCrosswalk } from './crosswalk-space.ts';
import { along, type Junction, junctions } from './road-junctions.ts';
import { taper } from './road-tapers.ts';
import { isMain, roadHalfWidth } from './road-widths.ts';
import { PointTiles, type SceneDetail } from './scene-detail.ts';
import { Clearance } from './scenery/clearance.ts';
import { seasonUniforms } from './seasons/dress.ts';
import { STREAK, streakMaterial } from './seasons/reflections.ts';

/** Metres between lamps along a road, alternating sides, by class: street, main road, alley,
 * tree-lined; bus lanes as main roads, others as streets. */
const STEP = [30, 15, 45, 30];
/** Poles stand this far onto the sidewalk. */
const INSET = 0.4;
/** No lamp this close to a junction where three or more segments meet, clear of its signals... */
const JUNCTION_CLEAR = 12;
/** ...but for those that light the junction itself, which stand this far past the rounded corner
 * on the side cars leave by. Others keep this far from them. */
const CORNER_LAMP = 2;
const CORNER_CLEAR = 18;
const ARM = 1.8;
const HEIGHT = 7;
const POOL_RADIUS = 14;

// `RoadClass` values, inlined so this module loads in Node tests without a bundler.
const ALLEY = 2;
const PEDESTRIAN = 6;
const OUTSIDE_ROAD = 9;
/** The road from outside runs in the country: it is lit this far from where streets meet it (ADR 0104). */
const LIT = 130;

const STEEL = new THREE.Color(0x6f747a);
const HOUSING = new THREE.Color(0x3a3d42);
const LENS = new THREE.Color(0xfff1d6);
const GLOW = new THREE.Color(0xffd08a);

const NONE = new Float32Array();

/** `[x, y, heading]` per lamp; none stands on the railway, `rail` as for `Clearance`; heading is the sim angle from the pole toward the road. */
export function placeStreetlights(segments: Float32Array, rail: Float32Array = NONE): Float32Array {
  const out: number[] = [];
  const cornered = new Set<string>();
  for (const j of junctions(segments)) {
    const spots = cornerLamps(j);
    if (spots.length) cornered.add(`${j.x},${j.z}`);
    for (const spot of spots) out.push(...spot);
  }
  const lit = streetEnds(segments);
  const ends = new Map<string, number>();
  for (let i = 0; i < segments.length; i += 5)
    for (const k of [0, 2]) {
      const key = `${segments[i + k]},${segments[i + k + 1]}`;
      ends.set(key, (ends.get(key) ?? 0) + 1);
    }
  const keepOff = (x: number, y: number) => {
    const key = `${x},${y}`;
    if (cornered.has(key)) return CORNER_CLEAR;
    // Nor on the slope where a wide road narrows into the next.
    return (ends.get(key) ?? 0) >= 3 ? JUNCTION_CLEAR : (slope.get(key) ?? 0);
  };
  const slope = new Map<string, number>();
  for (const j of junctions(segments)) {
    const t = taper(j);
    if (t) slope.set(`${j.x},${j.z}`, t.length);
  }
  const clearance = new Clearance();
  clearance.setRoads(segments);
  clearance.setRail(rail);

  let chain = 0;
  let last: number[] = [];
  for (let i = 0; i < segments.length; i += 5) {
    const [ax, ay, bx, by, cls] = segments.subarray(i, i + 5);
    const length = Math.hypot(bx - ax, by - ay);
    // Curves arrive as consecutive samples; keep the spacing across them.
    const continues = last[0] === ax && last[1] === ay && last[2] === cls;
    const start = continues ? chain : 0;
    chain = start + length;
    last = [bx, by, cls];
    const outside = cls === OUTSIDE_ROAD;
    if (length === 0 || (outside && !lit.length)) continue;
    const [ux, uy] = [(bx - ax) / length, (by - ay) / length];
    const step = outside ? STEP[0] : (STEP[isMain(cls) ? 1 : cls] ?? STEP[0]);
    const half = roadHalfWidth(cls) + INSET;
    const [offA, offB] = [keepOff(ax, ay), keepOff(bx, by)];
    for (let k = Math.floor(start / step) + 1; k * step <= chain; k++) {
      const s = k * step - start;
      if (s < offA || length - s < offB) continue;
      const side = k % 2 ? 1 : -1;
      const [x, y] = [ax + ux * s - uy * half * side, ay + uy * s + ux * half * side];
      if (outside && !lit.some(([jx, jy]) => Math.hypot(jx - x, jy - y) < LIT)) continue;
      // Closer to some other road than to its own: inside a junction or on other asphalt.
      if (clearance.roadGap(x, y) < INSET / 2) continue;
      out.push(x, y, Math.atan2(-ux * side, uy * side));
    }
  }
  return new Float32Array(out);
}

/** Where streets meet the road from outside. */
function streetEnds(segments: Float32Array): [number, number][] {
  const [own, others] = [new Map<string, [number, number]>(), new Set<string>()];
  for (let i = 0; i < segments.length; i += 5)
    for (const k of [i, i + 2]) {
      const key = `${segments[k]},${segments[k + 1]}`;
      if (segments[i + 4] === OUTSIDE_ROAD) own.set(key, [segments[k], segments[k + 1]]);
      else others.add(key);
    }
  return [...own].filter(([key]) => others.has(key)).map(([, at]) => at);
}

/** One lamp at a junction of streets, two across from each other where a main road crosses. */
function cornerLamps(j: Junction): number[][] {
  // An alley alone does not make a junction worth lighting.
  const streets = j.arms.filter((a) => a.cls !== ALLEY);
  if (streets.length < 3) return [];
  const widest = Math.max(...streets.map((a) => a.half));
  const spots: number[][] = [];
  for (const a of streets) {
    if (
      a.half !== widest ||
      a.cls === PEDESTRIAN ||
      spots.length === (streets.length > 3 && widest > 4 ? 2 : 1)
    )
      continue;
    const corner = j.corners[(j.arms.indexOf(a) + j.arms.length - 1) % j.arms.length];
    const s = corner.at[1] + corner.round + CORNER_LAMP;
    if (corner.open || s > a.length / 2) continue;
    const [x, y] = along(a, s, -a.half - INSET);
    const [tx, ty] = along(a, s, 0);
    spots.push([x, y, Math.atan2(ty - y, tx - x)]);
  }
  return spots;
}

/** Pole, arm and head; only the lens under the head emits at night. */
export function LAMP_POST(): THREE.BufferGeometry {
  const mb = new MeshBuilder();
  mb.box([0, 0], 0, 0.3, 0.4, 0.3, 0, STEEL);
  mb.cylinder([0, 0], 0, 0.08, HEIGHT, 6, STEEL, 0.06);
  mb.box([ARM / 2, 0], HEIGHT - 0.1, ARM, 0.08, 0.08, 0, STEEL);
  mb.box([ARM, 0], HEIGHT - 0.2, 0.75, 0.18, 0.34, 0, HOUSING);
  mb.glow.copy(GLOW);
  mb.box([ARM, 0], HEIGHT - 0.3, 0.6, 0.1, 0.26, 0, LENS);
  return mb.geometry();
}

/** A flat fan under the lens, bright in the middle and black (adds nothing) at the rim. */
export function LIGHT_POOL(far = false): THREE.BufferGeometry {
  const sides = far ? 10 : 24;
  const steps = far ? 3 : 8;
  // Brightness falls off with the square of the distance left to the rim: a long, soft edge.
  const rings = Array.from({ length: steps + 1 }, (_, k): [number, number] => {
    const f = k / steps;
    return [POOL_RADIUS * f, (1 - f) ** 2];
  });
  const at = (r: number, i: number) => {
    const a = (i / sides) * Math.PI * 2;
    return [ARM + Math.cos(a) * r, 0.03, Math.sin(a) * r];
  };
  const positions: number[] = [];
  const colors: number[] = [];
  const vertex = ([r, c]: [number, number], i: number) => {
    positions.push(...at(r, i));
    colors.push(c, c, c);
  };
  for (let i = 0; i < sides; i++)
    for (let ring = 0; ring < rings.length - 1; ring++) {
      const [inner, outer] = [rings[ring], rings[ring + 1]];
      // Counterclockwise from above, so front faces point up.
      vertex(inner, i);
      vertex(outer, i + 1);
      vertex(outer, i);
      if (ring === 0) continue;
      vertex(inner, i);
      vertex(inner, i + 1);
      vertex(outer, i + 1);
    }
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  g.setAttribute('color', new THREE.Float32BufferAttribute(colors, 3));
  return g;
}

function distantPost() {
  const mb = new MeshBuilder();
  mb.cylinder([0, 0], 0, 0.1, HEIGHT, 3, STEEL);
  mb.glow.copy(GLOW);
  mb.box([ARM, 0], HEIGHT - 0.3, 0.6, 0.1, 0.26, 0, LENS);
  return mb.geometry();
}

class LampBatch {
  private readonly posts: THREE.InstancedMesh;
  private readonly pools: THREE.InstancedMesh;
  /** What wet streets mirror of them; only close by, where there is a street to see. */
  private readonly streaks?: THREE.InstancedMesh;
  private readonly shine = { value: 0 };
  /** Additive and unlit: warm light added to whatever lies under it, scaled by `opacity`. */
  private readonly poolMaterial = new THREE.MeshBasicMaterial({
    color: 0xffb867,
    vertexColors: true,
    transparent: true,
    depthWrite: false,
    blending: THREE.AdditiveBlending,
    fog: false,
    opacity: 0,
  });

  /** `postMaterial` should glow with night emission, as from `nightMaterial`. */
  constructor(group: THREE.Group, postMaterial: THREE.Material, far: boolean) {
    this.posts = new THREE.InstancedMesh(far ? distantPost() : LAMP_POST(), postMaterial, 0);
    this.pools = new THREE.InstancedMesh(LIGHT_POOL(far), this.poolMaterial, 0);
    this.posts.frustumCulled = this.pools.frustumCulled = false;
    this.posts.castShadow = true;
    // Draw after lane paint (render order 5) so pools light the markings too.
    this.pools.renderOrder = 6;
    group.add(this.posts, this.pools);
    if (far) return;
    const material = streakMaterial(ARM, HEIGHT - 0.3, this.shine);
    this.streaks = new THREE.InstancedMesh(STREAK(), material, 0);
    this.streaks.frustumCulled = false;
    this.streaks.renderOrder = 7;
    this.streaks.userData.level = true;
    group.add(this.streaks);
  }

  set(lamps: Float32Array, indices: number[]) {
    const count = indices.length;
    // Both draws share a single transform buffer. Keep Three's native matrix
    // arithmetic: small differences at a pool's triangle edges add visible light.
    const poses = new THREE.InstancedBufferAttribute(new Float32Array(count * 16), 16);
    const m = new THREE.Matrix4();
    for (let i = 0; i < count; i++) {
      // The scene reflects z; local +x turns towards sim +y.
      const j = indices[i];
      m.makeRotationY(-lamps[j + 2]).setPosition(lamps[j], 0, lamps[j + 1]);
      m.toArray(poses.array, i * 16);
    }
    for (const mesh of [this.posts, this.pools, this.streaks]) {
      if (!mesh) continue;
      mesh.dispose();
      mesh.instanceMatrix = poses;
      mesh.count = count;
      mesh.computeBoundingSphere(); // Used for sorting, including when pools first light up.
    }
    dropArrayOnUpload(poses);
  }

  /** `on` runs from 0 (off) to 1 (fully lit); see `Lighting.streetlights`. */
  update(on: number) {
    // Wide pools overlap on main roads, so each one is dimmer than a lone lamp would need.
    this.poolMaterial.opacity = on * 0.32;
    this.pools.visible = on > 0;
    this.shine.value = on * seasonUniforms.seasonSky.value.y;
    if (this.streaks) this.streaks.visible = this.shine.value > 0;
  }
}

export class StreetlightLayer {
  readonly group = new THREE.Group();
  private readonly batches: LampBatch[];
  private readonly cells = new PointTiles();
  /** As for `Clearance.setRail`; give it before the roads. */
  rail: Float32Array = NONE;
  private sites: Float32Array = new Float32Array();
  private lamps: Float32Array = new Float32Array();

  constructor(material: THREE.Material) {
    this.batches = [
      new LampBatch(this.group, material, false),
      new LampBatch(this.group, material, true),
    ];
  }

  set(segments: Float32Array, view?: SceneDetail) {
    const lamps = placeStreetlights(segments, this.rail);
    this.lamps = lamps;
    this.place(view);
  }

  /** Keep streetlights off the stripes, but don't rebuild them on a light change. */
  crossings(sites: Float32Array, view: SceneDetail) {
    this.sites = sites;
    this.place(view);
  }

  private place(view?: SceneDetail) {
    this.cells.clear();
    const lamps = this.lamps;
    for (let i = 0; i < lamps.length; i += 3)
      if (!nearCrosswalk(this.sites, lamps[i], lamps[i + 1]))
        this.cells.add(i, lamps[i], lamps[i + 1]);
    this.select(view);
  }

  private select(view?: SceneDetail) {
    this.cells.update(view, (indices, far) => this.batches[far ? 1 : 0].set(this.lamps, indices));
  }

  update(on: number, view?: SceneDetail) {
    if (view) this.select(view);
    for (const b of this.batches) b.update(on);
  }
}
