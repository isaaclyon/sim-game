// Match packed snapshots spatially (neither is indexed by ID), then cache 256 m tiles.
import * as THREE from 'three';
import { dropArraysOnUpload, MeshBuilder } from '../building-kit/mesh.ts';
import { along, ccw, edge, type Pt } from '../building-kit/polygon.ts';
import { compactMaterial } from '../lighting.ts';
import type { Clearance } from '../scenery/clearance.ts';
import { fenceMaterial, YardBuilder } from './fences.ts';
import { lotGeometry } from './geometry.ts';

const TILE = 256;
interface Tile {
  roadRevision: number;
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
  private drawnRevision = -1;

  constructor(clearance: Clearance) {
    this.clearance = clearance;
  }

  setBuildings(data: Float32Array) {
    this.buildings = data;
    this.drawnRevision = -1;
  }

  /** Coalesce roads, lots and buildings from one worker edit before rebuilding. */
  update() {
    const { revision, roadRevision, rings } = this.clearance;
    if (this.drawnRevision === revision) return;
    this.drawnRevision = revision;
    const sites = new Map<string, number[]>();
    const data = this.buildings;
    for (let o = 0; o < data.length; o += 6 + 2 * data[o + 5]) {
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
        old?.roadRevision === roadRevision &&
        old.records.length === list.length &&
        list.every((v, i) => old.records[i] === v)
      )
        continue;
      if (old) this.dispose(old);
      const props = new YardBuilder();
      const ground = new MeshBuilder({ compact: true });
      let o = 0;
      const outline = () => {
        const n = list[o++];
        const ring: Pt[] = [];
        for (let i = 0; i < n; i++, o += 2) ring.push([list[o], list[o + 1]]);
        return ring;
      };
      while (o < list.length) {
        const [zone, height, roof, front, era] = list.slice(o, o + 5);
        o += 5;
        const building = { zone, height, roof, front, era, ring: outline() };
        lotGeometry(props, ccw(outline()), building, this.clearance, ground);
      }
      const group = new THREE.Group();
      const [below, above] = [ground.geometry(), props.geometry()];
      // Nothing reads lot scenery back, and restore() rebuilds it.
      dropArraysOnUpload(below);
      dropArraysOnUpload(above);
      const surface = new THREE.Mesh(below, this.groundMaterial);
      surface.renderOrder = -5; // Above terrain, below zones, sidewalks and roads.
      group.add(surface, new THREE.Mesh(above, this.material));
      props.drawFences(group, this.fences);
      this.group.add(group);
      this.tiles.set(key, { roadRevision, records: new Float32Array(list), group });
    }
  }

  /** Rebuilds every tile, whose vertices only the GPU held, after a lost WebGL context. */
  restore() {
    for (const tile of this.tiles.values()) this.dispose(tile);
    this.tiles.clear();
    this.drawnRevision = -1;
    this.update();
  }

  private dispose(tile: Tile) {
    this.group.remove(tile.group);
    for (const mesh of tile.group.children) (mesh as THREE.Mesh).geometry.dispose();
  }
}
