// Agriculture (ADR 0114). The field state, crops, seasons and workers are the sim's;
// individual furrows, cattle and tractor passes are decorative.
import * as THREE from 'three';
import { MeshBuilder } from './building-kit/mesh.ts';
import type { Pt } from './building-kit/polygon.ts';
import { LEVEL } from './drape.ts';
import { liftAt } from './relief.ts';
import { type Field, fieldIndex } from './scenery/fields.ts';
import type { Card } from './ui/cards.ts';

const STRIDE = 16;
const crops = ['Grain', 'Vegetables', 'Pasture'];
const season = ['Ploughed', 'Sown', 'Growing', 'Ripe', 'Harvested'];
const soil = [0x96654b, 0xac7854, 0x90ab55, 0xe6bf59, 0xc5a76a];
const color = (c: number) => new THREE.Color(c);
const corners = (d: Float32Array, i: number) =>
  [8, 10, 12, 14].map((k) => [d[i + k], d[i + k + 1]]) as Field['corners'];
function frame([a, b, , d]: Field['corners']) {
  const x = b[0] - a[0],
    y = b[1] - a[1],
    u = d[0] - a[0],
    v = d[1] - a[1];
  return {
    w: Math.hypot(x, y),
    h: Math.hypot(u, v),
    turn: -Math.atan2(y, x),
    at: (s: number, t: number): Pt => [a[0] + x * s + u * t, a[1] + y * s + v * t],
  };
}
function tractor() {
  const m = new MeshBuilder();
  m.box([0, 0], 0.65, 3.6, 1, 1.65, 0, color(0xbf4327));
  m.box([-0.75, 0], 1.6, 1.65, 1.4, 1.6, 0, color(0x46616a));
  m.box([-0.75, 0], 3, 1.9, 0.2, 1.9, 0, color(0xffe6b1));
  for (const s of [-1, 1])
    for (const x of [-1, 1]) {
      const r = x < 0 ? 1 : 0.66;
      m.box([x, s * 0.96], 0, r * 1.8, r * 2, 0.54, 0, color(0x34302d));
      m.box([x, s * 1.25], r * 0.55, r * 0.9, r * 0.9, 0.08, 0, color(0xecc779));
    }
  return m.geometry();
}
function cow() {
  const m = new MeshBuilder();
  m.box([0, 0], 0.62, 1.9, 0.87, 0.8, 0, color(0xfff5d8));
  m.box([-0.2, 0], 0.86, 0.62, 0.65, 0.84, 0, color(0x473630));
  m.box([1, 0], 1, 0.65, 0.59, 0.62, 0, color(0x473630));
  for (const x of [-0.65, 0.65])
    for (const z of [-0.26, 0.26]) m.box([x, z], 0, 0.18, 0.7, 0.18, 0, color(0x463c36));
  return m.geometry();
}
export class Farmland {
  readonly group = new THREE.Group();
  private readonly mat = new THREE.MeshLambertMaterial({
    vertexColors: true,
    side: THREE.DoubleSide,
  });
  /** Snow lies on fields, not on what moves over them. */
  private readonly movers = this.mat.clone();
  private readonly paint = new THREE.MeshBasicMaterial({
    vertexColors: true,
    transparent: true,
    opacity: 0.68,
    depthWrite: false,
    side: THREE.DoubleSide,
  });
  private readonly hint = new THREE.Mesh(new THREE.BufferGeometry(), this.paint);
  private readonly rows = new THREE.Mesh(new THREE.BufferGeometry(), this.mat);
  private readonly machinery = new THREE.Group();
  private readonly cattle = cow();
  private readonly tractor = tractor();
  private readonly moves: ((now: number) => void)[] = [];
  data: Float32Array = new Float32Array();
  private readonly clearTrees: (inside: (x: number, y: number) => boolean) => void;
  constructor(clearTrees: Farmland['clearTrees']) {
    this.clearTrees = clearTrees;
    this.hint.visible = false;
    this.hint.renderOrder = 9;
    this.rows.userData.season = 'ground';
    this.machinery.userData = { ...LEVEL, season: 'bare' };
    this.group.add(this.rows, this.hint, this.machinery);
  }
  show(on: boolean) {
    this.hint.visible = on;
  }
  animate(now: number) {
    for (const move of this.moves) move(now);
  }
  private moving(f: ReturnType<typeof frame>, animal: boolean, k: number) {
    const mesh = new THREE.Mesh(animal ? this.cattle : this.tractor, this.movers);
    this.machinery.add(mesh);
    this.moves.push((now) => {
      const t = now / (animal ? 60 : 35) + k * 0.37;
      const s = 0.5 + 0.34 * Math.sin(t),
        row = animal ? 0.2 + 0.6 * ((k * 0.618) % 1) : 0.5 + 0.34 * Math.sin(t * 0.23);
      const [x, y] = f.at(s, row);
      mesh.position.set(x, liftAt(x, y) + 0.19, y);
      mesh.rotation.y = f.turn + (Math.cos(t) > 0 ? 0 : Math.PI);
    });
  }
  set(data: Float32Array) {
    const old = this.data;
    this.data = data;
    if (data.length === old.length && data.every((v, i) => i % STRIDE === 7 || v === old[i]))
      return;
    const areas: Field[] = [];
    const m = new MeshBuilder(),
      overlay = new MeshBuilder();
    this.moves.length = 0;
    this.machinery.clear();
    for (let i = 0; i < data.length; i += STRIDE) {
      const state = data[i];
      if (!state) continue;
      const ring = corners(data, i);
      const f = frame(ring);
      const { at, w, h, turn } = f;
      areas.push({ corners: ring, crop: 'fieldPlough', hedge: [] });
      const bed = [at(0.03, 0.03), at(0.97, 0.03), at(0.97, 0.97), at(0.03, 0.97)];
      const tint = color(
        data[i + 2] ? 0x55bcf2 : state === 3 ? 0x59d579 : state === 1 ? 0xb68155 : 0xffcf45,
      );
      overlay.poly(bed, 0.45, tint.multiplyScalar(0.55 + data[i + 1] / 200));
      if (state === 2) {
        m.poly(bed, 0.065, color([0xc3b97b, 0xb5b76a, 0x95ad63, 0xcaaa76][(i / STRIDE) % 4]));
        continue;
      }
      const crop = data[i + 5],
        stage = state === 1 ? 0 : data[i + 6];
      const pasture = crop === 2 && state === 3;
      const base = color(pasture ? 0x88a951 : crop === 1 && stage === 3 ? 0x628e41 : soil[stage]);
      m.poly(bed, 0.1, base);
      if (pasture) {
        for (const s of [0.05, 0.95]) {
          m.box(at(0.5, s), 0.9, w * 0.9, 0.14, 0.14, turn, color(0xbc996b));
          m.box(at(s, 0.5), 0.9, 0.14, 0.14, h * 0.9, turn, color(0xbc996b));
          for (let n = 0; n <= 16; n++) {
            const t = 0.05 + (0.9 * n) / 16;
            for (const p of [at(s, t), at(t, s)])
              m.box(p, 0, 0.25, 1.3, 0.25, turn, color(0x866243));
          }
        }
        for (let k = 0; k < 8; k++) this.moving(f, true, k);
        continue;
      }
      for (let j = 0; j < 16; j++) {
        const t = 0.065 + j * 0.058;
        m.poly(
          [at(0.04, t), at(0.96, t), at(0.96, t + 0.026), at(0.04, t + 0.026)],
          0.16,
          base.clone().multiplyScalar(0.78),
        );
      }
      if (stage === 4)
        for (let n = 0; n < 7; n++)
          m.box(at(0.2 + (n % 3) * 0.23, 0.17 + 0.1 * n), 0.2, 2, 1.45, 1.6, turn, color(0xf3d073));
      if (state === 3) this.moving(f, false, i / STRIDE);
    }
    for (const [mesh, builder] of [
      [this.rows, m],
      [this.hint, overlay],
    ] as const) {
      mesh.geometry.dispose();
      mesh.geometry = builder.geometry();
    }
    if (old.length !== data.length || data.some((v, i) => i % STRIDE === 0 && !!v !== !!old[i]))
      this.clearTrees(fieldIndex(areas));
  }
  describe(p: { x: number; z: number }) {
    const i = this.index(p);
    if (i < 0) return null;
    const d = this.data;
    const status = [
      'Needs preparation',
      `Ready in ${d[i + 7]}s at 1×`,
      'Prepared',
      crops[d[i + 5]],
    ][d[i]];
    return `${status} · ${d[i + 1]}% fertile${d[i + 2] ? ' · protected' : ''}`;
  }
  pick(p: THREE.Vector3 | null) {
    const i = p ? this.index(p) : -1;
    return i >= 0 && this.data[i] === 3
      ? { kind: 'building' as const, id: this.data[i + 3] }
      : null;
  }
  private index(p: { x: number; z: number }) {
    for (let i = 0; i < this.data.length; i += STRIDE) {
      const ring = corners(this.data, i);
      if (
        ring.every(([x, y], n) => {
          const [a, b] = ring[(n + 1) % 4];
          return (a - x) * (p.z - y) >= (b - y) * (p.x - x);
        })
      )
        return i;
    }
    return -1;
  }
  card(id: number, card: Card) {
    const lines: string[] = [];
    for (let i = 0; i < this.data.length; i += STRIDE) {
      const d = this.data;
      if (d[i] !== 3 || !(d[i + 3] === id || d[i + 4] === id)) continue;
      card.title = d[i + 4] === id ? 'Farmhouse' : 'Farm';
      const crop = d[i + 5];
      lines.push(
        `${crops[crop]} · ${crop === 2 ? 'Grazing' : season[d[i + 6]]} · ${d[i + 1]}% fertile${d[i + 2] ? ' · protected' : ''}`,
      );
    }
    if (lines.length) {
      card.facts.unshift(...lines.map((value, n): [string, string] => [`Field ${n + 1}`, value]));
    }
    return card;
  }
}
