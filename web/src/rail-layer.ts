// Draws the railway (ADR 0118): its line once per town, its trains between the last two frames, and
// the barriers of its level crossings. The sim says where all of it is. Display only.
import * as THREE from 'three';
import { underGeometry } from './bridge-layer.ts';
import { drawFirst, ensureInstances } from './instances.ts';
import { BRIDGES } from './palette.ts';
import { OUTSIDE_ROAD } from './protocol-designs.ts';
import {
  LEVEL_CROSSING_STRIDE,
  RAIL_STATION_STRIDE,
  type RailFrame,
  type RailLand,
  type RailStations,
  TRAIN_STRIDE,
} from './protocol-rail.ts';
import {
  barrierArm,
  barrierLamp,
  barrierPost,
  carriageGeometry,
  HINGE,
  LAMP,
  stationGeometry,
} from './rail-models.ts';
import {
  bedGeometry,
  PLATFORM_HALF,
  PLATFORM_TOP,
  platformGeometry,
  railsGeometry,
  Way,
} from './rail-track.ts';
import { FADE, fadePastMap } from './road-surface.ts';

/** Seconds of the town's time an arm takes to come down or go up. */
const SWING_S = 3;
const UP = (80 * Math.PI) / 180;
const PAVEMENT = 2;
const LIT = new THREE.Color(0xff3b30);
const DIM = new THREE.Color(0x3f1a19);
const Y = new THREE.Vector3(0, 1, 0);

type Box4 = [number, number, number, number];

/** Roads the railway stands for where scenery must keep off it, `[ax, ay, bx, by, class]` each. */
export function railGround(line: Float32Array, stations: RailStations): Float32Array {
  const out: number[] = [];
  for (let i = 0; i + 3 < line.length; i += 2) out.push(...line.subarray(i, i + 4), OUTSIDE_ROAD);
  for (let i = 0; i < stations.length; i += RAIL_STATION_STRIDE) {
    const [x, y, , fx, fy, lx, ly] = stations.subarray(i, i + 7);
    const [ux, uy] = [-fy * PLATFORM_HALF, fx * PLATFORM_HALF];
    for (const s of [-4, 4]) {
      const [px, py] = [lx + fx * s, ly + fy * s];
      out.push(px - ux, py - uy, px + ux, py + uy, OUTSIDE_ROAD);
    }
    for (const s of [-4, 4])
      out.push(
        x + fy * 6 + fx * s,
        y - fx * 6 + fy * s,
        x - fy * 6 + fx * s,
        y + fx * 6 + fy * s,
        0,
      );
  }
  return new Float32Array(out);
}

export class RailLayer {
  readonly group = new THREE.Group();
  /** The station's model alone, for picking. */
  readonly stations = new THREE.Group();
  private readonly edges = new THREE.Vector4();
  private readonly bed = this.flat(2);
  private readonly rails = this.flat(6);
  private readonly lines = this.flat(6);
  private readonly bridges: THREE.Mesh;
  private readonly platforms = new THREE.Group();
  private readonly trains = new THREE.Group();
  /** Cabs, then the carriages between them, of the state's trains and then of the town's. */
  private readonly carriages: (THREE.InstancedMesh | undefined)[] = [];
  private posts?: THREE.InstancedMesh;
  private arms?: THREE.InstancedMesh;
  private lamps?: THREE.InstancedMesh;
  private readonly lamp = new THREE.MeshBasicMaterial();
  private readonly material: THREE.Material;
  private line: Float32Array = new Float32Array();
  private stationsAt: RailStations = new Float32Array();
  private prev: Float32Array = new Float32Array();
  private curr: Float32Array = new Float32Array();
  private barriers: Float32Array = new Float32Array();
  private tick = -1;
  private fresh = true;
  /** Where scenery keeps off it: see `railGround`. */
  site: Float32Array = new Float32Array();
  /** How far down each crossing's arms are, 0 to 1. */
  private down: number[] = [];
  private sites = '';

  /** `material` should glow with night emission, as from `nightMaterial`. */
  constructor(material: THREE.Material) {
    this.material = material;
    this.bridges = new THREE.Mesh(
      new THREE.BufferGeometry(),
      new THREE.MeshLambertMaterial({ vertexColors: true }),
    );
    this.bridges.receiveShadow = true;
    this.bridges.frustumCulled = false;
    this.group.add(this.bridges, this.platforms, this.stations, this.trains);
  }

  private flat(order: number): THREE.Mesh {
    const material = new THREE.MeshLambertMaterial({ vertexColors: true });
    Object.assign(material, { transparent: true, depthWrite: false });
    material.userData.season = 'road';
    fadePastMap(material, this.edges);
    const mesh = new THREE.Mesh(new THREE.BufferGeometry(), material);
    mesh.receiveShadow = true;
    mesh.renderOrder = order;
    mesh.frustumCulled = false;
    this.group.add(mesh);
    return mesh;
  }

  /** Another town. */
  setLand({ line, bridges }: RailLand) {
    this.line = line;
    this.fresh = true;
    this.stationsAt = new Float32Array();
    this.prev = this.curr = new Float32Array();
    this.tick = -1;
    swap(this.bed, bedGeometry(line));
    swap(this.rails, railsGeometry(line));
    const spans: number[] = [];
    for (let i = 0; i < bridges.length; i += 4) spans.push(...bridges.subarray(i, i + 4), 0);
    swap(this.bridges, underGeometry(new Float32Array(spans), BRIDGES.town));
  }

  /** `bounds` is where the map ends: the line fades past it, as the road from outside does.
   * True if it is another railway than before. */
  setStations(stations: RailStations, bounds: Box4): boolean {
    this.edges.set(...bounds);
    const places = (s: RailStations) => s.filter((_, i) => i % RAIL_STATION_STRIDE !== 7).join();
    if (!this.fresh && places(stations) === places(this.stationsAt)) return false;
    this.fresh = false;
    this.stationsAt = stations;
    this.site = railGround(this.line, stations);
    this.stations.clear();
    for (const old of this.platforms.children) (old as THREE.Mesh).geometry.dispose();
    this.platforms.clear();
    const way = new Way(this.line);
    for (let i = 0; i < stations.length; i += RAIL_STATION_STRIDE) {
      const [x, y, half, fx, fy, lx, ly] = stations.subarray(i, i + 7);
      const middle = way.nearest(lx, ly);
      const { u } = way.point(middle);
      // The shelter goes where the building is not.
      const left = -u[1] * fx + u[0] * fy > 0;
      const platform = new THREE.Mesh(platformGeometry(way, middle, left ? -1 : 1), this.material);
      platform.castShadow = platform.receiveShadow = true;
      platform.frustumCulled = false;
      this.platforms.add(platform);
      const building = new THREE.Mesh(stationGeometry(PLATFORM_TOP), this.material);
      building.castShadow = building.receiveShadow = true;
      building.scale.set(half / 8, 1, half / 8);
      building.position.set(x, 0, y);
      building.rotation.y = Math.atan2(fx, fy);
      this.stations.add(building);
    }
    return true;
  }

  /** How high somebody at a point stands: on a platform or the ground. */
  readonly floor = (x: number, y: number): number => {
    const s = this.stationsAt;
    for (let i = 0; i < s.length; i += RAIL_STATION_STRIDE) {
      const [fx, fy, lx, ly] = s.subarray(i + 3, i + 7);
      const [dx, dy] = [x - lx, y - ly];
      const off = Math.abs(dx * fx + dy * fy);
      const on = Math.abs(dx * fy - dy * fx) < PLATFORM_HALF && off > 3.8 && off < 8.7;
      if (on) return PLATFORM_TOP;
    }
    return 0;
  };

  /** A frame of the sim at `tick`. */
  receive({ trains, barriers }: RailFrame, tick: number) {
    if (tick !== this.tick) this.prev = this.curr;
    this.tick = tick;
    this.curr = trains;
    this.barriers = barriers;
  }

  /** Draws `t` of the way from the last frame but one to the last; `seconds` went by in the town. */
  draw(t: number, seconds: number) {
    this.drawTrains(t);
    this.drawBarriers(seconds);
  }

  private drawTrains(t: number) {
    const was = new Map<number, number>();
    const key = (d: Float32Array, i: number) => d[i] * 16 + d[i + 1];
    for (let i = 0; i < this.prev.length; i += TRAIN_STRIDE) was.set(key(this.prev, i), i);
    const count = this.curr.length / TRAIN_STRIDE;
    const meshes = [0, 1, 2, 3].map((k) => {
      const shape = () => carriageGeometry(k % 2 === 0, k > 1);
      const made = ensureInstances(this.trains, this.carriages[k], count, shape, this.material);
      made.castShadow = made.receiveShadow = true;
      this.carriages[k] = made;
      return made;
    });
    const at = [0, 0, 0, 0];
    const m = new THREE.Matrix4();
    for (let i = 0; i < this.curr.length; i += TRAIN_STRIDE) {
      const [, carriage, x1, y1, h1, last, town] = this.curr.subarray(i, i + TRAIN_STRIDE);
      const p = was.get(key(this.curr, i));
      const [x0, y0, h0] = p === undefined ? [x1, y1, h1] : this.prev.subarray(p + 2, p + 5);
      const turn = Math.atan2(Math.sin(h1 - h0), Math.cos(h1 - h0));
      const [x, y] = [x0 + (x1 - x0) * t, y0 + (y1 - y0) * t];
      const { x: ex0, y: ey0, z: ex1, w: ey1 } = this.edges;
      if (Math.max(ex0 - x, x - ex1, ey0 - y, y - ey1) > (FADE[0] + FADE[1]) / 2) continue;
      // Scene z is sim y, so a heading turns the other way; the last cab looks back.
      m.makeRotationY(-(h0 + turn * t) + (last ? Math.PI : 0)).setPosition(x, 0.06, y);
      const k = (carriage === 0 || last ? 0 : 1) + (town ? 2 : 0);
      meshes[k].setMatrixAt(at[k]++, m);
    }
    meshes.forEach((mesh, k) => {
      drawFirst(mesh, at[k]);
    });
  }

  private drawBarriers(seconds: number) {
    const b = this.barriers;
    const count = b.length / LEVEL_CROSSING_STRIDE;
    const sites = Array.from(b.filter((_, i) => i % LEVEL_CROSSING_STRIDE < 5)).join();
    if (sites !== this.sites) {
      this.sites = sites;
      this.down = Array.from({ length: count }, (_, i) => b[i * LEVEL_CROSSING_STRIDE + 5]);
      swap(this.lines, stopLines(b));
    }
    const make = (
      mesh: THREE.InstancedMesh | undefined,
      n: number,
      shape: () => THREE.BufferGeometry,
      material = this.material,
    ) => ensureInstances(this.group, mesh, n * count, shape, material);
    this.posts = make(this.posts, 2, barrierPost);
    this.arms = make(this.arms, 2, barrierArm);
    this.lamps = make(this.lamps, 4, barrierLamp, this.lamp);
    this.posts.castShadow = this.arms.castShadow = true;
    const [post, part] = [new THREE.Matrix4(), new THREE.Matrix4()];
    const [q, tilt] = [new THREE.Quaternion(), new THREE.Quaternion()];
    const X = new THREE.Vector3(1, 0, 0);
    for (let i = 0; i < count; i++) {
      const [x, y, heading, line, half, closed] = b.subarray(
        i * LEVEL_CROSSING_STRIDE,
        (i + 1) * LEVEL_CROSSING_STRIDE,
      );
      const step = Math.min(seconds / SWING_S, 1);
      this.down[i] = closed ? Math.min(this.down[i] + step, 1) : Math.max(this.down[i] - step, 0);
      const ease = this.down[i] * this.down[i] * (3 - 2 * this.down[i]);
      for (const way of [0, 1]) {
        const h = heading + way * Math.PI;
        const [ux, uy] = [Math.cos(h), Math.sin(h)];
        const [back, right] = [line - 1, half + 0.2];
        const p = new THREE.Vector3(x - ux * back + uy * right, 0, y - uy * back - ux * right);
        q.setFromAxisAngle(Y, -h);
        post.compose(p, q, new THREE.Vector3(1, 1, 1));
        const k = 2 * i + way;
        this.posts.setMatrixAt(k, part.copy(post));
        tilt.setFromAxisAngle(X, -UP * (1 - ease));
        part.compose(
          new THREE.Vector3(0, HINGE.y, -HINGE.z),
          tilt,
          new THREE.Vector3(1, 1, half - 0.3),
        );
        // A mirrored arm would show its inside; its stripes read the same from either end.
        part.multiply(new THREE.Matrix4().makeRotationY(Math.PI));
        this.arms.setMatrixAt(k, part.premultiply(post));
        for (const side of [0, 1]) {
          part.makeTranslation(0, LAMP.y, side ? LAMP.z : -LAMP.z).premultiply(post);
          this.lamps.setMatrixAt(2 * k + side, part);
          const on = closed && Math.floor(this.tick / 6) % 2 === side;
          this.lamps.setColorAt(2 * k + side, on ? LIT : DIM);
        }
      }
    }
    drawFirst(this.posts, 2 * count);
    drawFirst(this.arms, 2 * count);
    drawFirst(this.lamps, 4 * count);
  }
}

/** White lines where cars wait. */
function stopLines(b: Float32Array): THREE.BufferGeometry {
  const out: number[] = [];
  const white = new THREE.Color(0xebe8df);
  const colors: number[] = [];
  for (let i = 0; i < b.length; i += LEVEL_CROSSING_STRIDE) {
    const [x, y, heading, line, half] = b.subarray(i, i + LEVEL_CROSSING_STRIDE);
    for (const h of [heading, heading + Math.PI]) {
      const [ux, uy] = [Math.cos(h), Math.sin(h)];
      const at = (back: number, right: number) => [
        x - ux * back + uy * right,
        0,
        y - uy * back - ux * right,
      ];
      const [a, c] = [line, line + 0.45];
      const [l, r] = [0.25, half - PAVEMENT - 0.2];
      const [p, q, s, t] = [at(a, l), at(c, l), at(c, r), at(a, r)];
      // Wound to face up, in a scene whose z is turned over.
      out.push(...p, ...s, ...q, ...p, ...t, ...s);
      for (let k = 0; k < 6; k++) colors.push(white.r, white.g, white.b);
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.Float32BufferAttribute(out, 3));
  g.setAttribute('color', new THREE.Float32BufferAttribute(colors, 3));
  g.setAttribute(
    'normal',
    new THREE.Float32BufferAttribute(
      out.map((_, i) => (i % 3 === 1 ? 1 : 0)),
      3,
    ),
  );
  return g;
}

function swap(mesh: THREE.Mesh, geometry: THREE.BufferGeometry) {
  mesh.geometry.dispose();
  mesh.geometry = geometry;
  mesh.visible = geometry.getAttribute('position')?.count > 0;
}
