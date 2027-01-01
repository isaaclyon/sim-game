// Tower cranes over tall building sites (ADR 0117): masts of stacked pieces, and arms that turn.
import * as THREE from 'three';
import { MeshBuilder, type V3 } from './mesh.ts';
import type { Pt } from './polygon.ts';

const YELLOW = new THREE.Color(0xe8b423);
const GREY = new THREE.Color(0x8d9296);
const DARK = new THREE.Color(0x3c3f42);
const LOAD = new THREE.Color(0xd8b078);
/** Metres: one piece of mast, its half width, and how far the arm reaches out and back. */
const PIECE = 3;
const HALF = 0.7;
const REACH = 24;
const BACK = 8;
/** How far the arm is over the roof. */
const CLEAR = 7;

export interface Crane {
  id: number;
  at: Pt;
  base: number;
  /** Of the building, metres. */
  height: number;
}

/** A thin bar from `a` to `b`. */
function bar(mb: MeshBuilder, a: V3, b: V3, w: number, col: THREE.Color) {
  const [dx, dy, dz] = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
  const flat = Math.hypot(dx, dz);
  const s: V3 = flat > 0.01 ? [(-dz / flat) * w, 0, (dx / flat) * w] : [w, 0, 0];
  const len = Math.hypot(flat, dy) || 1;
  const t: V3 = [
    ((s[1] * dz - s[2] * dy) / len) * 1,
    (s[2] * dx - s[0] * dz) / len,
    (s[0] * dy - s[1] * dx) / len,
  ];
  const corner = (p: V3, i: number, j: number): V3 => [
    p[0] + s[0] * i + t[0] * j,
    p[1] + s[1] * i + t[1] * j,
    p[2] + s[2] * i + t[2] * j,
  ];
  const sides: [number, number][] = [
    [1, 1],
    [-1, 1],
    [-1, -1],
    [1, -1],
  ];
  sides.forEach(([i, j], k) => {
    const [m, n] = sides[(k + 1) % 4];
    const out: V3 = [
      s[0] * (i + m) + t[0] * (j + n),
      s[1] * (i + m) + t[1] * (j + n),
      s[2] * (i + m) + t[2] * (j + n),
    ];
    mb.quad(corner(a, i, j), corner(b, i, j), corner(b, m, n), corner(a, m, n), col, out);
  });
}

function mastPiece(): THREE.BufferGeometry {
  const mb = new MeshBuilder({ compact: true });
  const legs: Pt[] = [
    [HALF, HALF],
    [-HALF, HALF],
    [-HALF, -HALF],
    [HALF, -HALF],
  ];
  legs.forEach(([x, z], i) => {
    const [u, w] = legs[(i + 1) % 4];
    bar(mb, [x, 0, z], [x, PIECE, z], 0.09, YELLOW);
    bar(mb, [x, 0, z], [u, PIECE, w], 0.05, YELLOW);
    bar(mb, [x, PIECE, z], [u, PIECE, w], 0.05, YELLOW);
  });
  return mb.geometry();
}

/** The arm with its cab, weights and load, turning about the origin. */
function arm(): THREE.BufferGeometry {
  const mb = new MeshBuilder({ compact: true });
  mb.box([0, 0], -0.2, 2, 0.6, 2, 0, DARK);
  mb.box([1.6, 1.3], 0, 1.6, 1.9, 1.3, 0, GREY);
  const peak: V3 = [0, 6, 0];
  for (const x of [-0.6, 0.6])
    for (const z of [-0.6, 0.6]) bar(mb, [x, 0.4, z], peak, 0.08, YELLOW);
  for (const z of [-0.5, 0.5]) {
    bar(mb, [0, 1, z], [REACH, 1, z], 0.08, YELLOW);
    bar(mb, [0, 1, z], [-BACK, 1, z], 0.1, YELLOW);
    for (let x = 0; x < REACH; x += 2) {
      bar(mb, [x, 1, z], [x + 1, 2.1, 0], 0.045, YELLOW);
      bar(mb, [x + 1, 2.1, 0], [x + 2, 1, z], 0.045, YELLOW);
    }
  }
  bar(mb, [1, 2.1, 0], [REACH - 1, 2.1, 0], 0.08, YELLOW);
  bar(mb, peak, [REACH * 0.7, 2.1, 0], 0.035, DARK);
  bar(mb, peak, [-BACK + 1, 1, 0], 0.035, DARK);
  mb.box([-BACK + 1, 0], -0.4, 2, 1.8, 1.4, 0, GREY);
  const out = REACH * 0.6;
  mb.box([out, 0], 0.7, 1, 0.3, 1.2, 0, DARK);
  bar(mb, [out, 0.7, 0], [out, -3.4, 0], 0.035, DARK);
  mb.box([out, 0], -3.9, 2.6, 0.45, 1, 0, LOAD);
  return mb.geometry();
}

export class CraneLayer {
  readonly group = new THREE.Group();
  private cranes: Crane[] = [];
  private masts: THREE.InstancedMesh;
  private arms: THREE.InstancedMesh;
  private readonly material: THREE.Material;
  private readonly place = new THREE.Matrix4();
  private still = false;

  constructor(material: THREE.Material) {
    this.material = material;
    this.masts = this.mesh(mastPiece(), 0);
    this.arms = this.mesh(arm(), 0);
  }

  private mesh(geometry: THREE.BufferGeometry, count: number) {
    const mesh = new THREE.InstancedMesh(geometry, this.material, count);
    mesh.castShadow = true;
    mesh.frustumCulled = false;
    mesh.visible = count > 0;
    this.group.add(mesh);
    return mesh;
  }

  private resized(old: THREE.InstancedMesh, count: number) {
    this.group.remove(old);
    old.dispose();
    return this.mesh(old.geometry, count);
  }

  set(cranes: Crane[]) {
    const same =
      cranes.length === this.cranes.length &&
      cranes.every(
        (c, i) =>
          c.id === this.cranes[i].id &&
          c.at[0] === this.cranes[i].at[0] &&
          c.at[1] === this.cranes[i].at[1],
      );
    if (same) return;
    this.cranes = cranes;
    this.still = false;
    const pieces = cranes.map((c) => Math.ceil((c.height + CLEAR) / PIECE));
    this.masts = this.resized(
      this.masts,
      pieces.reduce((a, b) => a + b, 0),
    );
    this.arms = this.resized(this.arms, cranes.length);
    let i = 0;
    cranes.forEach((c, k) => {
      for (let p = 0; p < pieces[k]; p++)
        this.masts.setMatrixAt(
          i++,
          this.place.makeTranslation(c.at[0], c.base + p * PIECE, c.at[1]),
        );
    });
  }

  /** Turns the arms; `now` in seconds, or null to hold them still. */
  animate(now: number | null) {
    if (!this.cranes.length || (now === null && this.still)) return;
    this.still = now === null;
    this.cranes.forEach((c, i) => {
      const t = (now ?? 0) * 0.16 + c.id * 2.4;
      // Turns, waits while the load goes up or down, and turns back.
      const angle = c.id * 1.9 + 1.5 * Math.tanh(2.5 * Math.sin(t));
      const top = Math.ceil((c.height + CLEAR) / PIECE) * PIECE;
      this.place.makeRotationY(angle).setPosition(c.at[0], c.base + top, c.at[1]);
      this.arms.setMatrixAt(i, this.place);
    });
    this.arms.instanceMatrix.needsUpdate = true;
  }
}
