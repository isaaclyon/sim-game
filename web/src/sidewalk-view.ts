// The sidewalks view (ADR 0096): each sidewalk with people on it, by how much slower they walk
// for the crowd. Display only: the sim counts them.
import * as THREE from 'three';
import { clearMesh, flat, mesh, Triangles } from './overlay-mesh.ts';
import { TRAFFIC } from './palette.ts';
import { RoadClass, SIDEWALK_STRIDE } from './protocol.ts';
import { sectionOf } from './road-designs.ts';

const FREE = new THREE.Color(TRAFFIC.free);
const SLOW = new THREE.Color(TRAFFIC.slow);
const STUCK = new THREE.Color(TRAFFIC.stuck);
/** The tint is at least this wide, so a narrow sidewalk reads from above. */
const NARROWEST = 2.4;

/** Colour for how much slower people walk, 0 not at all to 1 the slowest there is. */
export const crowdColor = (slow: number): THREE.Color =>
  slow < 0.5 ? FREE.clone().lerp(SLOW, slow * 2) : SLOW.clone().lerp(STUCK, slow * 2 - 1);

/** Metres left of a road's middle to the middle of its left and right sidewalks, and how wide the
 * two are. On a pedestrian street people have half the road each way. */
export function sidewalksOf(cls: number): { at: number; width: number }[] {
  const s = sectionOf(cls);
  if (!s) return [];
  const inner = cls === RoadClass.Pedestrian ? 0 : s.half;
  return [
    { at: (inner + Math.abs(s.leftEdge)) / 2, width: Math.abs(s.leftEdge) - inner },
    { at: -(inner + Math.abs(s.rightEdge)) / 2, width: Math.abs(s.rightEdge) - inner },
  ];
}

export class SidewalkView {
  readonly mesh = mesh(flat(0.8), 6, 0.2);
  private segments: Float32Array = new Float32Array();

  get visible() {
    return this.mesh.visible;
  }

  set visible(on: boolean) {
    if (on === this.mesh.visible) return;
    this.mesh.visible = on;
    this.draw();
  }

  /** `segments` as in the `sidewalks` message. */
  set(segments: Float32Array) {
    this.segments = segments;
    this.draw();
  }

  private draw() {
    if (!this.mesh.visible) return clearMesh(this.mesh);
    const { segments } = this;
    const quads = new Triangles();
    for (let i = 0; i < segments.length; i += SIDEWALK_STRIDE) {
      const [ax, ay, bx, by, cls, , ...slow] = segments.subarray(i, i + SIDEWALK_STRIDE);
      const length = Math.hypot(bx - ax, by - ay) || 1;
      const [nx, ny] = [(ay - by) / length, (bx - ax) / length];
      sidewalksOf(cls).forEach(({ at, width }, side) => {
        if (slow[side] < 0) return;
        const half = Math.max(width, NARROWEST) / 2;
        const [dx, dy] = [nx * at, ny * at];
        quads.segment(ax + dx, ay + dy, bx + dx, by + dy, half, crowdColor(slow[side]));
      });
    }
    quads.upload(this.mesh);
  }
}
