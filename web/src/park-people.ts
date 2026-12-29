// People in public spaces (ADR 0082, 0101). The sim says who is at which one; where they stand, sit
// or lie is made up here. They wear what they walk there in, but for bare arms and legs on a
// beach. Display only.
import * as THREE from 'three';
import { drawFirst, ensureInstances } from './instances.ts';
import { Pose, type Site, type Spot, settle, spotsOf } from './park-spots.ts';
import { ParkKind, VISITOR_STRIDE } from './protocol.ts';
import {
  FIGURE,
  hairOf,
  hairStyle,
  LIMBS,
  shirtOf,
  sizeOf,
  skinOf,
  trousersOf,
} from './walker-figure.ts';

type Part = keyof typeof FIGURE;
const PARTS = Object.keys(FIGURE) as Part[];
const CHILD_SCALE = 0.62;
/** People are too small to see with the camera this high, metres. */
const HIDDEN_FROM = 550;
const UP = new THREE.Vector3(0, 1, 0);
const Z = new THREE.Vector3(0, 0, 1);
/** How far legs and arms reach forward, radians, by pose and by what they sit on. */
const LIMB = { stand: [0, 0.06], bench: [1.15, 0.6], ground: [1.5, -0.45], lie: [0, 0.12] };
const HIP = LIMBS.leg.y;
/** Half a body's depth, which lying down is its height. */
const BACK = 0.13;

interface Person {
  id: number;
  figure: number;
  child: boolean;
}

export class ParkPeople {
  readonly group = new THREE.Group();
  private readonly material = new THREE.MeshLambertMaterial({
    vertexColors: true,
    flatShading: true,
  });
  private readonly meshes: Partial<Record<Part, THREE.InstancedMesh>> = {};
  private readonly plans = new Map<ParkKind, ReturnType<typeof spotsOf>>();
  private sites = new Map<number, Site>();
  private people: Uint32Array = new Uint32Array();
  /** Citizen to spot, per building. */
  private seated = new Map<number, Map<number, number>>();

  setSites(sites: Map<number, Site>) {
    this.sites = sites;
    this.draw();
  }

  /** `people` as in `visitors` in protocol-services.ts. */
  set(people: Uint32Array) {
    this.people = people;
    this.draw();
  }

  /** Call before each frame. */
  look(camera: THREE.Camera) {
    this.group.visible = camera.position.y < HIDDEN_FROM;
  }

  private draw() {
    const at = new Map<number, Person[]>();
    for (let i = 0; i < this.people.length; i += VISITOR_STRIDE) {
      const [building, id, figure, child] = this.people.subarray(i, i + VISITOR_STRIDE);
      if (!this.sites.has(building)) continue;
      const some = at.get(building) ?? [];
      some.push({ id, figure, child: child === 1 });
      at.set(building, some);
    }
    const all: [Person, Spot, Site][] = [];
    const seated = new Map<number, Map<number, number>>();
    for (const [building, people] of at) {
      const site = this.sites.get(building) as Site;
      const plan = this.plans.get(site.kind) ?? spotsOf(site.kind);
      this.plans.set(site.kind, plan);
      const spots = settle(people, plan, this.seated.get(building) ?? new Map());
      seated.set(building, spots);
      for (const p of people) {
        const spot = spots.get(p.id);
        if (spot !== undefined) all.push([p, plan.spots[spot], site]);
      }
    }
    this.seated = seated;
    this.place(all);
  }

  private place(all: [Person, Spot, Site][]) {
    const used = {} as Record<Part, number>;
    for (const p of PARTS) {
      used[p] = 0;
      const n = all.length * (p === 'leg' || p === 'arm' ? 2 : 1);
      if (!this.meshes[p] && !n) continue;
      const mesh = ensureInstances(this.group, this.meshes[p], n, FIGURE[p], this.material);
      mesh.castShadow = mesh.receiveShadow = true;
      this.meshes[p] = mesh;
    }
    const add = (p: Part, m: THREE.Matrix4, c: THREE.Color) => {
      const mesh = this.meshes[p] as THREE.InstancedMesh;
      mesh.setMatrixAt(used[p], m);
      mesh.setColorAt(used[p]++, c);
    };
    const [body, limb] = [new THREE.Matrix4(), new THREE.Matrix4()];
    for (const [person, spot, site] of all) {
      const { figure } = person;
      const pose = arrange(person, spot, site, body);
      const bare = site.kind === ParkKind.Beach;
      const [shirt, skin] = [shirtOf(figure), skinOf(figure)];
      add('torso', body, shirt);
      add('head', body, skin);
      const style = hairStyle(figure);
      if (style > 0) add(style === 1 ? 'hair' : 'longHair', body, hairOf(figure));
      for (const [k, p] of (['leg', 'arm'] as const).entries()) {
        const { y, z } = LIMBS[p];
        for (const side of z) {
          limb.makeRotationAxis(Z, pose[k]).setPosition(0, y, side).premultiply(body);
          add(p, limb, bare ? skin : p === 'leg' ? trousersOf(figure) : shirt);
        }
      }
    }
    for (const p of PARTS) {
      const mesh = this.meshes[p];
      if (mesh) drawFirst(mesh, used[p]);
    }
  }
}

/** Puts a person's body in `out`; the angles of their legs and arms. */
function arrange({ figure, child }: Person, spot: Spot, site: Site, out: THREE.Matrix4) {
  const [height, build] = sizeOf(figure);
  const small = child ? CHILD_SCALE : 1;
  const tall = height * small;
  const low = spot.y < 0.5;
  const lies = spot.pose === Pose.Lie;
  const sits = spot.pose === Pose.Sit;
  const y = lies ? spot.y + BACK * build * small : sits ? spot.y - (HIP - 0.08) * tall : spot.y;
  const [c, s] = [Math.cos(site.turn) * site.scale, Math.sin(site.turn) * site.scale];
  const at = new THREE.Vector3(
    site.x + spot.x * c + spot.z * s,
    y,
    site.y + spot.z * c - spot.x * s,
  );
  const turn = new THREE.Quaternion().setFromAxisAngle(UP, site.turn + spot.turn);
  // Onto their back, feet where they stood.
  if (lies) turn.multiply(new THREE.Quaternion().setFromAxisAngle(Z, Math.PI / 2));
  out.compose(at, turn, new THREE.Vector3(build * small, tall, build * small));
  return lies ? LIMB.lie : sits ? (low ? LIMB.ground : LIMB.bench) : LIMB.stand;
}
