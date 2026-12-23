// Bridges over the river (ADR 0074): what holds the road up, drawn in the river's opening, and
// railings beside it. The road itself is drawn by `RoadSurface` as anywhere else. The sim says
// where each bridge starts and ends. Display only.
import * as THREE from 'three';
import { MeshBuilder } from './building-kit/mesh.ts';
import { BRIDGES } from './palette.ts';
import { BRIDGE_STRIDE } from './protocol-land.ts';
import { roadHalfWidth } from './road-widths.ts';
import type { Clearance } from './scenery/clearance.ts';
import { IN_RIVER, WATER_Y } from './scenery/river-bed.ts';

/** `RoadSurface` draws a sidewalk this wide on both sides. */
const SIDEWALK = 2;
const DECK = [-1, -0.06] as const;
const BEAM_BOTTOM = -1.8;
/** Piers stand about this far apart, never this close to a bank. */
const PIER_STEP = 26;
const PIER_CLEAR = 12;
const POST_STEP = 3;
const RAIL_HEIGHT = 1.15;
/** Railings stand this far in from the deck's edge. */
const RAIL_INSET = 0.25;
/** The deck runs on under the banks, out of sight, so a slanting bank leaves no gap. */
const RUN_ON = 6;

type Look = (typeof BRIDGES)['village' | 'town'];

/** Places boxes along one bridge: `s` metres from its start, `t` to its left. */
class Span {
  readonly length: number;
  readonly half: number;
  private readonly a: [number, number];
  private readonly u: [number, number];

  constructor(data: Float32Array, i: number) {
    const [ax, ay, bx, by, cls] = data.subarray(i, i + BRIDGE_STRIDE);
    this.length = Math.hypot(bx - ax, by - ay);
    this.half = roadHalfWidth(cls) + SIDEWALK;
    this.a = [ax, ay];
    this.u = [(bx - ax) / this.length, (by - ay) / this.length];
  }

  at(s: number, t: number): [number, number] {
    const [[ax, ay], [ux, uy]] = [this.a, this.u];
    return [ax + ux * s - uy * t, ay + uy * s + ux * t];
  }

  /** A box centred on `(s, t)`, `long` along the bridge and `wide` across, from `low` to `high`. */
  box(
    mb: MeshBuilder,
    [s, t]: [number, number],
    [long, wide]: [number, number],
    [low, high]: readonly [number, number],
    color: THREE.Color,
  ) {
    const corner = (ds: number, dt: number, y: number): [number, number, number] => {
      const [x, z] = this.at(s + (ds * long) / 2, t + (dt * wide) / 2);
      return [x, y, z];
    };
    const [ux, uz] = this.u;
    const ring = [
      [-1, -1],
      [1, -1],
      [1, 1],
      [-1, 1],
    ];
    const out: [number, number, number][] = [
      [uz, 0, -ux],
      [ux, 0, uz],
      [-uz, 0, ux],
      [-ux, 0, -uz],
    ];
    for (const [i, [p, q]] of ring.entries()) {
      const [r, v] = ring[(i + 1) % 4];
      mb.quad(
        corner(p, q, low),
        corner(r, v, low),
        corner(r, v, high),
        corner(p, q, high),
        color,
        out[i],
      );
    }
    const top = ring.map(([p, q]) => corner(p, q, high));
    mb.quad(top[0], top[1], top[2], top[3], color, [0, 1, 0]);
  }
}

const spans = (bridges: Float32Array) =>
  Array.from(
    { length: bridges.length / BRIDGE_STRIDE },
    (_, k) => new Span(bridges, k * BRIDGE_STRIDE),
  ).filter((span) => span.length > 0);

/** Deck, beams and piers, down to the water. */
export function underGeometry(bridges: Float32Array, look: Look): THREE.BufferGeometry {
  const mb = new MeshBuilder();
  const [deck, beam] = [new THREE.Color(look.deck), new THREE.Color(look.beam)];
  const pier = new THREE.Color(look.pier);
  for (const span of spans(bridges)) {
    const { length, half } = span;
    const [middle, whole] = [length / 2, length + 2 * RUN_ON];
    span.box(mb, [middle, 0], [whole, 2 * half], DECK, deck);
    for (const t of [-1, 0, 1])
      span.box(mb, [middle, t * (half - 0.9)], [whole, 0.7], [BEAM_BOTTOM, DECK[0]], beam);
    const bays = Math.max(1, Math.round(length / PIER_STEP));
    for (let k = 1; k < bays; k++) {
      const s = (length * k) / bays;
      if (Math.min(s, length - s) < PIER_CLEAR) continue;
      span.box(mb, [s, 0], [1.5, 2 * half - 0.6], [BEAM_BOTTOM - 0.7, BEAM_BOTTOM], pier);
      for (const t of [-1, 1])
        span.box(mb, [s, t * (half - 2)], [1.3, 1.6], [WATER_Y + 0.4, BEAM_BOTTOM - 0.7], pier);
      span.box(mb, [s, 0], [2.4, 2 * half - 1], [WATER_Y, WATER_Y + 0.4], pier);
    }
  }
  return mb.geometry();
}

/** Railings, with a stouter post at each end. `free` says where a post may stand: not on a road
 * that starts right at the bank. */
export function railGeometry(
  bridges: Float32Array,
  look: Look,
  free: (x: number, y: number) => boolean = () => true,
): THREE.BufferGeometry {
  const mb = new MeshBuilder();
  const [rail, pillar] = [new THREE.Color(look.rail), new THREE.Color(look.pillar)];
  for (const span of spans(bridges)) {
    const bays = Math.max(1, Math.round(span.length / POST_STEP));
    const bay = span.length / bays;
    for (const side of [-1, 1]) {
      const t = side * (span.half - RAIL_INSET);
      const stands = Array.from({ length: bays + 1 }, (_, k) => free(...span.at(k * bay, t)));
      for (const [k, on] of stands.entries()) {
        if (!on) continue;
        const s = k * bay;
        const last = !stands[k - 1] || !stands[k + 1];
        if (last) span.box(mb, [s, t], [0.7, 0.7], [0, RAIL_HEIGHT + 0.35], pillar);
        else span.box(mb, [s, t], [0.18, 0.18], [0, RAIL_HEIGHT], rail);
        if (!stands[k + 1]) continue;
        const middle: [number, number] = [s + bay / 2, t];
        span.box(mb, middle, [bay, 0.24], [RAIL_HEIGHT - 0.14, RAIL_HEIGHT], rail);
        span.box(mb, middle, [bay, 0.1], [0.5, 0.62], rail);
      }
    }
  }
  return mb.geometry();
}

export class BridgeLayer {
  readonly group = new THREE.Group();
  private readonly clearance: Clearance;
  private bridges: Float32Array = new Float32Array();
  private village = false;
  private readonly under: THREE.Mesh;
  private readonly rails: THREE.Mesh;
  private readonly draft: THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>;

  /** `clearance` knows the roads; give it new ones before `set`. */
  constructor(clearance: Clearance) {
    this.clearance = clearance;
    const paint = { vertexColors: true };
    this.under = new THREE.Mesh(
      new THREE.BufferGeometry(),
      new THREE.MeshLambertMaterial({ ...paint, ...IN_RIVER }),
    );
    // After the river it stands in, before anything on the ground.
    this.under.renderOrder = -7;
    this.rails = new THREE.Mesh(new THREE.BufferGeometry(), new THREE.MeshLambertMaterial(paint));
    this.draft = new THREE.Mesh(
      new THREE.BufferGeometry(),
      new THREE.MeshBasicMaterial({ transparent: true, opacity: 0.75 }),
    );
    this.draft.renderOrder = 6;
    this.draft.visible = false;
    for (const mesh of [this.under, this.rails]) mesh.castShadow = mesh.receiveShadow = true;
    for (const mesh of [this.under, this.rails, this.draft]) {
      mesh.frustumCulled = false;
      this.group.add(mesh);
    }
  }

  /** `[ax, ay, bx, by, class]` per bridge, bank to bank. */
  set(bridges: Float32Array) {
    this.bridges = bridges;
    this.build();
  }

  /** A village's bridges are timber, a town's stone and steel. */
  setVillage(village: boolean) {
    if (village === this.village) return;
    this.village = village;
    this.build();
  }

  /** The bridges a drawn road would build, in the draft's colour; empty hides them. */
  setDraft(bridges: Float32Array, color: THREE.Color) {
    this.draft.visible = bridges.length > 0;
    this.draft.material.color.copy(color);
    swap(this.draft, railGeometry(bridges, BRIDGES.town));
  }

  private build() {
    const look = this.village ? BRIDGES.village : BRIDGES.town;
    // Its own road is this far off; anything nearer is another road.
    const own = SIDEWALK - RAIL_INSET - 0.01;
    const free = (x: number, y: number) => this.clearance.roadGap(x, y) > own;
    swap(this.under, underGeometry(this.bridges, look));
    swap(this.rails, railGeometry(this.bridges, look, free));
    this.under.visible = this.rails.visible = this.bridges.length > 0;
  }
}

function swap(mesh: THREE.Mesh, geometry: THREE.BufferGeometry) {
  mesh.geometry.dispose();
  mesh.geometry = geometry;
}
