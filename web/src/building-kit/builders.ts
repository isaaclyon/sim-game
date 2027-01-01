// People at work on building sites (ADR 0117): in the pit, on the floors of the frame, then on the
// scaffolding. Display only, as the sim has no builders; each walks between two places and works at both.
import * as THREE from 'three';
import { drawFirst, ensureInstances } from '../instances.ts';
import { agentHash } from '../vehicle-models.ts';
import { FIGURE, LIMBS, SKIN, sizeOf, swing, TROUSERS } from '../walker-figure.ts';
import { MeshBuilder } from './mesh.ts';
import { along, edge, inside, type Pt } from './polygon.ts';
import { DECK, LIFT } from './scaffold.ts';
import { type SitePlan, stageOf } from './site-model.ts';

const VESTS = [0xe8762c, 0xc9d83a].map((c) => new THREE.Color(c));
const HATS = [0xf2c230, 0xf2f2ee, 0xe8762c].map((c) => new THREE.Color(c));
const WHITE = new THREE.Color(0xffffff);
/** Square metres of floor to a worker, the most at one site, and the most drawn in all. */
const ROOM = 70;
const CREW = 6;
const MOST = 240;
/** Metres a second they walk, and seconds they work at each end. */
const PACE = 1.1;
const WORK = 6;

/** Where someone goes back and forth, metres, and which way they face while they work. */
export interface Post {
  who: number;
  a: Pt;
  b: Pt;
  y: number;
  facing: number;
}

const towards = (d: Pt) => Math.atan2(-d[1], d[0]);

/** Who is where on a site that is `p` of the way. */
export function crew(plan: SitePlan, id: number, p: number): Post[] {
  const { ring, box, base, levels, frame, open } = plan;
  const posts: Post[] = [];
  const size = Math.min(CREW, 2 + Math.floor((4 * box.L * box.W) / ROOM));
  const { clad, lifts, decks } = stageOf(plan, p);
  const walls = open.flatMap((spans, i) => spans.map((span) => ({ e: edge(ring, i), span })));
  for (let k = 0; k < size; k++) {
    const who = id * CREW + k;
    const luck = (salt: number) => agentHash(who, 20 + salt);
    const up = Math.floor(lifts / LIFT);
    if (clad > 0 && walls.length) {
      const { e, span } = walls[Math.floor(luck(0) * walls.length)];
      const on = (u: number, out: number) => along(e, span[0] + (span[1] - span[0]) * u, out);
      // Most are on the scaffolding while it stands, the rest in front of the walls.
      const lift = up > 0 && k > 0 ? Math.max(1, up - Math.floor(luck(1) * 3)) : 0;
      const out = lift ? DECK : 1.2;
      const y = base + (lift ? lift * LIFT + 0.08 : 0.07);
      const [u, v] = [0.08 + luck(2) * 0.4, 0.55 + luck(3) * 0.37];
      posts.push({ who, a: on(u, out), b: on(v, out), y, facing: towards([-e.n[0], -e.n[1]]) });
      continue;
    }
    const spot = (s: number): Pt => {
      const [u, v] = [(luck(s) * 2 - 1) * 0.75, (luck(s + 1) * 2 - 1) * 0.75];
      return [
        box.c[0] + box.u[0] * box.L * u + box.v[0] * box.W * v,
        box.c[1] + box.u[1] * box.L * u + box.v[1] * box.W * v,
      ];
    };
    const [a, b] = [spot(4), spot(6)];
    if (!inside(a, ring) || !inside(b, ring)) continue;
    // Steel frames have beams but no floors.
    const level = frame === 'steel' ? 0 : Math.max(0, decks - (k % 2));
    const floor = p < 0.12 ? 0.07 : level ? levels[level] : 0.25;
    posts.push({ who, a, b, y: base + floor, facing: luck(8) * Math.PI * 2 });
  }
  return posts;
}

/** Where along their way someone is at `now` seconds: how far, whether they walk, and which way. */
export function round(length: number, now: number): { at: number; walks: boolean; back: boolean } {
  const walk = length / PACE;
  const t = now % (2 * (walk + WORK));
  const back = t >= walk + WORK;
  const s = back ? t - walk - WORK : t;
  const gone = Math.min(s, walk) * PACE;
  return { at: back ? length - gone : gone, walks: s < walk, back };
}

const hat = () => {
  const mb = new MeshBuilder();
  mb.cylinder([0, 0], 1.72, 0.19, 0.03, 8, WHITE, 0.18);
  mb.cylinder([0, 0], 1.74, 0.145, 0.12, 8, WHITE, 0.08);
  return mb.geometry();
};
const PARTS = { torso: FIGURE.torso, head: FIGURE.head, hat, leg: FIGURE.leg, arm: FIGURE.arm };
type Part = keyof typeof PARTS;
const NAMES = Object.keys(PARTS) as Part[];
const Z = new THREE.Vector3(0, 0, 1);

export class Builders {
  readonly group = new THREE.Group();
  private readonly material = new THREE.MeshLambertMaterial({ vertexColors: true });
  private readonly meshes: Partial<Record<Part, THREE.InstancedMesh>> = {};
  private readonly used = {} as Record<Part, number>;
  private readonly body = new THREE.Matrix4();
  private readonly limb = new THREE.Matrix4();
  private readonly size = new THREE.Matrix4();

  /** Draws them all at `now` seconds. */
  draw(posts: Post[], now: number) {
    const count = Math.min(posts.length, MOST);
    this.group.visible = count > 0;
    if (!count) return;
    for (const p of NAMES) {
      const n = count * (p === 'leg' || p === 'arm' ? 2 : 1);
      const mesh = ensureInstances(this.group, this.meshes[p], n, PARTS[p], this.material);
      mesh.castShadow = true;
      this.meshes[p] = mesh;
      this.used[p] = 0;
    }
    for (let i = 0; i < count; i++) this.person(posts[i], now);
    for (const p of NAMES) drawFirst(this.meshes[p] as THREE.InstancedMesh, this.used[p]);
  }

  private add(p: Part, m: THREE.Matrix4, c: THREE.Color) {
    const mesh = this.meshes[p] as THREE.InstancedMesh;
    mesh.setMatrixAt(this.used[p], m);
    mesh.setColorAt(this.used[p]++, c);
  }

  private person({ who, a, b, y, facing }: Post, now: number) {
    const way: Pt = [b[0] - a[0], b[1] - a[1]];
    const length = Math.hypot(way[0], way[1]);
    const { at, walks, back } = round(length, now + agentHash(who, 30) * 60);
    const u = length ? at / length : 0;
    const turn = walks ? towards(back ? [-way[0], -way[1]] : way) : facing;
    const [tall, wide] = sizeOf(who);
    const { body, limb } = this;
    body
      .makeRotationY(turn)
      .multiply(this.size.makeScale(wide, tall, wide))
      .setPosition(a[0] + way[0] * u, y, a[1] + way[1] * u);
    const pick = (list: THREE.Color[], salt: number) =>
      list[Math.floor(agentHash(who, salt) * list.length)];
    const [vest, skin, trousers] = [pick(VESTS, 31), pick(SKIN, 32), pick(TROUSERS, 33)];
    this.add('torso', body, vest);
    this.add('head', body, skin);
    this.add('hat', body, pick(HATS, 34));
    const [leg, arm] = walks ? swing(at, 1, who) : [0, 0];
    // One arm holds, the other hammers.
    const blow = 1.1 + 0.55 * Math.sin(now * 7 + who);
    for (const side of [0, 1]) {
      const back = side ? -1 : 1;
      limb.makeRotationAxis(Z, leg * back).setPosition(0, LIMBS.leg.y, LIMBS.leg.z[side]);
      this.add('leg', limb.premultiply(body), trousers);
      const angle = walks ? arm * back : side ? blow : 0.9;
      limb.makeRotationAxis(Z, angle).setPosition(0, LIMBS.arm.y, LIMBS.arm.z[side]);
      this.add('arm', limb.premultiply(body), vest);
    }
  }
}
