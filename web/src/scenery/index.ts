// Decorative land drawn under the city: ground, water, fields and trees. Wild scenery gives
// way to roads, zones and lots as they appear; it never changes what the sim does (issue #27).

import * as THREE from 'three';
import { dropArrayOnUpload, dropArraysOnUpload } from '../building-kit/mesh.ts';
import type { Region } from '../building-kit/parts.ts';
import { nearCrosswalk } from '../crosswalk-space.ts';
import { LEVEL, lift } from '../drape.ts';
import { Farmland } from '../farmland.ts';
import { WATER } from '../palette.ts';
import type { FromWorker } from '../protocol.ts';
import { type BeyondLand, type Climate, TEMPERATE } from '../protocol-land.ts';
import { hilly, setRelief } from '../relief.ts';
import { FADE } from '../road-surface.ts';
import type { SceneDetail } from '../scene-detail.ts';
import { biomeOf, regionOf } from './biome.ts';
import { setCactusGardens } from './cactus.ts';
import type { Clearance } from './clearance.ts';
import { Crags } from './crags.ts';
import { balesGeometry, stageOf } from './crops.ts';
import { type Field, samples } from './fields.ts';
import { hills } from './hills.ts';
import { Land } from './land.ts';
import { Past } from './past.ts';
import { River } from './river.ts';
import { riverMeshes, WATER_Y, wetMaterial } from './river-bed.ts';
import { Streams } from './streams.ts';
import { fieldsGeometry, type GroundChunk, groundChunks, groundMaterial } from './terrain.ts';
import {
  avenueTrees,
  Forest,
  plantedTrees,
  promenadeTrees,
  streetTrees,
  wildTrees,
} from './trees.ts';

/** Wild trees and fields keep this far from asphalt: a sidewalk plus a verge. */
const WILD_MARGIN = 5;
/** Street trees root in the ground, clear of the river and the ends of bridges. */
const BANK_MARGIN = 12;
const GROUND_CELL = 40;
/** The countryside reaches this much of the map's size past it. */
export const COUNTRYSIDE = 0.2;

type LandMessage = Extract<FromWorker, { type: 'land' }>;

export class Scenery {
  readonly group = new THREE.Group();
  private readonly clearance: Clearance;
  land?: Land;
  private ground?: { pending: GroundChunk[]; material: THREE.MeshLambertMaterial };
  private river: River | null = null;
  climate: Climate = TEMPERATE;
  /** When in the year the fields are, 0 to 4, or null where they stay as they are. */
  year: number | null = null;
  private open: Field[] = [];
  private stages = '';
  private bales?: THREE.Mesh;
  private reach = 0;
  private tails: Float32Array = new Float32Array();
  private edges: ArrayLike<number> = [];
  private wild: Float64Array = new Float64Array();
  private streams = new Streams();
  private past = new Past();
  private ways?: THREE.Mesh;
  private posts?: THREE.Mesh;
  private brooks?: THREE.Mesh;
  private mouths?: THREE.Mesh;
  private culverts?: THREE.Mesh;
  private crags?: Crags;
  private rocks?: THREE.Mesh;
  private fields?: THREE.Mesh;
  readonly farms = new Farmland((inside) => this.clearFarms(inside));
  private trees?: Forest;
  private drawnRevision = -1;
  private farmed: (x: number, y: number) => boolean = () => false;
  clearFarms(inside: (x: number, y: number) => boolean) {
    this.farmed = inside;
    this.drawnRevision = -1;
  }

  constructor(clearance: Clearance) {
    this.clearance = clearance;
  }

  /** Whether leaves and fields change with the seasons here. */
  get changes(): boolean {
    return !biomeOf(this.climate).desert;
  }

  /** Whose buildings join the ordinary ones here (ADR 0102). */
  get region(): Region {
    return regionOf(this.climate);
  }

  /**
   * Lays out the land once, over `[x0, y0, x1, y1]` in sim metres, with hills for `reach`
   * metres beyond.
   */
  setExtent(extent: [number, number, number, number], reach: number) {
    this.rebuild(extent, reach);
  }

  /** The sim's `land` message. */
  receive(land: LandMessage): River | null {
    const { river, edges, heights, climate, beyond, tails, streams, rocky, old } = land;
    this.past = new Past(old?.lines, old?.fields, edges);
    return this.setLand(river, edges, heights, climate, beyond, tails, streams, rocky);
  }

  /** The sim's rivers and heights, as in the `land` message; all empty for a flat map. Call
   * before `setExtent`. */
  setLand(
    rings: Float32Array,
    edges: Float32Array,
    heights: Int16Array = new Int16Array(),
    climate: Climate = TEMPERATE,
    beyond?: BeyondLand,
    tails: Float32Array = new Float32Array(),
    streams: Float32Array = new Float32Array(),
    rocky: Uint8Array = new Uint8Array(),
  ): River | null {
    const river = rings.length ? new River(rings, edges, beyond?.water, rocky) : null;
    this.river = river;
    this.climate = climate;
    this.tails = tails;
    this.edges = edges;
    this.streams = new Streams(streams);
    setCactusGardens(biomeOf(climate).desert);
    const margin = Math.max(edges[2] - edges[0], edges[3] - edges[1]) * COUNTRYSIDE + 200;
    setRelief(heights, edges, beyond, margin);
    return river;
  }

  private rebuild(extent: [number, number, number, number], reach: number, forest?: Forest) {
    // Removing a node doesn't release its WebGL buffers. A new city can replace
    // the whole countryside while keeping the same renderer.
    const materials = new Set<THREE.Material>();
    this.group.traverse((object) => {
      if (!(object instanceof THREE.Mesh)) return;
      if (object instanceof THREE.InstancedMesh) object.dispose();
      object.geometry.dispose();
      materials.add(object.material);
      if (object.customDepthMaterial) materials.add(object.customDepthMaterial);
    });
    for (const material of materials) material.dispose();
    this.group.clear();
    this.reach = reach;
    const biome = biomeOf(this.climate);
    const land = new Land(extent, this.river, biome, this.tails, this.streams, this.past);
    this.land = land;
    if (land.river?.seasBeyond().length) this.group.add(seaFloor(extent, reach));
    const outer = hills(land, reach, -11);
    outer.userData = LEVEL;
    this.group.add(outer);
    const material = new THREE.MeshLambertMaterial({ vertexColors: true, depthWrite: false });
    // Flat layers share the ground plane: no depth writes, drawn in this order before
    // anything else, so roads and the zone overlay cover them.
    const ground = groundMaterial(hilly() ? biome : null);
    if (hilly()) lift(ground, true);
    this.ground = {
      pending: [...groundChunks(land, hilly() ? 28 : GROUND_CELL)],
      material: ground,
    };
    if (land.river) this.group.add(...riverMeshes(land.river, -9, hilly(), biome.ground));
    // The extent and seed are enough to restore the hills, groves, ground and water.
    this.group.traverse((object) => {
      if (!(object instanceof THREE.Mesh)) return;
      dropArraysOnUpload(object.geometry);
      if (object instanceof THREE.InstancedMesh) {
        object.computeBoundingSphere();
        dropArrayOnUpload(object.instanceMatrix);
        if (object.instanceColor) dropArrayOnUpload(object.instanceColor);
      }
    });
    this.fields = flat(new THREE.BufferGeometry(), material, -8);
    this.ways = flat(new THREE.BufferGeometry(), material, -7.95);
    // Over the fields' tracks, and ending at the river's shore, which is drawn before.
    const stream = material.clone();
    stream.userData.season = 'bare';
    this.brooks = flat(new THREE.BufferGeometry(), stream, -7.9);
    this.mouths = flat(new THREE.BufferGeometry(), wetMaterial(), -8.5);
    this.mouths.userData = LEVEL;
    this.group.add(this.farms.group, this.fields, this.ways, this.brooks, this.mouths);
    this.crags = new Crags(land, this.tails);
    const stone = new THREE.MeshLambertMaterial({ vertexColors: true, flatShading: true });
    this.rocks = new THREE.Mesh(new THREE.BufferGeometry(), stone);
    this.rocks.castShadow = this.rocks.receiveShadow = true;
    this.rocks.userData = LEVEL;
    this.culverts = new THREE.Mesh(
      new THREE.BufferGeometry(),
      new THREE.MeshLambertMaterial({ vertexColors: true }),
    );
    this.culverts.receiveShadow = true;
    this.posts = new THREE.Mesh(
      new THREE.BufferGeometry(),
      new THREE.MeshLambertMaterial({ vertexColors: true }),
    );
    this.posts.castShadow = true;
    this.posts.userData = LEVEL;
    this.bales = new THREE.Mesh(
      new THREE.BufferGeometry(),
      new THREE.MeshLambertMaterial({ vertexColors: true }),
    );
    this.bales.castShadow = this.bales.receiveShadow = true;
    this.group.add(this.rocks, this.culverts, this.posts, this.bales);
    this.wild = wildTrees(land);
    this.trees = forest ?? new Forest(biome);
    this.group.add(this.trees.group);
    this.drawnRevision = -1;
  }

  /** Rebuild the GPU-only meshes on the next frame after context loss. */
  restore() {
    // Refill the same grove batches so cells in the transition band don't pop.
    if (this.land) this.rebuild(this.land.extent, this.reach, this.trees);
  }

  /** Whether a sim point is on the countryside rather than the hills around it. */
  covers(x: number, y: number): boolean {
    if (!this.land) return true;
    const [x0, y0, x1, y1] = this.land.extent;
    return x >= x0 && x <= x1 && y >= y0 && y <= y1;
  }

  /** Rebuilds what the latest roads, zones and lots cleared; call once per frame. */
  update(view?: SceneDetail, now = 0) {
    this.farms.animate(now);
    this.drawGround(view);
    this.reindex();
    this.farm();
    this.trees?.update(this.wild, view);
  }

  /** Never leave a hole on a camera jump. Keep completed patches until the town
   * changes, and spend spare frame time on at most one just beyond the view. */
  private drawGround(view?: SceneDetail) {
    if (!this.ground) return;
    const { pending, material } = this.ground;
    const build = (index: number) => {
      const [chunk] = pending.splice(index, 1);
      const geometry = chunk.build();
      if (!geometry) return;
      dropArraysOnUpload(geometry);
      const mesh = flat(geometry, material, -10);
      mesh.frustumCulled = true;
      // The material is already lifted and bounds already include heights.
      mesh.userData = LEVEL;
      this.group.add(mesh);
    };
    for (let i = pending.length - 1; i >= 0; i--)
      if (!view || view.seesGround(pending[i].bounds)) build(i);
    if (pending.length && view?.canRefine()) {
      const next = pending.findIndex((p) => view.seesGround(p.bounds, 256));
      if (next >= 0) build(next);
    }
  }

  /** Draws the fields again when any of them has come a stage further. */
  private farm() {
    const { open, year, land } = this;
    if (!land || !this.fields || !this.bales) return;
    // Looking over all of them some fifty times a season is often enough.
    const now = year === null ? null : Math.floor(year * 50) / 50;
    const stages = `:${now === null ? '' : open.map((f) => stageOf(f, now)).join()}`;
    if (stages === this.stages) return;
    this.stages = stages;
    const bales = balesGeometry(now === null ? [] : open, now ?? 0);
    this.bales.visible = bales.getAttribute('position').count > 0;
    for (const [mesh, geometry] of [
      [this.fields, fieldsGeometry(open, land.biome, now)],
      [this.bales, bales],
    ] as const) {
      mesh.geometry.dispose();
      mesh.geometry = geometry;
      if (geometry.getAttribute('position').count) geometry.computeBoundingSphere();
      dropArraysOnUpload(geometry);
    }
  }

  private sites: Float32Array = new Float32Array();
  crossings(sites: Float32Array) {
    this.sites = sites;
    this.drawnRevision = -1;
  }
  private reindex() {
    const c = this.clearance;
    if (
      this.drawnRevision === c.revision ||
      !this.land ||
      !this.trees ||
      !this.fields ||
      !this.brooks
    )
      return;
    this.drawnRevision = c.revision;
    const open = (x: number, y: number) => !c.blocked(x, y, WILD_MARGIN);
    // The sim draws the historical plots through Farmland, including when left fallow.
    this.open = this.land.fields.filter((f) => !f.core && samples(f).every(([x, y]) => open(x, y)));
    this.stages = '';
    const rocks = this.crags?.geometry((x, y, margin) => !c.blocked(x, y, margin));
    if (rocks && this.rocks) {
      this.rocks.geometry.dispose();
      this.rocks.geometry = rocks;
      this.rocks.visible = rocks.getAttribute('position').count > 0;
      dropArraysOnUpload(rocks);
    }
    const { land } = this;
    const [x0, y0, x1, y1] = Array.from(this.edges);
    // Where the road from outside has all but faded, there is nothing for a stream to go under.
    const paved = (x: number, y: number) =>
      c.paved(x, y) && Math.max(x0 - x, x - x1, y0 - y, y - y1) < (FADE[0] + FADE[1]) / 2;
    const drawn = land.streams.geometry(
      (x, y) => land.outside(x, y) < 0 && !paved(x, y) && !c.zoned(x, y) && !c.inLot(x, y),
      // Past the countryside there are none: they are lost from sight on the way there.
      (x, y) => Math.min(-land.outside(x, y) / 200, 1),
      this.river,
      land.biome.ground.grassDark,
    );
    const bare = (x: number, y: number) => !c.paved(x, y) && !c.zoned(x, y) && !c.inLot(x, y);
    for (const [mesh, geometry] of [
      [this.brooks, drawn.water],
      [this.mouths, drawn.mouths],
      [this.culverts, drawn.culverts],
      [this.ways, land.past.geometry(bare, land.biome, this.river)],
      [this.posts, land.past.posts(bare, this.river)],
    ] as const) {
      if (!mesh) continue;
      mesh.geometry.dispose();
      mesh.geometry = geometry;
      mesh.visible = geometry.getAttribute('position').count > 0;
      dropArraysOnUpload(geometry);
    }
    this.trees.index(
      [
        ...avenueTrees(c.segments, c),
        ...plantedTrees(c.segments),
        ...promenadeTrees(c.segments),
        ...streetTrees(c.segments, c),
      ].filter(
        ({ x, y }) =>
          (!this.river || this.river.distance(x, y) > BANK_MARGIN) &&
          !nearCrosswalk(this.sites, x, y),
      ),
      this.wild,
      (x, y) => open(x, y) && !this.farmed(x, y),
    );
  }
}

function flat(geometry: THREE.BufferGeometry, material: THREE.Material, order: number) {
  const mesh = new THREE.Mesh(geometry, material);
  mesh.receiveShadow = true;
  mesh.renderOrder = order;
  mesh.frustumCulled = false;
  return mesh;
}

/** The sea's colour under all else: between triangles of land and water a pixel here and there is left
 * open, and the sky or the far side of the sea's bed would show through as white specks. */
function seaFloor([x0, y0, x1, y1]: [number, number, number, number], reach: number): THREE.Mesh {
  const geometry = new THREE.PlaneGeometry(x1 - x0 + 2 * reach, y1 - y0 + 2 * reach);
  geometry.rotateX(-Math.PI / 2);
  geometry.translate((x0 + x1) / 2, 0, (y0 + y1) / 2);
  geometry.computeBoundingSphere();
  const material = new THREE.MeshLambertMaterial({
    color: WATER.deep,
    side: THREE.DoubleSide,
    // It hides the bed, but land level with it far off comes first.
    polygonOffset: true,
    polygonOffsetFactor: 2,
    polygonOffsetUnits: 32,
  });
  material.userData.season = 'bare';
  const mesh = flat(geometry, material, -12);
  mesh.position.y = WATER_Y;
  mesh.userData = LEVEL;
  return mesh;
}
