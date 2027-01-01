// Buildings under construction (ADR 0117). The sim says when each started and will open; the page
// works out how far it is and draws sites together, a tile at a time, when one of them has come on.
import * as THREE from 'three';
import { builderHours } from '../ambience.ts';
import { LEVEL } from '../drape.ts';
import type { BuildingMessage } from '../protocol.ts';
import type { Level, SceneDetail } from '../scene-detail.ts';
import { Builders, crew, type Post } from './builders.ts';
import { type Crane, CraneLayer } from './crane.ts';
import { MeshBuilder } from './mesh.ts';
import type { Region } from './parts.ts';
import type { Pt } from './polygon.ts';
import { craneSpot, drawSite, planSite, type SitePlan } from './site-model.ts';
import { Neighbours, openSpans } from './site-room.ts';
import type { Style } from './style.ts';

const TILE = 256;
/** Tiles redrawn in a frame, so a boom does not hold up the picture. */
const A_FRAME = 2;
/** Metres within which tall sites share a crane. */
const SHARED = 32;

interface Site {
  plan: SitePlan;
  tile: string;
  from: number;
  until: number;
  step: number;
  crew: Post[];
  crane: Pt | null;
}

interface Tile {
  ids: number[];
  mesh: THREE.Mesh;
  extent: THREE.Box3;
  level: Level;
  stale: boolean;
}

type Layout = Extract<BuildingMessage, { paintOnly: false }>;

/** A building's record in the snapshot takes this many floats. */
const length = (data: Float32Array, o: number) => 6 + 2 * data[o + 5];

export class SiteLayer {
  /** Sites stand on the land by themselves, as buildings do. */
  readonly group = Object.assign(new THREE.Group(), { userData: LEVEL });
  onFinished?: (id: number) => void;
  /** The climate new sites are planned for. */
  region: Region = 'temperate';
  private readonly sites = new Map<number, Site>();
  private readonly tiles = new Map<string, Tile>();
  private readonly cranes: CraneLayer;
  private readonly builders = new Builders();
  private working = true;
  private readonly material: THREE.Material;
  private readonly style?: Style;
  private readonly view?: SceneDetail;
  /** Which buildings of the last whole snapshot are finished. */
  private kept: boolean[] = [];
  private tick = 0;

  constructor(material: THREE.Material, style?: Style, view?: SceneDetail) {
    this.material = material;
    this.style = style;
    this.view = view;
    this.cranes = new CraneLayer(material);
    this.group.add(this.cranes.group, this.builders.group);
  }

  /** Takes the sites out of a snapshot and returns the rest of it. `grown` is false for a city just opened. */
  split(message: Layout, grown: boolean): Layout {
    const { data, ids, looks, stalls, sites } = message;
    if (!grown) this.clear();
    const works = new Map<number, [number, number]>();
    for (let i = 0; i < sites.length; i += 3) works.set(sites[i], [sites[i + 1], sites[i + 2]]);
    const standing = new Set<number>();
    this.kept = [];
    let size = 0;
    for (let o = 0, i = 0; o < data.length; o += length(data, o), i++) {
      const at = works.get(ids[i]);
      this.kept.push(!at);
      if (at) this.add(ids[i], data.subarray(o, o + length(data, o)), at);
      else {
        standing.add(ids[i]);
        size += length(data, o);
      }
    }
    for (const id of this.sites.keys()) {
      if (works.has(id)) continue;
      this.remove(id);
      if (standing.has(id)) this.onFinished?.(id);
    }
    this.makeRoom(data, ids);
    this.placeCranes();
    if (!works.size) return message;
    const rest = new Float32Array(size);
    for (let o = 0, i = 0, at = 0; o < data.length; o += length(data, o), i++)
      if (this.kept[i]) {
        rest.set(data.subarray(o, o + length(data, o)), at);
        at += length(data, o);
      }
    const keep = (_: number, i: number) => this.kept[i];
    return {
      ...message,
      data: rest,
      ids: ids.filter(keep),
      looks: looks.filter(keep),
      stalls: stalls.filter(keep),
    };
  }

  /** The looks of finished buildings, from bytes in the order of the last whole snapshot. */
  finished(looks: Int8Array): Int8Array {
    return looks.filter((_, i) => this.kept[i] ?? true);
  }

  private clear() {
    for (const id of this.sites.keys()) this.remove(id);
  }

  private add(id: number, record: Float32Array, [from, until]: [number, number]) {
    if (this.sites.has(id)) return;
    const plan = planSite(record, this.style, this.region);
    const key = `${Math.floor(record[6] / TILE)},${Math.floor(record[7] / TILE)}`;
    this.sites.set(id, { plan, tile: key, from, until, step: -1, crew: [], crane: null });
    let tile = this.tiles.get(key);
    if (!tile) {
      const mesh = new THREE.Mesh(new THREE.BufferGeometry(), this.material);
      mesh.castShadow = mesh.receiveShadow = true;
      this.group.add(mesh);
      tile = { ids: [], mesh, extent: new THREE.Box3(), level: 'out', stale: true };
      this.tiles.set(key, tile);
    }
    tile.ids.push(id);
    for (const [x, z] of plan.ring) tile.extent.expandByPoint(new THREE.Vector3(x, 0, z));
    tile.extent.max.y = Math.max(tile.extent.max.y, plan.top + 8);
  }

  private remove(id: number) {
    const site = this.sites.get(id);
    const tile = site && this.tiles.get(site.tile);
    this.sites.delete(id);
    site?.plan.shell.dispose();
    if (!site || !tile) return;
    tile.ids = tile.ids.filter((i) => i !== id);
    tile.stale = true;
    if (tile.ids.length) return;
    this.group.remove(tile.mesh);
    tile.mesh.geometry.dispose();
    this.tiles.delete(site.tile);
  }

  /** Leaves the fence and scaffolding away where a neighbour stands. */
  private makeRoom(data: Float32Array, ids: Uint32Array) {
    const rings = [...this.sites].map(([id, s]): [number, Pt[]] => [id, s.plan.ring]);
    const near = new Neighbours(data, ids, rings);
    for (const [id, site] of this.sites) {
      const open = openSpans(site.plan.ring, near.of(id, site.plan.ring));
      const same = `${open}` === `${site.plan.open}`;
      if (same && site.step >= 0) continue;
      site.plan.open = open;
      site.crane = craneSpot(site.plan);
      // Drawn again at its next look.
      site.step = -1;
    }
  }

  /** Tall sites side by side share the crane of the oldest, or a row of flats would be a thicket. */
  private placeCranes() {
    const cranes: Crane[] = [];
    for (const [id, { crane: at, plan }] of this.sites) {
      const near = (c: Crane) => at && Math.hypot(c.at[0] - at[0], c.at[1] - at[1]) < SHARED;
      if (at && !cranes.some(near)) cranes.push({ id, at, base: plan.base, height: plan.height });
    }
    this.cranes.set(cranes);
  }

  /** The sim's tick says how far each site is, and the hour whether anyone is at work. */
  setTime({ tick, secondOfDay }: { tick: number; secondOfDay: number }) {
    this.tick = tick;
    this.working = builderHours(secondOfDay);
  }

  /** `now` in seconds turns the cranes; null holds them still. */
  animate(now: number | null) {
    this.cranes.animate(now);
    for (const [id, site] of this.sites) {
      const p = (this.tick - site.from) / (site.until - site.from);
      const step = Math.floor(Math.min(Math.max(p, 0), 0.999) * site.plan.steps);
      if (step === site.step) continue;
      site.step = step;
      site.crew = crew(site.plan, id, (step + 0.5) / site.plan.steps);
      const tile = this.tiles.get(site.tile);
      if (tile) tile.stale = true;
    }
    let drawn = 0;
    for (const tile of this.tiles.values()) {
      tile.level = this.view?.level(tile.extent, tile.level) ?? 'near';
      tile.mesh.visible = tile.level !== 'out';
      if (!tile.stale || !tile.mesh.visible || drawn === A_FRAME) continue;
      this.draw(tile);
      drawn++;
    }
    this.drawBuilders(now);
  }

  /** Only where they are large enough to see. */
  private drawBuilders(now: number | null) {
    const posts: Post[] = [];
    if (this.working)
      for (const tile of this.tiles.values())
        if (tile.level === 'near')
          for (const id of tile.ids) posts.push(...(this.sites.get(id)?.crew ?? []));
    this.builders.draw(posts, now ?? 0);
  }

  private draw(tile: Tile) {
    const mb = new MeshBuilder({ compact: true });
    const groups: [number, number][] = [];
    for (const id of tile.ids) {
      const site = this.sites.get(id);
      const start = mb.indexCount;
      if (site) drawSite(mb, site.plan, (site.step + 0.5) / site.plan.steps);
      groups.push([start, mb.indexCount - start]);
    }
    tile.mesh.geometry.dispose();
    tile.mesh.geometry = mb.geometry();
    for (const [start, count] of groups) tile.mesh.geometry.addGroup(start, count, 0);
    tile.stale = false;
  }

  /** The site `ray` meets first. */
  hit(ray: THREE.Raycaster): { distance: number; id: number } | null {
    let best: { distance: number; id: number } | null = null;
    for (const tile of this.tiles.values()) {
      if (!tile.mesh.visible) continue;
      const hit = ray.intersectObject(tile.mesh, false)[0];
      if (!hit || (best && best.distance <= hit.distance)) continue;
      const at = 3 * (hit.faceIndex ?? 0);
      const k = tile.mesh.geometry.groups.findIndex((g) => at >= g.start && at < g.start + g.count);
      if (k >= 0) best = { distance: hit.distance, id: tile.ids[k] };
    }
    return best;
  }

  /** Draws every site again after a lost WebGL context. */
  restore() {
    for (const tile of this.tiles.values()) tile.stale = true;
  }
}
