// The lanes of the player's own design on a road being drawn or changed (ADR 0084), so which
// side is which shows before it is built. Presets are plain ribbons. Display only.
import * as THREE from 'three';
import { isDesign } from './road-designs.ts';
import { buildRoadMarkings } from './road-markings.ts';

export class PreviewLanes extends THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial> {
  constructor() {
    super(
      new THREE.BufferGeometry(),
      new THREE.MeshBasicMaterial({
        vertexColors: true,
        transparent: true,
        opacity: 0.85,
        depthWrite: false,
      }),
    );
    this.position.y = 0.4;
    this.renderOrder = 6;
    this.visible = false;
  }

  /** `[ax, ay, bx, by, class]` per piece, all of one class. */
  show(pieces: Float32Array) {
    this.visible = isDesign(pieces[4]);
    if (!this.visible) return;
    this.geometry.dispose();
    this.geometry = buildRoadMarkings(pieces);
  }
}
