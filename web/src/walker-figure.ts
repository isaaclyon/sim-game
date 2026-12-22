// Low-poly walker figures with a simple walk cycle (issue #29). Display only: clothes and skin
// come from a hash of the stable agent id; the stride comes from how far the walker has moved,
// so figures stand still while waiting at signals and while the game is paused.
//
// Parts face +x and stand on y = 0. Legs and arms hang from a pivot at their origin, so one
// rotation about z swings them forward and back.
import * as THREE from 'three';
import { MeshBuilder } from './building-kit/mesh.ts';
import { agentHash } from './vehicle-models.ts';

const HIP = 0.9;
const SHOULDER = 1.42;
/** Metres travelled per full stride cycle, both legs. */
const STRIDE = 1.5;
/** Peak leg swing, radians; arms swing a little less. */
const SWING = 0.5;

const WHITE = new THREE.Color(0xffffff);
const SHOE = new THREE.Color(0x3a3a3a);
const LEGS = new THREE.Color(0x555555);

/** A cap over the crown and the back of the head. */
function shortHair(mb: MeshBuilder) {
  mb.cylinder([0, 0], SHOULDER + 0.28, 0.13, 0.1, 6, WHITE, 0.09);
  mb.box([-0.1, 0], SHOULDER + 0.16, 0.08, 0.14, 0.23, 0, WHITE);
}

export const SHIRTS = [
  0x3f6fb5, 0xc8423b, 0xe3b23c, 0x4f8f5b, 0xeeeeea, 0x2f3338, 0x8a5aa8, 0xd97a9a, 0x5aa3a8,
].map((c) => new THREE.Color(c));
export const TROUSERS = [0x2f3a52, 0x3a3a3e, 0x6b5a45, 0x24272b, 0x5d6f86].map(
  (c) => new THREE.Color(c),
);
export const SKIN = [0xf1d0b5, 0xe0b48f, 0xc68e64, 0x8d5a3b, 0x5e3a26].map(
  (c) => new THREE.Color(c),
);

const pick = (list: THREE.Color[], agent: number, salt: number) =>
  list[Math.floor(agentHash(agent, salt) * list.length)];

export const HAIR = [0x1d1a17, 0x1d1a17, 0x3b2a1e, 0x6b4a2e, 0xc9a35e, 0x9a9a96, 0x8e3f22].map(
  (c) => new THREE.Color(c),
);

export const shirtOf = (agent: number) => pick(SHIRTS, agent, 3);
export const hairOf = (agent: number) => pick(HAIR, agent, 7);

/** Hair style: 0 none, 1 short, 2 long. About one walker in nine is bald. */
export function hairStyle(agent: number): 0 | 1 | 2 {
  const r = agentHash(agent, 8);
  return r < 0.11 ? 0 : r < 0.6 ? 1 : 2;
}

/** `[height, build]` scales: heights within about +/-8%, builds within about +/-10%. */
export function sizeOf(agent: number): [number, number] {
  return [0.92 + agentHash(agent, 9) * 0.16, 0.9 + agentHash(agent, 10) * 0.2];
}
export const trousersOf = (agent: number) => pick(TROUSERS, agent, 4);
export const skinOf = (agent: number) => pick(SKIN, agent, 5);

const FRAME = new THREE.Color(0xffffff);
const RUBBER = new THREE.Color(0x1d1f22);
/** Metres a rider sits above where they would stand, and how far their legs and arms reach
 * forward, radians. */
export const RIDING = { lift: 0.14, legs: 0.42, pedal: 0.42, arms: 0.8, turn: 5.2 };

/** A bicycle under a rider, its frame tinted. Wheels are thin rings of flat pieces. */
export const BIKE = part((mb) => {
  const bar = (a: [number, number], b: [number, number], w: number, z = 0) => {
    const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    const n = w / 2 / Math.hypot(dx, dy);
    const [ox, oy] = [-dy * n, dx * n];
    mb.extrude(
      [
        [a[0] + ox, a[1] + oy],
        [a[0] - ox, a[1] - oy],
        [b[0] - ox, b[1] - oy],
        [b[0] + ox, b[1] + oy],
      ],
      w / 2,
      z,
      FRAME,
    );
  };
  for (const x of [-0.52, 0.52]) {
    const at = (k: number, r: number): [number, number] => {
      const a = (k / 10) * Math.PI * 2;
      return [x + Math.cos(a) * r, 0.34 + Math.sin(a) * r];
    };
    for (let k = 0; k < 10; k++)
      for (const s of [-1, 1]) {
        const v = (p: [number, number]): [number, number, number] => [p[0], p[1], s * 0.025];
        mb.quad(v(at(k, 0.34)), v(at(k + 1, 0.34)), v(at(k + 1, 0.27)), v(at(k, 0.27)), RUBBER, [
          0,
          0,
          s,
        ]);
      }
  }
  bar([-0.52, 0.34], [-0.18, 0.86], 0.045);
  bar([-0.52, 0.34], [-0.05, 0.32], 0.045);
  bar([-0.05, 0.32], [-0.2, 0.92], 0.05);
  bar([-0.05, 0.32], [0.36, 0.84], 0.05);
  bar([-0.17, 0.8], [0.36, 0.84], 0.05);
  bar([0.52, 0.34], [0.34, 1.02], 0.045);
  mb.box([-0.2, 0], 0.92, 0.26, 0.06, 0.14, 0, RUBBER);
  mb.box([0.34, 0], 1.02, 0.05, 0.05, 0.5, 0, RUBBER);
});

function part(build: (mb: MeshBuilder) => void): () => THREE.BufferGeometry {
  return () => {
    const mb = new MeshBuilder();
    build(mb);
    return mb.geometry();
  };
}

/** Geometry per part, all white so the instance colour is the part's colour. */
/** Bike paint, by rider. */
const BIKES = [0xc8423b, 0x2f4a78, 0x2a2d31, 0xe3b23c, 0x3d6b4f, 0xf2f2ee].map(
  (c) => new THREE.Color(c),
);
export const bikeOf = (agent: number) => pick(BIKES, agent, 11);

export const FIGURE = {
  torso: part((mb) => mb.box([0, 0], HIP, 0.24, SHOULDER - HIP + 0.06, 0.42, 0, WHITE)),
  head: part((mb) => {
    mb.box([0, 0], SHOULDER + 0.06, 0.08, 0.08, 0.08, 0, WHITE);
    mb.cylinder([0, 0], SHOULDER + 0.12, 0.12, 0.24, 6, WHITE, 0.105);
  }),
  hair: part(shortHair),
  longHair: part((mb) => {
    shortHair(mb);
    mb.box([-0.11, 0], SHOULDER - 0.04, 0.09, 0.32, 0.25, 0, WHITE);
  }),
  // The shoe is tinted dark, so the trouser colour multiplies down to near black.
  leg: part((mb) => {
    mb.box([0, 0], -HIP + 0.08, 0.16, HIP - 0.08, 0.15, 0, WHITE);
    mb.box([0.04, 0], -HIP, 0.25, 0.08, 0.15, 0, SHOE);
  }),
  arm: part((mb) => mb.box([0, 0], -0.6, 0.11, 0.6, 0.11, 0, WHITE)),
};

/**
 * A walker far from the camera: one block, tinted by the shirt, with darker legs. About 24
 * triangles instead of about 100.
 */
export const FAR_WALKER = part((mb) => {
  mb.box([0, 0], 0, 0.22, HIP, 0.3, 0, LEGS);
  mb.box([0, 0], HIP, 0.24, SHOULDER - HIP + 0.32, 0.42, 0, WHITE);
});

/** Where each limb pivots, across the body (z); legs at the hip, arms at the shoulder. */
export const LIMBS = {
  leg: { y: HIP, z: [-0.1, 0.1] },
  arm: { y: SHOULDER, z: [-0.27, 0.27] },
};

/**
 * Swing angles `[leg, arm]` for the left side; the right side is the negation. `walked` is
 * metres along the walker's heading, `moving` is 0 when standing and 1 at full pace.
 */
export function swing(walked: number, moving: number, agent: number): [number, number] {
  const phase = (walked / STRIDE + agentHash(agent, 6)) * Math.PI * 2;
  const leg = Math.sin(phase) * SWING * Math.min(Math.max(moving, 0), 1);
  return [leg, -leg * 0.8];
}

/** `swing` for a rider: legs go round with the wheels, arms hold still. */
export function pedal(ridden: number, moving: number): [number, number] {
  return [Math.sin((ridden / RIDING.turn) * Math.PI * 2) * RIDING.pedal * Math.min(moving, 1), 0];
}
