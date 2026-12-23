// Buildings lost to a wider road (ADR 0079), or the placed pieces a road cannot cross (0085). Draw through roofs, even at night.
import * as THREE from 'three';
import { flat, Triangles } from './overlay-mesh.ts';

const WARNING = new THREE.Color(0xffbb19);
const REFUSED = new THREE.Color(0xe5484d);

export class Demolition extends THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial> {
  constructor() {
    super(new THREE.BufferGeometry(), flat(0.7));
    this.material.depthTest = false;
    this.renderOrder = 10;
    this.visible = false;
  }

  show(clearance?: Float32Array) {
    this.visible = (clearance?.length ?? 0) > 1;
    if (!this.visible || !clearance) return;
    const color = clearance[0] < 0 ? REFUSED : WARNING;
    const faces = new Triangles();
    for (let i = 1; i < clearance.length; i += 1 + 2 * clearance[i])
      faces.ring(clearance, i + 1, clearance[i], color);
    faces.upload(this);
  }
}
