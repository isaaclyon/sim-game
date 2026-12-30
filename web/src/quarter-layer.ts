// A quarter being laid out (ADR 0108): its outline while the corners are clicked, then the streets
// and zoning the sim would build there. Display only.
import * as THREE from 'three';
import { flat, mesh, Triangles } from './overlay-mesh.ts';
import type { QuarterPreview } from './protocol.ts';
import { roadHalfWidth, roadKerb } from './road-widths.ts';
import { quad, ZONE_BRIGHT } from './zone-preview.ts';

const WHITE = new THREE.Color(0xffffff);
const REFUSED = new THREE.Color(0xe5484d);
const PAVEMENT = new THREE.Color(0xdcdcd6);
const ASPHALT = new THREE.Color(0x4a4e55);
const LINE_HALF_M = 0.9;
/** The first corner is where a click closes the outline, so it is the largest. */
const CORNER_M = [5, 3];
const ROUND = 14;

export type Corner = { x: number; z: number };

export class QuarterLayer {
  readonly group = new THREE.Group();
  private readonly zones = mesh(flat(0.5), 4, 0.2);
  private readonly pavement = mesh(flat(0.95), 5, 0.24);
  private readonly asphalt = mesh(flat(0.95), 6, 0.28);
  private readonly line = mesh(flat(0.95), 7, 0.4);

  constructor() {
    this.group.add(this.zones, this.pavement, this.asphalt, this.line);
  }

  /** The outline through `corners`, on to `end` while it is open. */
  setOutline(corners: Corner[], end: Corner | null, closed: boolean, refused: boolean) {
    this.line.visible = corners.length > 0;
    if (!this.line.visible) return;
    const out = new Triangles();
    const color = refused ? REFUSED : WHITE;
    const line = end && !closed ? [...corners, end] : corners;
    line.forEach((a, i) => {
      const b = line[(i + 1) % line.length];
      if (i + 1 < line.length || closed) out.segment(a.x, a.z, b.x, b.z, LINE_HALF_M, color);
    });
    if (!closed)
      corners.forEach((c, i) => {
        const r = CORNER_M[Math.min(i, 1)];
        const disc = Array.from({ length: ROUND }, (_, k) => {
          const turn = (2 * Math.PI * k) / ROUND;
          return [c.x + r * Math.cos(turn), c.z + r * Math.sin(turn)];
        }).flat();
        out.ring(disc, 0, ROUND, color);
      });
    out.upload(this.line);
  }

  setPlan(plan: QuarterPreview | null) {
    const on = !!plan && plan.refusal === 0;
    this.zones.visible = this.pavement.visible = this.asphalt.visible = on;
    if (!plan || !on) return;
    const [zones, pavement, asphalt] = [new Triangles(), new Triangles(), new Triangles()];
    for (let i = 0; i < plan.zones.length; i += 5) {
      const [x0, y0, x1, y1, zone] = plan.zones.subarray(i, i + 5);
      quad(zones, [x0, y0, x1, y0, x1, y1, x0, y1], ZONE_BRIGHT[zone] ?? WHITE);
    }
    const { roads } = plan;
    for (let i = 0; i < roads.length; i += 2 + 2 * roads[i + 1]) {
      const [cls, n] = [roads[i], roads[i + 1]];
      for (let k = i + 2; k < i + 2 * n; k += 2) {
        const [ax, ay, bx, by] = roads.subarray(k, k + 4);
        pavement.segment(ax, ay, bx, by, roadKerb(cls), PAVEMENT);
        asphalt.segment(ax, ay, bx, by, roadHalfWidth(cls), ASPHALT);
      }
    }
    zones.upload(this.zones);
    pavement.upload(this.pavement);
    asphalt.upload(this.asphalt);
  }
}
