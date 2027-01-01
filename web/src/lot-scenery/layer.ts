// Match packed snapshots spatially (neither is indexed by ID), then cache 256 m tiles.
import * as THREE from 'three';
import { dropArraysOnUpload, MeshBuilder } from '../building-kit/mesh.ts';
import { along, ccw, edge, type Pt } from '../building-kit/polygon.ts';
import { compactMaterial } from '../lighting.ts';
import type { Level, SceneDetail } from '../scene-detail.ts';
import type { Clearance } from '../scenery/clearance.ts';
import { Dissolve, gardenMaterial, release } from './dissolve.ts';
import { fenceMaterial, YardBuilder } from './fences.ts';
import { lotGeometry } from './geometry.ts';
import { type LandGrid, Lawns } from './lawn.ts';

const TILE = 256;
interface Tile {
  level: Level;
  extent: THREE.Box3;
  obstacleRevision: number;
  /** Care, building ID, driveway size, building and lot records in draw order. */
  records: Float32Array;
  group: THREE.Group;
  lawns?: Lawns;
  pending?: boolean;
  dissolve?: Dissolve;
}

export class LotLayer {
  readonly group = new THREE.Group();
  private readonly tiles = new Map<string, Tile>();
  private readonly clearance: Clearance;
  // Tiles use MeshBuilder's compact format.
  private readonly material = gardenMaterial(
    compactMaterial(new THREE.MeshLambertMaterial({ vertexColors: true })),
  );
  private readonly fences = gardenMaterial(fenceMaterial());
  private readonly groundMaterial = gardenMaterial(
    compactMaterial(
      new THREE.MeshLambertMaterial({ vertexColors: true, transparent: true, depthWrite: false }),
    ),
  );
  private buildings: Float32Array = new Float32Array();
  private looks: Int8Array = new Int8Array();
  private ids: Uint32Array = new Uint32Array();
  private stalls: Uint8Array = new Uint8Array();
  private animate = false;
  private drawnRevision = -1;

  constructor(clearance: Clearance) {
    this.clearance = clearance;
    this.group.userData.season = 'garden';
  }

  setBuildings(
    data: Float32Array,
    looks: Int8Array = new Int8Array(),
    animate = false,
    ids: Uint32Array = new Uint32Array(),
    stalls: Uint8Array = new Uint8Array(),
  ) {
    this.stalls = stalls;
    this.ids = ids;
    this.looks = looks;
    this.buildings = data;
    this.animate = animate;
    this.drawnRevision = -1;
  }

  setLooks(looks: Int8Array, animate: boolean) {
    this.animate = animate;
    if (animate && this.drawnRevision === this.clearance.revision) this.repaint(looks);
    else this.drawnRevision = -1;
    this.looks = looks;
  }

  /** Same sites, same packed order. Only the affected gardens need planting again.
   * Keep the stable ID in each tile: snapshots can skip parks and unmatched lots. */
  private repaint(looks: Int8Array) {
    const changed = new Map<number, number>();
    for (let i = 0; i < looks.length; i++)
      if (looks[i] !== this.looks[i]) changed.set(this.ids[i] ?? i, looks[i]);
    if (!changed.size) return;
    for (const tile of this.tiles.values()) {
      const data = tile.records;
      for (let o = 0; o < data.length; o = nextSite(data, o)) {
        const care = changed.get(data[o + 1]);
        if (care === undefined) continue;
        data[o] = care;
        if (tile.level !== 'out') tile.pending = true;
      }
    }
  }

  /** Coalesce roads, parks, lots and buildings from one worker edit before rebuilding. */
  update(view?: SceneDetail, now = performance.now() / 1000, land?: LandGrid, motion = true) {
    this.reindex(view);
    if (view) this.select(view, now);
    for (const tile of this.tiles.values()) tile.lawns?.update(land, now, motion);
  }

  private select(view: SceneDetail, now: number) {
    let planted = false;
    for (const tile of this.tiles.values()) {
      if (tile.dissolve?.update(now)) this.finish(tile);
      let next = view.level(tile.extent, tile.level, false);
      if (next === tile.level) {
        // A care-only change can wait behind a pan, or a different tile's planting.
        if (!planted && tile.pending && !tile.dissolve && view.canRefine()) {
          planted = true;
          const before = tile.group;
          tile.group = new THREE.Group();
          this.draw(tile, next);
          tile.dissolve = new Dissolve(before, tile.group, now);
        }
        continue;
      }
      // On a fast pan, lay down the right grass or paving immediately. A new
      // tile can wait a frame for fences just like one we zoomed in on.
      if (next === 'near' && !view.canRefine()) {
        if (tile.level === 'far') continue;
        next = 'far';
      }
      this.dispose(tile);
      this.draw(tile, next);
    }
  }

  private reindex(view?: SceneDetail) {
    const { revision, obstacleRevision, rings } = this.clearance;
    if (this.drawnRevision === revision) return;
    this.drawnRevision = revision;
    const sites = new Map<string, number[]>();
    const data = this.buildings;
    for (let o = 0, b = 0; o < data.length; b++, o += 6 + 2 * data[o + 5]) {
      if (data[o] === 12) continue;
      // Just inside the first edge works even for concave footprints whose centroid is outside.
      const e = edge(
        [
          [data[o + 6], data[o + 7]],
          [data[o + 8], data[o + 9]],
        ],
        0,
      );
      const lot = this.clearance.lotAt(...along(e, e.L / 2, -0.01));
      if (lot < 0) continue;
      const key = `${Math.floor(rings[lot + 1] / TILE)},${Math.floor(rings[lot + 2] / TILE)}`;
      const list = sites.get(key) ?? [];
      const id = this.ids[b] ?? b;
      list.push(this.looks[b] ?? 0, id, this.stalls[b] ?? 0);
      for (let i = o; i < o + 6 + 2 * data[o + 5]; i++) list.push(data[i]);
      for (let i = lot; i < lot + 1 + 2 * rings[lot]; i++) list.push(rings[i]);
      sites.set(key, list);
    }
    for (const [key, tile] of this.tiles) {
      if (!sites.has(key)) {
        this.dispose(tile);
        this.tiles.delete(key);
      }
    }
    for (const [key, list] of sites) {
      // Compare the original floats. Only expand polygons for a tile that changed.
      const old = this.tiles.get(key);
      if (
        old?.obstacleRevision === obstacleRevision &&
        old.records.length === list.length &&
        list.every((v, i) => old.records[i] === v)
      )
        continue;
      if (
        view &&
        this.animate &&
        old?.obstacleRevision === obstacleRevision &&
        old.level !== 'out' &&
        onlyGardens(old.records, list)
      ) {
        old.records = new Float32Array(list);
        old.pending = true;
        continue;
      }
      if (old) this.dispose(old);
      const extent = new THREE.Box3();
      const p = new THREE.Vector3();
      let at = 0;
      while (at < list.length) {
        at += 3;
        at += 6 + 2 * list[at + 5];
        const end = at + 1 + 2 * list[at];
        for (at++; at < end; at += 2) extent.expandByPoint(p.set(list[at], 0, list[at + 1]));
      }
      extent.expandByScalar(24);
      const tile: Tile = {
        extent,
        obstacleRevision,
        records: new Float32Array(list),
        level: 'out',
        group: new THREE.Group(),
      };
      this.tiles.set(key, tile);
      this.draw(tile, view?.level(extent, old?.level, false) ?? 'near');
    }
  }

  private draw(tile: Tile, level: Level) {
    tile.pending = false;
    tile.level = level;
    if (level === 'out') return;
    const list = tile.records;
    const props = new YardBuilder();
    const trees = new MeshBuilder({ compact: true });
    const lawns = new Lawns();
    tile.lawns = lawns;
    const ground = new MeshBuilder({ compact: true, far: level === 'far' });
    let o = 0;
    const outline = () => {
      const n = list[o++];
      const ring: Pt[] = [];
      for (let i = 0; i < n; i++, o += 2) ring.push([list[o], list[o + 1]]);
      return ring;
    };
    while (o < list.length) {
      const care = list[o++];
      const id = list[o++];
      const stalls = list[o++];
      const [zone, height, roof, front, era] = list.subarray(o, o + 5);
      o += 5;
      const building = { care, stalls, zone, height, roof, front, era, ring: outline() };
      lotGeometry(props, ccw(outline()), building, this.clearance, ground, lawns, id, trees);
    }
    const group = tile.group;
    const below = ground.geometry();
    dropArraysOnUpload(below);
    lawns.attach(below);
    const surface = new THREE.Mesh(below, this.groundMaterial);
    surface.receiveShadow = true;
    surface.renderOrder = -5; // Above terrain, below zones, sidewalks and roads.
    group.add(surface);
    if (level === 'near') {
      const above = props.geometry();
      dropArraysOnUpload(above);
      group.add(new THREE.Mesh(above, this.material));
      props.drawFences(group, this.fences);
    }
    const crowns = trees.geometry();
    if (crowns.getAttribute('position').count) {
      dropArraysOnUpload(crowns);
      const mesh = new THREE.Mesh(crowns, this.material);
      mesh.castShadow = mesh.receiveShadow = true;
      group.add(mesh);
    }
    this.group.add(group);
  }

  /** Rebuilds every tile, whose vertices only the GPU held, after a lost WebGL context. */
  restore() {
    for (const tile of this.tiles.values()) {
      this.dispose(tile);
      this.draw(tile, tile.level);
    }
  }

  private finish(tile: Tile) {
    tile.dissolve?.finish();
    tile.dissolve = undefined;
  }

  private dispose(tile: Tile) {
    this.finish(tile);
    tile.lawns = undefined;
    release(tile.group);
  }
}

function nextSite(data: Float32Array | number[], start: number) {
  const lot = start + 9 + 2 * data[start + 8];
  return lot + 1 + 2 * data[lot];
}

/** Does the tile still have exactly the same buildings and lots? Skip just the care byte
 * before each pair. Geometry changes must never leave a ghost beside a new road. */
function onlyGardens(before: Float32Array, after: number[]) {
  if (before.length !== after.length) return false;
  for (let o = 0; o < after.length; ) {
    const end = nextSite(after, o);
    for (o++; o < end; o++) if (before[o] !== after[o]) return false;
  }
  return true;
}
