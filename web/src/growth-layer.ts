// Growth areas on the map (ADR 0119): the border, the streets to come as faint lines, and those the
// developers ask for now, with the land they would be for. Display only.
import * as THREE from 'three';
import { clearMesh, flat, mesh, Triangles } from './overlay-mesh.ts';
import type { GrowthArea } from './protocol.ts';
import { roadHalfWidth, roadKerb } from './road-widths.ts';
import { quad, ZONE_BRIGHT } from './zone-preview.ts';

const WHITE = new THREE.Color(0xffffff);
const ASKED = new THREE.Color(0x3d8bfd);
const BORDER_HALF_M = 0.7;
const DASH_M = 9;

export class GrowthLayer {
  readonly group = new THREE.Group();
  private readonly ghost = mesh(flat(0.3), 4, 0.2);
  private readonly border = mesh(flat(0.75), 4.5, 0.25);
  private readonly zones = mesh(flat(0.5), 5, 0.22);
  private readonly edge = mesh(flat(0.9), 6, 0.3);
  private readonly streets = mesh(flat(0.95), 7, 0.34);
  private areas: GrowthArea[] = [];
  private picked: number | null = null;

  constructor() {
    this.group.add(this.ghost, this.border, this.zones, this.edge, this.streets);
    this.group.visible = false;
  }

  set(areas: GrowthArea[]) {
    this.areas = areas;
    this.build();
  }

  /** The area whose card is open shows what its land would be used for. */
  pick(id: number | null) {
    if (id === this.picked) return;
    this.picked = id;
    this.build();
  }

  private build() {
    const meshes = [this.ghost, this.border, this.zones, this.edge, this.streets];
    this.group.visible = this.areas.length > 0;
    if (!this.areas.length) return meshes.forEach(clearMesh);
    const [ghost, border, zones, edge, streets] = meshes.map(() => new Triangles());
    for (const { id, outline, roads, proposal } of this.areas) {
      dashes(border, outline);
      ribbons(ghost, roads);
      if (!proposal) continue;
      lines(edge, proposal.roads, WHITE, roadKerb);
      lines(streets, proposal.roads, ASKED, roadHalfWidth);
      if (id !== this.picked) continue;
      for (let i = 0; i < proposal.zones.length; i += 5) {
        const [x0, y0, x1, y1, zone] = proposal.zones.subarray(i, i + 5);
        quad(zones, [x0, y0, x1, y0, x1, y1, x0, y1], ZONE_BRIGHT[zone] ?? WHITE);
      }
    }
    for (const [i, t] of [ghost, border, zones, edge, streets].entries()) {
      t.upload(meshes[i]);
      meshes[i].visible = true;
    }
  }
}

function lines(
  out: Triangles,
  roads: Float32Array,
  color: THREE.Color,
  half: (roadClass: number) => number,
) {
  for (let i = 0; i < roads.length; i += 2 + 2 * roads[i + 1])
    for (let k = i + 2; k < i + 2 * roads[i + 1]; k += 2) {
      const [ax, ay, bx, by] = roads.subarray(k, k + 4);
      out.segment(ax, ay, bx, by, half(roads[i]), color);
    }
}

/** Streets to come, each in one piece: see-through pieces that overlap would stripe its curves. */
function ribbons(out: Triangles, roads: Float32Array) {
  for (let i = 0; i < roads.length; i += 2 + 2 * roads[i + 1]) {
    const n = roads[i + 1];
    const half = roadHalfWidth(roads[i]);
    const at = (k: number) => roads.subarray(i + 2 + 2 * k, i + 4 + 2 * k);
    let before: number[] | null = null;
    for (let k = 0; k < n; k++) {
      const [x, y] = at(k);
      const [ax, ay] = at(Math.max(k - 1, 0));
      const [bx, by] = at(Math.min(k + 1, n - 1));
      const length = Math.hypot(bx - ax, by - ay) || 1;
      const [nx, ny] = [(-(by - ay) / length) * half, ((bx - ax) / length) * half];
      const sides = [x + nx, y + ny, x - nx, y - ny];
      if (before)
        quad(
          out,
          [before[2], before[3], sides[2], sides[3], sides[0], sides[1], before[0], before[1]],
          WHITE,
        );
      before = sides;
    }
  }
}

/** A dashed line round a ring of points. */
function dashes(out: Triangles, ring: Float32Array) {
  for (let i = 0; i < ring.length; i += 2) {
    const [ax, ay] = [ring[i], ring[i + 1]];
    const [bx, by] = [ring[(i + 2) % ring.length], ring[(i + 3) % ring.length]];
    const n = Math.max(1, Math.round(Math.hypot(bx - ax, by - ay) / DASH_M / 2));
    for (let k = 0; k < n; k++) {
      const at = (t: number): [number, number] => [ax + (bx - ax) * t, ay + (by - ay) * t];
      out.segment(...at((k + 0.25) / n), ...at((k + 0.75) / n), BORDER_HALF_M, WHITE);
    }
  }
}
