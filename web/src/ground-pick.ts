// Where a point on the screen meets the ground, hills included.
import * as THREE from 'three';
import { hilly, meetLand } from './relief.ts';

const SLACK = 3;

export class GroundPicker {
  private readonly scene: THREE.Scene;
  private readonly camera: THREE.Camera;
  private readonly land: { covers(x: number, y: number): boolean };

  constructor(
    scene: THREE.Scene,
    camera: THREE.Camera,
    land: { covers(x: number, y: number): boolean },
  ) {
    this.scene = scene;
    this.camera = camera;
    this.land = land;
  }

  ray(clientX: number, clientY: number): THREE.Raycaster {
    const ndc = new THREE.Vector2((clientX / innerWidth) * 2 - 1, -(clientY / innerHeight) * 2 + 1);
    const ray = new THREE.Raycaster();
    ray.setFromCamera(ndc, this.camera);
    return ray;
  }

  /** A ray for models: on a hilly map it ends where it goes into the ground, with some slack for
   * models that dip into a slope, so nothing behind a hill is hit. */
  sight(clientX: number, clientY: number): THREE.Raycaster {
    const ray = this.ray(clientX, clientY);
    const ground = hilly() && meetLand(ray.ray);
    if (ground) ray.far = ground.distanceTo(ray.ray.origin) + SLACK;
    return ray;
  }

  /** Scene-local, sim x and y as x and z; null for sky and the hills round the countryside. */
  ground(clientX: number, clientY: number): THREE.Vector3 | null {
    const point = meetLand(this.ray(clientX, clientY).ray);
    if (point) this.scene.worldToLocal(point);
    return point && this.land.covers(point.x, point.z) ? point : null;
  }

  /** Ground metres one screen pixel spans at the point, across or down, whichever is more;
   * 0 where the view misses the ground. */
  metresPerPixel(clientX: number, clientY: number): number {
    const p = this.ground(clientX, clientY);
    const right = this.ground(clientX + 1, clientY);
    const down = this.ground(clientX, clientY + 1);
    return p && right && down ? Math.max(p.distanceTo(right), p.distanceTo(down)) : 0;
  }
}
