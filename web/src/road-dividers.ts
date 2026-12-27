// What stands between the lanes of a road design (ADR 0084), display only: planted beds and
// medians a kerb high, and concrete barriers. Cars never touch them, so nothing here is a rule.
import * as THREE from 'three';
import { baysOf, standing } from './bay-places.ts';
import { dropArraysOnUpload } from './building-kit/mesh.ts';
import { MARKINGS } from './palette.ts';
import { StripKind } from './protocol-designs.ts';
import { wedge } from './road-bays.ts';
import { divides, lookOf } from './road-designs.ts';
import { type Pen, type Stands, traceRoads } from './road-lines.ts';

/** How high each stands, metres. */
const HEIGHT: Partial<Record<StripKind, number>> = {
  [StripKind.Trees]: 0.18,
  [StripKind.Median]: 0.18,
  [StripKind.Barrier]: 0.85,
  [StripKind.Platform]: 0.18,
};
/** People wait on islands this wide, and cross on a part too low to trip over: over the paint. */
const REFUGE = 1.2;
const LOW = 0.13;
/** Clear of the solid lines beside it. */
const SLACK = 0.02;
/** The kerb round a planted bed. */
const KERB = 0.15;
/** The pale edge of a platform. */
const EDGE = 0.35;
const TREE_STEP = 9;
/** No tree this close to where its bed ends. */
const TREE_CLEAR = 2;
const BED = new THREE.Color(MARKINGS.bed);
const STONE = new THREE.Color(MARKINGS.island);
const PAVING = new THREE.Color(MARKINGS.platform);

/** Blocks from `[ax, ay, bx, by, class]` per segment, facing out, with vertex colours. */
export function buildDividers(segments: Float32Array, sites?: Float32Array): THREE.BufferGeometry {
  const positions: number[] = [];
  const rgb: number[] = [];
  let height = 0;
  const face = (a: number[], b: number[], c: number[], d: number[], color: THREE.Color) => {
    for (const p of [a, b, c, c, b, d]) {
      positions.push(...p);
      rgb.push(color.r, color.g, color.b);
    }
  };
  const block = ([l0, l1, r0, r1]: number[][], color: THREE.Color) => {
    const up = ([x, z]: number[]) => [x, height, z];
    const down = ([x, z]: number[]) => [x, 0, z];
    face(up(l0), up(l1), up(r0), up(r1), color);
    face(down(l0), down(l1), up(l0), up(l1), STONE);
    face(up(r0), up(r1), down(r0), down(r1), STONE);
    face(down(r0), down(l0), up(r0), up(l0), STONE);
    face(down(l1), down(r1), up(l1), up(r1), STONE);
  };
  traceRoads(
    segments,
    block,
    (pen) => {
      const { cls, segment } = pen;
      const look = lookOf(cls);
      for (const s of look?.strips ?? []) {
        if (!look || !divides(s.kind) || s.kind === StripKind.Parking) continue;
        const bays = baysOf(segments, segment, look, s);
        const within = standing(bays);
        const solid = (o: number, w: number, color: THREE.Color, stands: Stands) =>
          pen.solid(o, w, color, stands, within);
        /** What is left beside each turn lane as it begins. */
        const ends = (inset: number, color: THREE.Color) => {
          for (const b of bays) {
            const corners = wedge(pen, s, b, inset);
            if (corners) block(corners, color);
          }
        };
        const [at, width] = [(s.left + s.right) / 2, s.left - s.right - 2 * SLACK];
        const island = s.kind === StripKind.Median || s.kind === StripKind.Platform;
        if (island && s.left - s.right >= REFUGE - 0.01) {
          height = LOW;
          solid(at, width, STONE, 'walked');
        }
        height = HEIGHT[s.kind] ?? 0;
        solid(at, width, STONE, true);
        ends(SLACK, STONE);
        if (s.kind === StripKind.Platform) {
          height += 0.01;
          solid(at, width - 2 * EDGE, PAVING, true);
        }
        if (s.kind !== StripKind.Trees) continue;
        height += 0.03;
        solid(at, width - 2 * KERB, BED, true);
        ends(SLACK + KERB, BED);
      }
    },
    sites,
  );
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  geometry.setAttribute('color', new THREE.Float32BufferAttribute(rgb, 3));
  geometry.computeVertexNormals();
  return geometry;
}

/** Where the trees of every planted bed stand, `[x, y]` each. */
export function bedTrees(segments: Float32Array): [number, number][] {
  const out: [number, number][] = [];
  const plant = ({ cls, segment, start, chain, from, to, point }: Pen) => {
    const look = lookOf(cls);
    for (const s of look?.strips ?? []) {
      if (!look || s.kind !== StripKind.Trees) continue;
      const [lo, hi] = standing(baysOf(segments, segment, look, s));
      const o = (s.left + s.right) / 2;
      for (let k = Math.ceil(start / TREE_STEP - 0.5); (k + 0.5) * TREE_STEP < chain; k++) {
        const along = (k + 0.5) * TREE_STEP - start;
        if (along - TREE_CLEAR < lo || along + TREE_CLEAR > hi) continue;
        const inside = (d: number) => along + d > from(o, true) && along + d < to(o, true);
        // On a curve the bed goes on past the ends of this piece.
        const [open, shut] = [from(o, true) > 1, to(o, true) < chain - start - 1];
        if ((!open || inside(-TREE_CLEAR)) && (!shut || inside(TREE_CLEAR)))
          out.push(point(along, o));
      }
    }
  };
  traceRoads(segments, () => {}, plant);
  return out;
}

export class DividerLayer {
  readonly group = new THREE.Group();
  private readonly mesh = new THREE.Mesh(
    new THREE.BufferGeometry(),
    // Drawn like the road's own layers, after its paint: lamplight then falls on it as well.
    new THREE.MeshLambertMaterial({ vertexColors: true, transparent: true, depthWrite: false }),
  );

  constructor() {
    this.mesh.castShadow = this.mesh.receiveShadow = true;
    this.mesh.renderOrder = 5.5;
    this.mesh.frustumCulled = false;
    this.mesh.visible = false;
    this.group.add(this.mesh);
  }

  set(segments: Float32Array, sites: Float32Array) {
    const geometry = buildDividers(segments, sites);
    this.mesh.visible = geometry.getAttribute('position').count > 0;
    geometry.computeBoundingSphere();
    dropArraysOnUpload(geometry);
    this.mesh.geometry.dispose();
    this.mesh.geometry = geometry;
  }
}
