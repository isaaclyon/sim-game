// Buildings drawn in square tiles, so growth rebuilds only the tiles whose buildings changed.
// A newly grown building rises on its own mesh inside scaffolding, in fresh pale materials,
// then joins its tile. The rise is display only: the sim placed the building whole (ADR 0027).
import * as THREE from 'three';
import { LEVEL } from '../drape.ts';
import type { Level, SceneDetail } from '../scene-detail.ts';
import { Paint } from './condition.ts';
import { buildBuildingGeometry } from './index.ts';
import { dropArraysOnUpload } from './mesh.ts';
import type { Region } from './parts.ts';
import type { Pt } from './polygon.ts';
import { buildScaffoldGeometry } from './scaffold.ts';
import { footing, standOnLand } from './stand.ts';
import type { Style } from './style.ts';

const TILE = 256;
/** How long a new building takes to rise, in seconds. */
export const RISE_SECONDS = 9.6;
/** Fresh concrete and render, blended out as the building tops out, on the bytes' sRGB scale. */
const UNFINISHED = new THREE.Color(0xe6dccb).getRGB({ r: 0, g: 0, b: 0 }, THREE.SRGBColorSpace);

const clamp01 = (x: number) => Math.min(Math.max(x, 0), 1);
/**
 * Heights as a share of full and the share of finished colour, `p` of the way through a rise:
 * the scaffold goes up first, the building climbs inside it, then the scaffold comes down.
 */
export function risePhase(p: number): { scaffold: number; building: number; paint: number } {
  const climb = clamp01((p - 0.1) / 0.75);
  return {
    scaffold: Math.min(clamp01(p / 0.12), clamp01((1 - p) / 0.08)),
    // Fast at first, easing into its full height.
    building: 1 - (1 - climb) ** 3,
    paint: THREE.MathUtils.smoothstep(p, 0.55, 0.95),
  };
}

interface Rising {
  mesh: THREE.Mesh;
  scaffold: THREE.Mesh;
  /** The kit's sRGB colours, restored as the scaffold tint fades. */
  colors: Float32Array;
  start: number;
}

interface Tile {
  paint?: Paint;
  level: Level;
  extent: THREE.Box3;
  hash: number;
  mesh: THREE.Mesh;
  ids: number[];
  /** The climate it is drawn for, so picking rebuilds what is on screen. */
  region: Region;
  /** The tile's snapshot records, kept to rebuild one building at a time for picking. */
  records: Float32Array;
  /** Per building, in `ids` order: where its record starts in `records`. */
  starts: number[];
  /** Per building: drawn bounds `[min x, y, z, max x, y, z]`, NaN when nothing is drawn. */
  bounds: Float32Array;
}

/** Each building's drawn bounds, from its triangle range, read before the GPU takes them. */
function drawnBounds(geometry: THREE.BufferGeometry): Float32Array {
  const p = geometry.getAttribute('position').array as Float32Array;
  const index = geometry.index?.array as Uint16Array | Uint32Array;
  const out = new Float32Array(geometry.groups.length * 6).fill(Number.NaN);
  geometry.groups.forEach(({ start, count }, b) => {
    if (count === 0) return;
    let [x0, y0, z0, x1, y1, z1] = [Infinity, Infinity, Infinity, -Infinity, -Infinity, -Infinity];
    for (let i = start; i < start + count; i++) {
      const v = index[i] * 3;
      const x = p[v];
      const y = p[v + 1];
      const z = p[v + 2];
      if (x < x0) x0 = x;
      if (x > x1) x1 = x;
      if (y < y0) y0 = y;
      if (y > y1) y1 = y;
      if (z < z0) z0 = z;
      if (z > z1) z1 = z;
    }
    out.set([x0, y0, z0, x1, y1, z1], b * 6);
  });
  return out;
}

export class BuildingLayer {
  onFinished?: (id: number) => void;
  readonly group = Object.assign(new THREE.Group(), { userData: LEVEL });
  private readonly tiles = new Map<string, Tile>();
  private readonly rising = new Map<number, Rising>();
  private readonly care = new Map<number, number>();
  private readonly changing = new Map<number, { from: number; to: number; start: number }>();
  private known = new Set<number>();
  private last?: { data: Float32Array; ids: Uint32Array };

  get layout() {
    return this.last;
  }

  private readonly material: THREE.Material;
  private readonly style?: Style;

  private readonly view?: SceneDetail;

  /** The map's climate, for designs that belong to it. Set it with the land, before the city's
   * buildings: the next `update` redraws every tile drawn for another one. */
  region: Region = 'temperate';

  /** Draws MeshBuilder's compact format, so a lit `material` needs `compactMaterial`. */
  constructor(material: THREE.Material, style?: Style, view?: SceneDetail) {
    this.view = view;
    this.material = material;
    this.style = style;
  }

  /** Picks actual roof and facade triangles, not their projection onto the ground. */
  pick(ray: THREE.Raycaster): number | null {
    return this.hit(ray)?.id ?? null;
  }

  /** As `pick`, with how far along the ray it is. */
  hit(ray: THREE.Raycaster): { distance: number; id: number } | null {
    this.group.updateWorldMatrix(true, true);
    let best: { distance: number; id: number } | null = null;
    for (const [id, r] of this.rising) {
      const hit = ray.intersectObjects([r.mesh, r.scaffold], false)[0];
      if (hit && (!best || hit.distance < best.distance)) best = { distance: hit.distance, id };
    }
    // Drawn tiles keep no vertices, so rebuild only the buildings whose bounds the ray enters,
    // nearest first, until the next one starts beyond the closest hit.
    const world = this.group.matrixWorld;
    const local = ray.ray.clone().applyMatrix4(world.clone().invert());
    const [box, at] = [new THREE.Box3(), new THREE.Vector3()];
    const candidates: { distance: number; tile: Tile; b: number }[] = [];
    for (const tile of this.tiles.values()) {
      if (tile.level === 'out') continue;
      const sphere = tile.mesh.geometry.boundingSphere;
      if (sphere && !local.intersectsSphere(sphere)) continue;
      for (let b = 0; b < tile.starts.length; b++) {
        if (Number.isNaN(tile.bounds[b * 6])) continue;
        // A centimetre of slack keeps rays grazing a box edge.
        box.min.fromArray(tile.bounds, b * 6).subScalar(0.01);
        box.max.fromArray(tile.bounds, b * 6 + 3).addScalar(0.01);
        if (local.intersectBox(box, at))
          candidates.push({ distance: at.applyMatrix4(world).distanceTo(ray.ray.origin), tile, b });
      }
    }
    candidates.sort((x, y) => x.distance - y.distance);
    const probe = new THREE.Mesh(undefined, this.material);
    probe.matrixWorld.copy(world);
    for (const { distance, tile, b } of candidates) {
      if (best && distance > best.distance) break;
      const o = tile.starts[b];
      const record = tile.records.subarray(o, o + 6 + 2 * tile.records[o + 5]);
      probe.geometry = standOnLand(
        buildBuildingGeometry(record, this.style, {
          far: tile.level === 'far',
          region: tile.region,
        }),
        record,
      );
      const hit = ray.intersectObject(probe, false)[0];
      probe.geometry.dispose();
      if (hit && (!best || hit.distance < best.distance))
        best = { distance: hit.distance, id: tile.ids[b] };
    }
    return best;
  }

  /** Rebuilds every tile, whose vertices only the GPU held, after a lost WebGL context. */
  restore() {
    for (const tile of this.tiles.values()) {
      this.group.remove(tile.mesh);
      tile.mesh.geometry.dispose();
      tile.mesh = this.tileMesh();
      this.draw(tile, tile.level);
    }
  }

  /**
   * Takes the whole `[zone, height, roof, front, era, n, x0, y0, …]` snapshot. With `now` (seconds),
   * IDs not seen in the previous snapshot rise from that time; without it they appear at once.
   */
  update(
    data: Float32Array,
    ids: Uint32Array,
    now: number | null = null,
    looks: Int8Array = new Int8Array(ids.length),
  ) {
    this.last = { data, ids };
    this.readLooks(ids, looks, now);
    const present = new Set(ids);
    // A new city can reuse a rising building's ID for a completely different site.
    for (const [id, r] of this.rising) if (now === null || !present.has(id)) this.settle(id, r);
    this.retile(data, ids, now);
    for (const id of this.known)
      if (!present.has(id)) {
        this.changing.delete(id);
        this.care.delete(id);
      }
    this.known = present;
  }

  /** The worker's paint-only snapshot is parallel to the last geometry, even during a rise. */
  setLooks(looks: Int8Array, now: number | null) {
    if (!this.last) return;
    this.readLooks(this.last.ids, looks, now);
    this.repaint();
  }

  private readLooks(ids: Uint32Array, looks: Int8Array, now: number | null) {
    if (now === null) this.changing.clear();
    for (let i = 0; i < ids.length; i++) {
      const id = ids[i];
      const from = this.care.get(id) ?? 0;
      const to = looks[i];
      if (this.changing.get(id)?.to === to) continue;
      if (now !== null && this.known.has(id) && from !== to)
        this.changing.set(id, { from, to, start: now });
      else {
        this.changing.delete(id);
        if (to === 0) this.care.delete(id);
        else this.care.set(id, to);
      }
    }
  }

  private retile(data: Float32Array, ids: Uint32Array, now: number | null) {
    const words = new Uint32Array(data.buffer, data.byteOffset, data.length);
    const records = new Map<string, { offset: number; id: number }[]>();
    for (let o = 0, i = 0; o < data.length; o += 6 + 2 * data[o + 5], i++) {
      // Schools and parks have their own models, drawn from `schools` and `parks`.
      if (data[o] === 7 || data[o] === 8 || data[o] === 12) continue;
      if (now !== null && !this.known.has(ids[i]) && !this.rising.has(ids[i]))
        this.rise(ids[i], data.subarray(o, o + 6 + 2 * data[o + 5]), now);
      // Rising buildings join their tile once they top out.
      if (this.rising.has(ids[i])) continue;
      // A building belongs to the tile holding its first footprint point.
      const key = `${Math.floor(data[o + 6] / TILE)},${Math.floor(data[o + 7] / TILE)}`;
      const list = records.get(key);
      const record = { offset: o, id: ids[i] };
      if (list) list.push(record);
      else records.set(key, [record]);
    }
    for (const [key, tile] of this.tiles)
      if (!records.has(key)) {
        this.group.remove(tile.mesh);
        tile.mesh.geometry.dispose();
        this.tiles.delete(key);
      }
    for (const [key, starts] of records) {
      // FNV-1a over the raw float bits of this tile's records, in snapshot order.
      let hash = 0x811c9dc5;
      let length = 0;
      for (const { offset: o } of starts) {
        const end = o + 6 + 2 * data[o + 5];
        length += end - o;
        for (let i = o; i < end; i++) hash = Math.imul(hash ^ words[i], 0x01000193);
      }
      const tile = this.tiles.get(key);
      const tileIds = starts.map((r) => r.id);
      if (tile) tile.ids = tileIds;
      if (tile?.hash === hash && tile.region === this.region) continue;
      const records = new Float32Array(length);
      const offsets: number[] = [];
      let at = 0;
      for (const { offset: o } of starts) {
        const record = data.subarray(o, o + 6 + 2 * data[o + 5]);
        offsets.push(at);
        records.set(record, at);
        at += record.length;
      }
      const extent = new THREE.Box3();
      const p = new THREE.Vector3();
      for (const o of offsets) {
        for (let j = o + 6; j < o + 6 + 2 * records[o + 5]; j += 2)
          extent.expandByPoint(p.set(records[j], 0, records[j + 1]));
        extent.max.y = Math.max(extent.max.y, records[o + 1]);
      }
      extent.expandByScalar(32); // Overhangs, roof slopes and chimneys.
      const next: Tile = {
        hash,
        mesh: tile?.mesh ?? this.tileMesh(),
        ids: tileIds,
        records,
        region: this.region,
        starts: offsets,
        extent,
        level: 'out',
        bounds: new Float32Array(),
      };
      this.tiles.set(key, next);
      this.draw(next, this.view?.level(extent, tile?.level) ?? 'near');
    }
    this.repaint();
  }

  select() {
    if (!this.view) return;
    for (const tile of this.tiles.values()) {
      const next = this.view.level(tile.extent, tile.level);
      if (next === tile.level) continue;
      if (next !== 'out' && tile.level !== 'out' && !this.view.canRefine()) continue;
      this.draw(tile, next);
    }
  }

  private tileMesh() {
    const mesh = new THREE.Mesh(undefined, this.material);
    mesh.castShadow = mesh.receiveShadow = true;
    this.group.add(mesh);
    return mesh;
  }

  private draw(tile: Tile, level: Level) {
    const mesh = tile.mesh;
    mesh.geometry.dispose();
    tile.level = level;
    tile.paint = undefined;
    mesh.visible = level !== 'out';
    if (level === 'out') {
      mesh.geometry = new THREE.BufferGeometry();
      tile.bounds = new Float32Array();
      return;
    }
    const ends: number[] = [];
    mesh.geometry = standOnLand(
      buildBuildingGeometry(tile.records, this.style, {
        ends,
        compact: true,
        far: level === 'far',
        region: tile.region,
      }),
      tile.records,
      tile.starts,
    );
    tile.bounds = drawnBounds(mesh.geometry);
    dropArraysOnUpload(mesh.geometry);
    tile.paint = new Paint(mesh.geometry, ends);
    this.tint(tile);
  }

  private tint(tile: Tile) {
    if (tile.paint)
      tile.ids.forEach((id, i) => {
        tile.paint?.set(i, this.care.get(id) ?? 0);
      });
  }

  private repaint() {
    for (const tile of this.tiles.values()) this.tint(tile);
  }

  /** Advances rising buildings to `now` (seconds); true while any is still rising. */
  animate(now: number): boolean {
    if (this.changing.size) {
      for (const [id, { start, from, to }] of this.changing) {
        const t = THREE.MathUtils.smoothstep(now - start, 0, 3);
        this.care.set(id, from + (to - from) * t);
        if (t === 1) this.changing.delete(id);
      }
      this.repaint();
    }
    let settled = false;
    for (const [id, r] of this.rising) {
      const p = clamp01((now - r.start) / RISE_SECONDS);
      if (p >= 1) {
        this.settle(id, r);
        this.onFinished?.(id);
        settled = true;
        continue;
      }
      const { scaffold, building, paint } = risePhase(p);
      r.scaffold.scale.y = Math.max(scaffold, 1e-3);
      r.mesh.scale.y = Math.max(building, 1e-3);
      const color = r.mesh.geometry.getAttribute('color') as THREE.InterleavedBufferAttribute;
      for (let i = 0; i < color.count; i++)
        color.setXYZ(
          i,
          UNFINISHED.r + (r.colors[3 * i] - UNFINISHED.r) * paint,
          UNFINISHED.g + (r.colors[3 * i + 1] - UNFINISHED.g) * paint,
          UNFINISHED.b + (r.colors[3 * i + 2] - UNFINISHED.b) * paint,
        );
      color.data.needsUpdate = true;
    }
    if (settled && this.last) this.retile(this.last.data, this.last.ids, null);
    return this.rising.size > 0;
  }

  private rise(id: number, record: Float32Array, now: number) {
    const geometry = standOnLand(
      buildBuildingGeometry(record, this.style, { compact: true, region: this.region }),
      record,
      [0],
      false,
    );
    const color = geometry.getAttribute('color');
    const colors = new Float32Array(color.count * 3);
    for (let i = 0; i < color.count; i++)
      colors.set([color.getX(i), color.getY(i), color.getZ(i)], 3 * i);
    // Nobody lives there yet: no lit windows until it joins its tile.
    geometry.deleteAttribute('nightEmission');
    geometry.deleteAttribute('lightOff');
    const mesh = new THREE.Mesh(geometry, this.material);
    mesh.castShadow = true;
    mesh.receiveShadow = true;
    mesh.scale.y = 1e-3;
    const ring: Pt[] = [];
    for (let i = 0; i < record[5]; i++) ring.push([record[6 + 2 * i], record[7 + 2 * i]]);
    const scaffold = new THREE.Mesh(buildScaffoldGeometry(ring, record[1]), this.material);
    scaffold.castShadow = true;
    scaffold.receiveShadow = true;
    scaffold.scale.y = 1e-3;
    mesh.position.y = scaffold.position.y = footing(record)[0];
    this.group.add(mesh, scaffold);
    this.rising.set(id, { mesh, scaffold, colors, start: now });
  }

  private settle(id: number, r: Rising) {
    this.group.remove(r.mesh, r.scaffold);
    r.mesh.geometry.dispose();
    r.scaffold.geometry.dispose();
    this.rising.delete(id);
  }
}
