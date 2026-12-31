// Small plans of the quarters for the build menu (ADR 0108): streets between ground in zone colours.
// Display only, in the coordinates of `picture-models.ts`.
import * as THREE from 'three';
import { mesh, Triangles } from '../overlay-mesh.ts';
import { ZONE_OVERLAY } from '../palette.ts';
import { Zone } from '../protocol.ts';
import { QuarterKind } from '../protocol-quarter.ts';

type Line = [number, number][];
interface Plan {
  /** What most of the ground is for, then patches of another use, as outlines. */
  ground: Zone;
  patches: [Zone, Line][];
  streets: Line[];
  half: number;
}

const [W, D] = [22, 15];
const EDGE: Line = [
  [-W, -D],
  [W, -D],
  [W, D],
  [-W, D],
  [-W, -D],
];

/** Part of a circle, from one angle to another in quarter turns. */
const arc = (x: number, y: number, r: number, from: number, to: number): Line =>
  Array.from({ length: 17 }, (_, i) => {
    const turn = ((from + ((to - from) * i) / 16) * Math.PI) / 2;
    return [x + r * Math.cos(turn), y + r * Math.sin(turn)];
  });

const PLANS: Record<QuarterKind, Plan> = {
  [QuarterKind.OldTown]: {
    ground: Zone.Townhouse,
    patches: [
      [
        Zone.Mixed,
        [
          [-10, -9],
          [9, -8],
          [11, 9],
          [-9, 8],
        ],
      ],
      [
        Zone.None,
        [
          [-4, -4],
          [5, -3],
          [4, 4],
          [-5, 3],
        ],
      ],
    ],
    streets: [
      [
        [-22, -5],
        [-4, -4],
        [5, -3],
        [22, -6],
      ],
      [
        [-22, 6],
        [-5, 3],
        [4, 4],
        [22, 3],
      ],
      [
        [-6, 15],
        [-5, 3],
        [-4, -4],
        [-7, -15],
      ],
      [
        [7, 15],
        [4, 4],
        [5, -3],
        [6, -15],
      ],
      [
        [-14, -5],
        [-13, 5],
        [-15, 15],
      ],
      [
        [14, -5],
        [15, -15],
      ],
      [
        [13, 4],
        [15, 15],
      ],
      [
        [-5, -10],
        [-22, -11],
      ],
    ],
    half: 0.8,
  },
  [QuarterKind.Neighborhood]: {
    ground: Zone.ResidentialLow,
    patches: [
      [
        Zone.CommercialLow,
        [
          [-3, -6],
          [5, -6],
          [5, 1],
          [-3, 1],
        ],
      ],
    ],
    streets: [
      [
        [-22, -7],
        [-12, -4],
        [0, -2.5],
        [12, -4],
        [22, -7],
      ],
      arc(-8, -3, 9, 0, 2),
      [[14, 6], ...arc(14, 3, 3, 1, 5)],
      [
        [14, 6],
        [14, 15],
      ],
      [
        [4, -2.5],
        [6, -9],
        [3, -15],
      ],
      [[-12, -4], ...arc(-13, -10, 2.6, 1, 5)],
      [
        [-8, 6],
        [-9, 15],
      ],
    ],
    half: 0.8,
  },
  [QuarterKind.IndustrialPark]: {
    ground: Zone.IndustrialLow,
    patches: [],
    streets: [
      [
        [-22, 0],
        [22, 0],
      ],
      [
        [-6, -15],
        [-6, 15],
      ],
      [
        [11, 0],
        [11, 15],
      ],
    ],
    half: 1.1,
  },
};

export function quarterModel(kind: QuarterKind): THREE.Object3D {
  const { ground, patches, streets, half } = PLANS[kind];
  const model = new THREE.Group();
  const layer = (y: number, fill: (out: Triangles) => void) => {
    const out = new Triangles();
    fill(out);
    const material = new THREE.MeshBasicMaterial({ vertexColors: true, side: THREE.DoubleSide });
    const m = mesh(material, 0, y);
    out.upload(m);
    m.visible = true;
    model.add(m);
  };
  const fill = (out: Triangles, ring: Line, zone: Zone) =>
    out.ring(ring.flat(), 0, ring.length, new THREE.Color(ZONE_OVERLAY[zone] ?? 0xcdd9b4));
  layer(0, (out) => fill(out, EDGE.slice(0, 4), ground));
  patches.forEach(([zone, ring], i) => {
    layer(0.1 + i / 10, (out) => fill(out, ring, zone));
  });
  const street = new THREE.Color(0x4a4e55);
  layer(0.4, (out) => {
    for (const line of [EDGE, ...streets])
      line.slice(1).forEach(([x, y], i) => {
        out.segment(line[i][0], line[i][1], x, y, half, street);
      });
  });
  return model;
}
