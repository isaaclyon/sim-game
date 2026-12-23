// Match packed snapshots spatially (neither is indexed by ID), then cache 256 m tiles.
import * as THREE from 'three';
import { dropArraysOnUpload, MeshBuilder } from '../building-kit/mesh.ts';
import { along, ccw, edge, type Pt } from '../building-kit/polygon.ts';
import { compactMaterial } from '../lighting.ts';
import type { Level, SceneDetail } from '../scene-detail.ts';
import type { Clearance } from '../scenery/clearance.ts';
import { fenceMaterial, YardBuilder } from './fences.ts';
import { lotGeometry } from './geometry.ts';

const TILE = 256;
interface Tile {
  level: Level;
  extent: THREE.Box3;
  obstacleRevision: number;
  /** Packed pairs of building and lot, in draw order. */
  records: Float32Array;
  group: THREE.Group;
}

export class LotLayer {
  readonly group = new THREE.Group();
  private readonly tiles = new Map<string, Tile>();
  private readonly clearance: Clearance;
  // Tiles use MeshBuilder's compact format.
  private readonly material = compactMaterial(
    new THREE.MeshLambertMaterial({ vertexColors: true }),
  );
  private readonly fences = fenceMaterial();
  private readonly groundMaterial = compactMaterial(
    new THREE.MeshLambertMaterial({ vertexColors: true, transparent: true, depthWrite: false }),
  );
  private buildings: Float32Array = new Float32Array();
  private looks: Int8Array = new Int8Array();
  private drawnRevision = -1;

  constructor(clearance: Clearance) {
    this.clearance = clearance;
  }

  setBuildings(data: Float32Array, looks: Int8Array = new Int8Array()) {
    this.looks = looks;
    this.buildings = data;
    this.drawnRevision = -1;
  }

  /** Coalesce roads, parks, lots and buildings from one worker edit before rebuilding. */
  update(view?: SceneDetail) {
    this.reindex(view);
    if (!view) return;
    for (const tile of this.tiles.values()) {
      let next = view.level(tile.extent, tile.level, false);
      if (next === tile.level) continue;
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
      list.push(this.looks[b] ?? 0);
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
      if (old) this.dispose(old);
      const extent = new THREE.Box3();
      const p = new THREE.Vector3();
      let at = 0;
      while (at < list.length) {
        at++;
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
    tile.level = level;
    if (level === 'out') return;
    const list = tile.records;
    const props = new YardBuilder();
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
      const [zone, height, roof, front, era] = list.subarray(o, o + 5);
      o += 5;
      const building = { care, zone, height, roof, front, era, ring: outline() };
      lotGeometry(props, ccw(outline()), building, this.clearance, ground);
    }
    const group = tile.group;
    const below = ground.geometry();
    // Nothing reads lot scenery back, and restore() rebuilds it.
    dropArraysOnUpload(below);
    const surface = new THREE.Mesh(below, this.groundMaterial);
    surface.renderOrder = -5; // Above terrain, below zones, sidewalks and roads.
    group.add(surface);
    if (level === 'near') {
      const above = props.geometry();
      dropArraysOnUpload(above);
      group.add(new THREE.Mesh(above, this.material));
      props.drawFences(group, this.fences);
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

  private dispose(tile: Tile) {
    this.group.remove(tile.group);
    for (const mesh of tile.group.children) (mesh as THREE.Mesh).geometry.dispose();
    tile.group.clear();
  }
}
