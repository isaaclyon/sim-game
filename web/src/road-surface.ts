// Roads as flat layers: sidewalks, the carriageway and lane paint, in that draw order. The
// city's era picks the surface (ADR 0059): a village's roads are dirt tracks with trodden
// verges and no paint, a town's are asphalt, all at once when the town arrives. Display only.
import * as THREE from 'three';
import { dropArraysOnUpload } from './building-kit/mesh.ts';
import { DIRT_ROADS, ROADS, SIDEWALK, VERGE } from './palette.ts';
import { Era } from './protocol.ts';
import { OUTSIDE_ROAD } from './protocol-designs.ts';
import { DividerLayer } from './road-dividers.ts';
import { buildRoadGeometry } from './road-geometry.ts';
import { buildRoadMarkings } from './road-markings.ts';

const SIDEWALK_WIDTH = 2;
const ASPHALT = ROADS.map((c) => new THREE.Color(c));
const DIRT = DIRT_ROADS.map((c) => new THREE.Color(c));

/** Metres past the map between which the road from outside fades from sight (ADR 0104). */
export const FADE = [800, 1330];
const FADE_PARS = `#include <common>
varying vec2 vGround;
uniform vec4 mapEdges;
float seen() {
  vec2 past = max(mapEdges.xy - vGround, vGround - mapEdges.zw);
  return 1.0 - smoothstep(${FADE[0].toFixed(1)}, ${FADE[1].toFixed(1)}, max(past.x, past.y));
}`;

/** Has a flat material fade past the map's `edges`, `sooner` than roads do if above 1. */
export function fadePastMap(material: THREE.Material, edges: THREE.Vector4, sooner = 1) {
  material.customProgramCacheKey = () => `road${sooner}`;
  material.onBeforeCompile = (shader) => {
    shader.uniforms.mapEdges = { value: edges };
    shader.vertexShader = shader.vertexShader
      .replace('#include <common>', '#include <common>\nvarying vec2 vGround;')
      .replace('#include <begin_vertex>', '#include <begin_vertex>\nvGround = position.xz;');
    shader.fragmentShader = shader.fragmentShader
      .replace('#include <common>', FADE_PARS)
      .replace(
        '#include <opaque_fragment>',
        `diffuseColor.a *= pow(seen(), ${sooner.toFixed(1)});\n#include <opaque_fragment>`,
      );
  };
}

export class RoadSurface {
  /** The map's `[x0, y0, x1, y1]`, past which roads fade. */
  private readonly edges = new THREE.Vector4(-1e6, -1e6, 1e6, 1e6);
  readonly group = new THREE.Group();
  private segments: Float32Array = new Float32Array();
  private era: Era = Era.Town;
  private readonly sidewalkMaterial = new THREE.MeshLambertMaterial({ color: SIDEWALK });
  private readonly sidewalks = this.layer(this.sidewalkMaterial, 3, 3);
  private readonly roads = this.layer(new THREE.MeshLambertMaterial({ vertexColors: true }), 4);
  private readonly markings = this.layer(new THREE.MeshLambertMaterial({ vertexColors: true }), 5);

  /** What stands between the lanes of the player's own designs. */
  private readonly dividers = new DividerLayer();

  private sites: Float32Array = new Float32Array();

  /** Where the map ends; a flat one too, though its `land` message has no `edges`. */
  setMap(bounds: readonly [number, number, number, number]) {
    this.edges.set(...bounds);
  }

  /** Update scenery only when crossings move, not when a lamp changes. */
  crossings(sites: Float32Array) {
    if (
      sites.length === this.sites.length &&
      sites.every((v, i) => i % 6 >= 4 || v === this.sites[i])
    )
      return false;
    this.sites = sites;
    this.paintLanes();
    return true;
  }
  constructor() {
    this.group.userData.season = 'road';
    this.dividers.group.userData.season = 'ground';
    this.group.add(this.dividers.group);
  }

  /** `segments` is `[ax, ay, bx, by, class]` per active rendered segment. */
  set(segments: Float32Array) {
    this.segments = segments;
    this.swap(this.sidewalks, buildRoadGeometry(segments, SIDEWALK_WIDTH));
    this.paintLanes();
    this.paint();
  }

  /** The centreline snapshot is enough to recover the GPU buffers. */
  restore() {
    this.set(this.segments);
  }

  /** Repaints every road for the city's era when it changes. */
  setEra(era: Era) {
    if (era === this.era) return;
    this.era = era;
    this.paintLanes();
    this.paint();
  }

  private paintLanes() {
    // In a village only the road from outside is painted.
    this.swap(this.markings, buildRoadMarkings(this.painted(), this.sites));
    this.dividers.set(this.segments, this.sites);
  }

  private paint() {
    const village = this.era === Era.Village;
    this.swap(this.roads, buildRoadGeometry(this.segments, 0, village ? DIRT : ASPHALT));
    this.sidewalkMaterial.color.set(village ? VERGE : SIDEWALK);
    this.dividers.group.visible = !village;
  }

  private painted(): Float32Array {
    if (this.era !== Era.Village) return this.segments;
    const out: number[] = [];
    for (let i = 0; i < this.segments.length; i += 5)
      if (this.segments[i + 4] === OUTSIDE_ROAD) out.push(...this.segments.subarray(i, i + 5));
    return new Float32Array(out);
  }

  private swap(mesh: THREE.Mesh, geometry: THREE.BufferGeometry) {
    geometry.computeBoundingSphere();
    dropArraysOnUpload(geometry);
    mesh.geometry.dispose();
    mesh.geometry = geometry;
  }

  /** A flat transparent-pass mesh drawn at `order`. The pavement, which lies under the asphalt too, fades
   * `sooner`: it would shine through that as a pale strip. */
  private layer(material: THREE.Material, order: number, sooner = 1): THREE.Mesh {
    Object.assign(material, { transparent: true, depthWrite: false });
    fadePastMap(material, this.edges, sooner);
    const mesh = new THREE.Mesh(new THREE.BufferGeometry(), material);
    mesh.receiveShadow = true;
    mesh.renderOrder = order;
    mesh.frustumCulled = false;
    this.group.add(mesh);
    return mesh;
  }
}
