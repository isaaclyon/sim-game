// Low-poly vehicle models (issue #29). Display only: a citizen's car model and paint come from
// a hash of its stable agent id, so the same citizen always drives the same car. Every model is
// at most 6 m long, so queues at the sim's 7 m front-to-front spacing never overlap.
//
// Models face +x, stand on y = 0 and are centred on the agent's position. Each has a `body`
// tinted per instance (paint, or speed in traffic view) and `trim` drawn in its own colours.
import * as THREE from 'three';
import { MeshBuilder } from './building-kit/mesh.ts';

export interface VehicleModel {
  name: string;
  /** Relative share of cars on the road. */
  weight: number;
  length: number;
  /** Where the middle of a tail light is: along the car, up, and to either side, metres. */
  tail: [number, number, number];
  body: () => THREE.BufferGeometry;
  trim: () => THREE.BufferGeometry;
  /** A painted two-box stand-in for cars far from the camera. */
  far: () => THREE.BufferGeometry;
}

const WHITE = new THREE.Color(0xffffff);
const GLASS = new THREE.Color(0x2c3640);
const TYRE = new THREE.Color(0x1d1f22);
const HEAD = new THREE.Color(0xf2ecd2);
const TAIL = new THREE.Color(0xb3322f);
const CARGO = new THREE.Color(0xeeeeea);
const HUB = new THREE.Color(0x9a9ea3);
/** The van's upper body: a raked windscreen over a short hood, then a flat roof. */
const VAN_UPPER: [number, number][] = [
  [-2.6, 1.22],
  [1.95, 1.22],
  [1.35, 2.27],
  [-2.55, 2.27],
  [-2.6, 2.2],
];

/** Common paint colours, roughly as often as they appear on real streets. */
export const PAINTS = [
  0xf2f2ee, 0xf2f2ee, 0xb9bec4, 0xb9bec4, 0x6b7077, 0x2a2d31, 0x2a2d31, 0x2f4a78, 0x9e2b2b,
  0x3d6b4f, 0xc9b48a, 0x6f9fc8, 0xd8762f,
].map((c) => new THREE.Color(c));

type Part = (mb: MeshBuilder, color: THREE.Color) => void;
type Pt = [number, number];

/** A box centred at `x` along the car and `z` across it. */
const box = (x: number, z: number, y0: number, sx: number, sy: number, sz: number): Part => {
  return (mb, color) => mb.box([x, z], y0, sx, sy, sz, 0, color);
};

/** A ring of `n` points of radius `r` around `c` in the side view (x along the car, y up). */
const ring = (c: Pt, r: number, n: number): Pt[] =>
  Array.from({ length: n }, (_, i) => {
    const a = ((i + 0.5) / n) * Math.PI * 2;
    return [c[0] + Math.cos(a) * r, c[1] + Math.sin(a) * r];
  });

/** Eight-sided tyres with a grey hub, at `±axle` metres from the centre, `track` wide. */
function wheels(mb: MeshBuilder, axle: number[], track: number, r = 0.34) {
  // The octagon's flat bottom edge, not a corner, rests on the road.
  const y = r * Math.cos(Math.PI / 8);
  for (const x of axle)
    for (const s of [-1, 1]) {
      mb.extrude(ring([x, y], r, 8), 0.13, (s * track) / 2, TYRE);
      // The hub is one flat face just outside the tyre; nobody sees its back.
      const z = s * (track / 2 + 0.135);
      const hub = ring([x, y], r * 0.5, 6);
      for (let i = 0; i < 6; i++) {
        const [p, q] = [hub[i], hub[(i + 1) % 6]];
        mb.tri([x, y, z], [p[0], p[1], z], [q[0], q[1], z], HUB, [0, 0, s]);
      }
    }
}

/** Head and tail lights on a body `length` long and `width` wide, at height `y`. */
function lights(mb: MeshBuilder, length: number, width: number, y: number) {
  for (const z of [-width / 2 + 0.3, width / 2 - 0.3]) {
    mb.glow.copy(HEAD);
    mb.box([length / 2, z], y, 0.06, 0.14, 0.34, 0, HEAD);
    mb.glow.copy(TAIL);
    mb.box([-length / 2, z], y, 0.06, 0.14, 0.34, 0, TAIL);
    mb.glow.set(0x000000);
  }
}

/**
 * The lower body from `x0` (rear) to `x1` (front), `base` to `top` high: rounded bumpers and a
 * hood that rises to the windscreen at `cowl`. The upper edges are bevelled inwards.
 */
function lowerBody(mb: MeshBuilder, x0: number, x1: number, w: number, base: number, top: number) {
  const shape: Pt[] = [
    [x0 + 0.1, base],
    [x1 - 0.15, base],
    [x1, base + 0.12],
    [x1, top - 0.18],
    [x1 - 0.18, top - 0.08],
    [x1 - 0.6, top],
    [x0 + 0.1, top],
    [x0, top - 0.1],
    [x0, base + 0.1],
  ];
  mb.extrude(shape, bevel(w / 2, top), 0, WHITE);
}

/** Half-width `hw` that narrows by 7 cm over the last 20 cm below `top`. */
const bevel = (hw: number, top: number) => (y: number) =>
  hw - 0.07 * Math.min(Math.max((y - top + 0.2) / 0.2, 0), 1);

/**
 * A glasshouse from `x0` to `x1` on top of the body at `y`, `h` tall: the windscreen leans back
 * by `front` metres, the rear window by `rear`, and the sides lean in. Glass goes to `glass`,
 * the painted roof to `roof`.
 */
function cabin(
  glass: MeshBuilder | null,
  roof: MeshBuilder | null,
  x: [number, number],
  w: number,
  y: number,
  h: number,
  [front, rear]: [number, number],
) {
  const [x0, x1] = x;
  const top = y + h;
  glass?.extrude(
    [
      [x0, y - 0.02],
      [x1, y - 0.02],
      [x1 - front, top],
      [x0 + rear, top],
    ],
    (yy) => w / 2 - (0.1 * (yy - y)) / h,
    0,
    GLASS,
  );
  roof?.extrude(
    [
      [x0 + rear - 0.03, top],
      [x1 - front + 0.03, top],
      [x1 - front - 0.04, top + 0.1],
      [x0 + rear + 0.06, top + 0.1],
    ],
    bevel(w / 2 - 0.08, top + 0.1),
    0,
    WHITE,
  );
}

/** Glass laid flat against the body edge from `a` to `b`, `hw` either side of the centre. */
function pane(mb: MeshBuilder, a: Pt, b: Pt, hw: number) {
  const len = Math.hypot(b[0] - a[0], b[1] - a[1]);
  const n: Pt = [((b[1] - a[1]) / len) * 0.03, (-(b[0] - a[0]) / len) * 0.03];
  mb.extrude([a, b, [b[0] + n[0], b[1] + n[1]], [a[0] + n[0], a[1] + n[1]]], hw, 0, GLASS);
}

/** The tail lights that `lights` draws with the same arguments. */
const tail = (length: number, width: number, y: number): [number, number, number] => [
  -length / 2,
  y + 0.07,
  width / 2 - 0.3,
];

/** Darkens the paint on the far model's upper box, so it still reads as glass and roof. */
const FAR_CABIN = new THREE.Color(0x5a5a5a);

/**
 * The far model: a body `length` by `width` up to `top`, and a darker box over `x = [x0, x1]` up
 * to `roof`. Painted like the body, about 24 triangles.
 */
function far(length: number, width: number, top: number, roof: number, [x0, x1]: number[]) {
  return () => {
    const mb = new MeshBuilder();
    mb.box([0, 0], 0.15, length, top - 0.15, width, 0, WHITE);
    mb.box([(x0 + x1) / 2, 0], top, x1 - x0, roof - top, width - 0.2, 0, FAR_CABIN);
    // Flat lamp pairs keep the distant model cheap (eight triangles).
    for (const side of [-1, 1]) {
      const x = side * (length / 2 + 0.02);
      mb.glow.copy(side > 0 ? HEAD : TAIL);
      for (const z of [-width / 2 + 0.3, width / 2 - 0.3])
        mb.quad(
          [x, top - 0.3, z - 0.17],
          [x, top - 0.3, z + 0.17],
          [x, top - 0.16, z + 0.17],
          [x, top - 0.16, z - 0.17],
          mb.glow,
          [side, 0, 0],
        );
    }
    mb.glow.set(0x000000);
    return mb.geometry();
  };
}

/**
 * A passenger car `length` by `width`: a body `bodyH` tall above the road, then a glasshouse over
 * `cabin = [centre, length]` whose windscreen and rear window lean by `rake = [front, rear]`.
 */
function car(
  length: number,
  width: number,
  bodyH: number,
  [c, len]: [number, number],
  axle: number,
  rake: [number, number],
) {
  const top = 0.3 + bodyH;
  const x: [number, number] = [c - len / 2, c + len / 2];
  return {
    tail: tail(length + 0.02, width, top - 0.32),
    body: () => {
      const mb = new MeshBuilder();
      lowerBody(mb, -length / 2, length / 2, width, 0.3, top);
      cabin(null, mb, x, width - 0.16, top, 0.46, rake);
      return mb.geometry();
    },
    trim: () => {
      const mb = new MeshBuilder();
      cabin(mb, null, x, width - 0.16, top, 0.46, rake);
      wheels(mb, [-axle, axle], width - 0.1);
      lights(mb, length + 0.02, width, top - 0.32);
      return mb.geometry();
    },
    far: far(length, width, top, top + 0.56, x),
  };
}

export const VEHICLES: VehicleModel[] = [
  {
    name: 'sedan',
    weight: 30,
    length: 4.6,
    ...car(4.6, 1.8, 0.62, [-0.15, 2.4], 1.45, [0.6, 0.5]),
  },
  {
    name: 'hatchback',
    weight: 25,
    length: 4,
    ...car(4, 1.75, 0.62, [-0.35, 2.3], 1.3, [0.6, 0.2]),
  },
  { name: 'suv', weight: 20, length: 4.7, ...car(4.7, 1.9, 0.8, [-0.35, 2.9], 1.5, [0.5, 0.12]) },
  {
    name: 'van',
    weight: 10,
    length: 5.2,
    tail: tail(5.22, 1.95, 0.85),
    body: () => {
      const mb = new MeshBuilder();
      lowerBody(mb, -2.6, 2.6, 1.95, 0.32, 1.22);
      mb.extrude(VAN_UPPER, bevel(0.95, 2.27), 0, WHITE);
      return mb.geometry();
    },
    trim: () => {
      const mb = new MeshBuilder();
      pane(mb, [1.9, 1.3], [1.45, 2.1], 0.82);
      box(0.5, 0, 1.5, 1.8, 0.42, 1.92)(mb, GLASS);
      wheels(mb, [-1.8, 1.7], 1.85, 0.36);
      lights(mb, 5.22, 1.95, 0.85);
      return mb.geometry();
    },
    far: far(5.2, 1.95, 1.22, 2.27, [-2.6, 1.65]),
  },
  {
    name: 'pickup',
    weight: 10,
    length: 5.4,
    tail: tail(5.42, 1.9, 0.76),
    body: () => {
      const mb = new MeshBuilder();
      lowerBody(mb, -2.7, 2.7, 1.9, 0.38, 1.08);
      cabin(null, mb, [-0.45, 1.55], 1.74, 1.08, 0.52, [0.45, 0.08]);
      // The open bed: two side walls and a tailgate.
      for (const z of [-0.83, 0.83]) box(-1.45, z, 1.08, 2.5, 0.4, 0.1)(mb, WHITE);
      box(-2.65, 0, 1.08, 0.1, 0.4, 1.76)(mb, WHITE);
      return mb.geometry();
    },
    trim: () => {
      const mb = new MeshBuilder();
      cabin(mb, null, [-0.45, 1.55], 1.74, 1.08, 0.52, [0.45, 0.08]);
      wheels(mb, [-1.8, 1.7], 1.8, 0.38);
      lights(mb, 5.42, 1.9, 0.76);
      return mb.geometry();
    },
    far: far(5.4, 1.9, 1.08, 1.7, [-0.45, 1.55]),
  },
  {
    name: 'box van',
    weight: 5,
    length: 6,
    tail: tail(6.02, 2, 0.8),
    // Only the cab is painted; the cargo box stays white, like a rental or delivery van.
    body: () => {
      const mb = new MeshBuilder();
      lowerBody(mb, 1.4, 3, 2, 0.4, 1.35);
      mb.extrude(
        [
          [1.4, 1.35],
          [2.4, 1.35],
          [2.1, 2.02],
          [1.4, 2.02],
        ],
        bevel(0.95, 2.02),
        0,
        WHITE,
      );
      return mb.geometry();
    },
    trim: () => {
      const mb = new MeshBuilder();
      pane(mb, [2.37, 1.42], [2.12, 1.97], 0.84);
      box(1.78, 0, 1.45, 0.5, 0.4, 1.92)(mb, GLASS);
      box(-0.8, 0, 0.5, 4.4, 2.5, 2.2)(mb, CARGO);
      box(0, 0, 0.38, 5.8, 0.14, 1.8)(mb, TYRE);
      wheels(mb, [-2, 2.2], 1.9, 0.4);
      lights(mb, 6.02, 2, 0.8);
      return mb.geometry();
    },
    // The cargo box stands in for the cabin, so it is drawn as tall as the real one.
    far: far(6, 2, 1.35, 3, [-3, 1.4]),
  },
];

/** Red, for the fire truck's paint. */
export const FIRE_RED = new THREE.Color(0xc0281f);
const CHROME = new THREE.Color(0xd5d8db);
const BEACON = new THREE.Color(0x3d7dff);

/** A fire truck (ADR 0053): a cab and a long locker body with a ladder on top. Not in the
 * citizens' mix (weight 0); the sim's fire-truck agents always draw with it. */
export const FIRE_TRUCK: VehicleModel = {
  name: 'fire truck',
  weight: 0,
  length: 6,
  tail: tail(6.02, 2.1, 0.9),
  body: () => {
    const mb = new MeshBuilder();
    lowerBody(mb, 1.2, 3, 2.1, 0.45, 1.5);
    box(1.75, 0, 1.5, 1.1, 0.75, 2.1)(mb, WHITE);
    box(-0.85, 0, 0.45, 4.3, 1.95, 2.2)(mb, WHITE);
    return mb.geometry();
  },
  trim: () => {
    const mb = new MeshBuilder();
    pane(mb, [2.98, 1.55], [2.6, 2.2], 0.9);
    box(1.75, 0, 1.65, 0.9, 0.45, 2.14)(mb, GLASS);
    for (const z of [-1.11, 1.11]) box(-0.85, z, 1.1, 4.1, 0.08, 0.02)(mb, CHROME);
    // The ladder: two rails and rungs along the roof.
    for (const z of [-0.45, 0.45]) box(-0.9, z, 2.42, 4.2, 0.1, 0.08)(mb, CHROME);
    for (let x = -2.8; x <= 1.1; x += 0.55) box(x, 0, 2.42, 0.06, 0.08, 0.9)(mb, CHROME);
    mb.glow.copy(BEACON);
    box(1.75, 0, 2.25, 0.25, 0.14, 1.4)(mb, BEACON);
    mb.glow.set(0x000000);
    box(0, 0, 0.42, 5.8, 0.14, 1.9)(mb, TYRE);
    wheels(mb, [-1.9, 2.1], 2, 0.45);
    lights(mb, 6.02, 2.1, 0.9);
    return mb.geometry();
  },
  far: far(6, 2.2, 1.5, 2.4, [-3, 1.3]),
};

/** Buses' paint: cream sides over a teal skirt. */
export const BUS_PAINT = new THREE.Color(0xf0e6cc);
const BUS_BAND = new THREE.Color(0x1f8a86);
const SIGN = new THREE.Color(0xf4b63f);

/** A city bus (ADR 0069), short enough for the sim's spacing between cars. Its doors are on
 * the kerb's side, -z. Weight 0: only the sim's buses draw with it. */
export const BUS: VehicleModel = {
  name: 'bus',
  weight: 0,
  length: 6.6,
  tail: tail(6.66, 2.3, 0.75),
  body: () => {
    const mb = new MeshBuilder();
    box(0, 0, 0.42, 6.6, 2.1, 2.4)(mb, WHITE);
    box(-0.05, 0, 2.52, 6.4, 0.3, 2.3)(mb, WHITE);
    return mb.geometry();
  },
  trim: () => {
    const mb = new MeshBuilder();
    box(0, 0, 0.36, 6.64, 0.62, 2.44)(mb, BUS_BAND);
    box(-0.25, 0, 1.4, 5.7, 0.85, 2.44)(mb, GLASS);
    // Posts between the windows.
    for (const x of [-1.9, -0.7, 0.5]) box(x, 0, 1.38, 0.14, 0.9, 2.46)(mb, WHITE);
    box(3.29, 0, 1.15, 0.05, 1.1, 2.1)(mb, GLASS);
    box(-3.29, 0, 1.5, 0.05, 0.7, 1.8)(mb, GLASS);
    for (const x of [-1.3, 2.1]) box(x, -1.2, 0.5, 1, 1.75, 0.07)(mb, GLASS);
    mb.glow.copy(SIGN);
    box(3.3, 0, 2.3, 0.05, 0.24, 1.5)(mb, SIGN);
    mb.glow.set(0x000000);
    box(0.4, 0, 2.82, 1.8, 0.2, 1.4)(mb, HUB);
    wheels(mb, [-1.9, 2.1], 2.3, 0.46);
    lights(mb, 6.66, 2.3, 0.75);
    return mb.geometry();
  },
  far: far(6.6, 2.4, 1.4, 2.8, [-3.3, 3.2]),
};

/** Hauliers' colours: stronger than most cars'. */
const TRUCK_PAINTS = [0xc8502c, 0x2f6fa8, 0x3f7d4e, 0xd9a02b, 0x7a3b52].map(
  (c) => new THREE.Color(c),
);

export const truckPaint = (agent: number) =>
  TRUCK_PAINTS[Math.floor(agentHash(agent, 3) * TRUCK_PAINTS.length)];

/** A goods truck (ADR 0106): a flat-nosed cab, a gap, and a tall ribbed box with the haulier's band. As
 * long as the sim's spacing allows, and the tallest thing on the road. */
export const GOODS_TRUCK: VehicleModel = {
  name: 'goods truck',
  weight: 0,
  length: 6.7,
  tail: tail(6.76, 2.2, 0.7),
  body: () => {
    const mb = new MeshBuilder();
    box(2.5, 0, 0.55, 1.7, 2.1, 2.3)(mb, WHITE);
    box(2.3, 0, 2.65, 1.1, 0.45, 2)(mb, WHITE);
    box(-0.95, 0, 1.7, 4.84, 0.6, 2.46)(mb, WHITE);
    return mb.geometry();
  },
  trim: () => {
    const mb = new MeshBuilder();
    box(3.34, 0, 1.6, 0.06, 0.85, 2.1)(mb, GLASS);
    for (const z of [-1.16, 1.16]) box(2.75, z, 1.6, 0.8, 0.75, 0.05)(mb, GLASS);
    box(-0.95, 0, 0.95, 4.8, 2.45, 2.4)(mb, CARGO);
    for (let x = -2.9; x <= 1.1; x += 0.8) box(x, 0, 0.98, 0.07, 2.35, 2.44)(mb, HUB);
    box(0, 0, 0.5, 6.4, 0.4, 1.5)(mb, TYRE);
    wheels(mb, [-2.4, -1.4, 2.4], 2.1, 0.48);
    lights(mb, 6.76, 2.2, 0.7);
    return mb.geometry();
  },
  far: far(6.7, 2.4, 1.2, 3.4, [-3.35, 1.45]),
};

/** Integer hash of an agent id to [0, 1); `salt` picks an independent choice. */
export function agentHash(agent: number, salt: number): number {
  let n = Math.imul(agent ^ (salt * 0x9e3779b9), 0x85ebca6b);
  n ^= n >>> 13;
  n = Math.imul(n, 0xc2b2ae35);
  n ^= n >>> 16;
  return (n >>> 0) / 4294967296;
}

const TOTAL = VEHICLES.reduce((sum, v) => sum + v.weight, 0);

/** The model index a citizen's car uses; stable for the agent id. */
export function vehicleModel(agent: number): number {
  let r = agentHash(agent, 1) * TOTAL;
  for (let i = 0; i < VEHICLES.length; i++) {
    r -= VEHICLES[i].weight;
    if (r < 0) return i;
  }
  return 0;
}

export function vehiclePaint(agent: number): THREE.Color {
  return PAINTS[Math.floor(agentHash(agent, 2) * PAINTS.length)];
}
