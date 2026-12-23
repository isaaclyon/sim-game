// Traffic signals as instanced low-poly posts, one per signalised approach (display only).
// The sim gives `[x, y, heading, state]` beside the crossing, 6 m right of the road centreline.
// A post stands just behind that on the sidewalk, its head at the kerb facing oncoming drivers:
// hung over the lanes it would hide the crosswalk and whoever is on it from most views. Only
// the lamps the state calls for glow.
//
// Models face the direction of travel (+x); +z is the driver's left; they stand on y = 0.
import * as THREE from 'three';
import { MeshBuilder } from './building-kit/mesh.ts';
import { CrosswalkLayer } from './crosswalk-layer.ts';
import { drawFirst, ensureInstances } from './instances.ts';
import { movedPosts } from './road-crossings.ts';

const SIGNAL_STRIDE = 4;
/** How far right of its road's centreline the sim puts a signal (`SIGNAL_OFFSET`), metres. */
const SIDE = 6;
/** A moved post is known by where the sim put it, to within this many metres. */
const SAME = 1;
const STEEL = new THREE.Color(0x8d9196);
const HOUSING = new THREE.Color(0x2b2e33);
const BACKPLATE = new THREE.Color(0x1d1f23);
const WHITE = new THREE.Color(0xffffff);

/** Metres left of the sim's point: the post, the head on the road side of it, and the arrow. */
const POST_Z = -0.6;
const HEAD_Z = -0.1;
const ARROW_Z = 0.5;
const LAMP = 0.4;

type Lamp = 'red' | 'amber' | 'green' | 'arrow';

function geometry(build: (mb: MeshBuilder) => void): () => THREE.BufferGeometry {
  return () => {
    const mb = new MeshBuilder();
    build(mb);
    return mb.geometry();
  };
}

/** Lamp centres `[z, y]`, top to bottom, then the turn arrow beside the green lamp. */
const AT: Record<Lamp, [number, number]> = {
  red: [HEAD_Z, 4.1],
  amber: [HEAD_Z, 3.6],
  green: [HEAD_Z, 3.1],
  arrow: [ARROW_Z, 3.1],
};

/** Post, brackets, housings and visors: everything that does not light up. */
export const POLE = geometry((mb) => {
  mb.box([0, POST_Z], 0, 0.42, 0.25, 0.42, 0, STEEL);
  mb.box([0, POST_Z], 0, 0.18, 4.5, 0.18, 0, STEEL);
  for (const y of [2.95, 4.15]) mb.box([0, (POST_Z + HEAD_Z) / 2], y, 0.1, 0.1, 0.5, 0, STEEL);
  mb.box([0, HEAD_Z], 2.8, 0.4, 1.6, 0.54, 0, HOUSING);
  mb.box([0.22, HEAD_Z], 2.7, 0.04, 1.8, 0.78, 0, BACKPLATE);
  mb.box([0, ARROW_Z], 2.83, 0.4, 0.54, 0.54, 0, HOUSING);
  for (const [z, y] of Object.values(AT)) mb.box([-0.3, z], y + 0.2, 0.2, 0.04, 0.44, 0, HOUSING);
});

const lamp = (lit: number, dim: number) => ({
  lit: new THREE.Color(lit),
  dim: new THREE.Color(dim),
});
const SHADES: Record<Lamp, { lit: THREE.Color; dim: THREE.Color }> = {
  red: lamp(0xff3b30, 0x3f1a19),
  amber: lamp(0xffb020, 0x3d3019),
  green: lamp(0x35e07a, 0x173826),
  arrow: lamp(0x35e07a, 0x173826),
};

/** Each lamp's face, white so the instance colour decides lit or dim. */
export const LAMPS = Object.fromEntries(
  (Object.keys(AT) as Lamp[]).map((k) => {
    const [z, y] = AT[k];
    const face = geometry((mb) => mb.box([-0.22, z], y - LAMP / 2, 0.04, LAMP, LAMP, 0, WHITE));
    return [k, { geometry: face, ...SHADES[k] }];
  }),
) as Record<Lamp, { geometry: () => THREE.BufferGeometry; lit: THREE.Color; dim: THREE.Color }>;

/** Lamps lit for a signal state: 0 red, 1 green, 2 green plus the protected-left arrow. */
export function litLamps(state: number): Lamp[] {
  if (state === 1) return ['green'];
  if (state === 2) return ['green', 'arrow'];
  return ['red'];
}

export class SignalLayer {
  private poles?: THREE.InstancedMesh;
  private readonly lamps: Partial<Record<Lamp, THREE.InstancedMesh>> = {};
  private readonly poleMaterial = new THREE.MeshLambertMaterial({
    vertexColors: true,
    flatShading: true,
  });
  /** Unlit, so a glowing lamp keeps its colour on the shaded side of a street. */
  private readonly lampMaterial = new THREE.MeshBasicMaterial();
  private readonly matrix = new THREE.Matrix4();
  private readonly quat = new THREE.Quaternion();
  private readonly pos = new THREE.Vector3();
  private readonly scale = new THREE.Vector3(1, 1, 1);
  private readonly up = new THREE.Vector3(0, 1, 0);
  private readonly scene: THREE.Object3D;
  private moved: number[][] = [];
  /** `[sim x, sim y, x, y]` per signal. */
  private posts: number[][] = [];

  private readonly crossings: CrosswalkLayer;
  constructor(scene: THREE.Object3D) {
    this.scene = scene;
    this.crossings = new CrosswalkLayer(scene);
  }

  /** `segments` as for the roads: posts must keep off the asphalt of a road joining at a sharp
   * angle. */
  setRoads(segments: Float32Array) {
    this.moved = movedPosts(segments, SIDE);
    this.posts = [];
    this.crossings.setRoads(segments);
  }

  /** Where to draw signal `i`, worked out once for as long as the sim keeps it at `(x, y)`. */
  private post(i: number, x: number, y: number): number[] {
    const known = this.posts[i];
    if (known && known[0] === x && known[1] === y) return known;
    const to = this.moved.find(([mx, my]) => Math.hypot(mx - x, my - y) < SAME);
    this.posts[i] = to ? [x, y, to[2], to[3]] : [x, y, x, y];
    return this.posts[i];
  }

  /** `signals` is `[x, y, heading, state]` per signalised approach, at its stop line. */
  draw(signals: Float32Array, crosswalks: Float32Array) {
    this.crossings.draw(crosswalks);
    const count = signals.length / SIGNAL_STRIDE;
    this.poles = ensureInstances(this.scene, this.poles, count, POLE, this.poleMaterial);
    const kinds = Object.keys(LAMPS) as Lamp[];
    for (const k of kinds) {
      this.lamps[k] = ensureInstances(
        this.scene,
        this.lamps[k],
        count,
        LAMPS[k].geometry,
        this.lampMaterial,
      );
    }
    for (let i = 0; i < count; i++) {
      const o = i * SIGNAL_STRIDE;
      const [, , x, y] = this.post(i, signals[o], signals[o + 1]);
      this.pos.set(x, 0, y);
      // Local +z holds sim +y, so negate here; the scene reflects all positions and headings.
      this.quat.setFromAxisAngle(this.up, -signals[o + 2]);
      this.matrix.compose(this.pos, this.quat, this.scale);
      this.poles.setMatrixAt(i, this.matrix);
      const lit = litLamps(signals[o + 3]);
      for (const k of kinds) {
        const mesh = this.lamps[k] as THREE.InstancedMesh;
        mesh.setMatrixAt(i, this.matrix);
        mesh.setColorAt(i, lit.includes(k) ? LAMPS[k].lit : LAMPS[k].dim);
      }
    }
    for (const mesh of [this.poles, ...kinds.map((k) => this.lamps[k])]) {
      if (mesh) drawFirst(mesh, count);
    }
  }
}
