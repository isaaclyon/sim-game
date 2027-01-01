// Scene-local metres. A tile must be outside both the view and the sun's
// shadow camera before its GPU storage can go. The margin preloads nearby tiles.
import * as THREE from 'three';
import { pixelsPerMetre } from './agent-lod.ts';
import { hilly, liftAt } from './relief.ts';

export type Level = 'near' | 'far' | 'out';

export class SceneDetail {
  private readonly eye = new THREE.Vector3();
  private readonly view = new THREE.Frustum();
  private readonly shadow = new THREE.Frustum();
  private readonly matrix = new THREE.Matrix4();
  private readonly margin = new THREE.Box3();
  private readonly raised = new THREE.Box3();
  private shadows = false;
  private scale = 0;
  private deadline = 0;

  update(
    scene: THREE.Scene,
    camera: THREE.PerspectiveCamera,
    sun: THREE.DirectionalLight,
    height: number,
  ) {
    // Rendering only. Spread swaps of already-visible tiles over several frames.
    // Newcomers and evictions are never delayed, even on a camera jump.
    this.deadline = performance.now() + 6;
    camera.updateMatrixWorld();
    this.scale = pixelsPerMetre(camera, height);
    scene.worldToLocal(this.eye.copy(camera.position));
    const project = (f: THREE.Frustum, c: THREE.Camera) =>
      f.setFromProjectionMatrix(
        this.matrix
          .multiplyMatrices(c.projectionMatrix, c.matrixWorldInverse)
          .multiply(scene.matrixWorld),
      );
    project(this.view, camera);
    this.shadows = sun.castShadow;
    if (this.shadows) {
      sun.updateWorldMatrix(true, false);
      sun.target.updateWorldMatrix(true, false);
      sun.shadow.updateMatrices(sun);
      project(this.shadow, sun.shadow.camera);
    }
  }

  /** Terrain already includes its full height range. It receives but never casts shadows. */
  seesGround(bounds: THREE.Box3, margin = 0) {
    return this.view.intersectsBox(
      margin ? this.margin.copy(bounds).expandByScalar(margin) : bounds,
    );
  }

  canRefine() {
    return performance.now() < this.deadline;
  }

  /** The box a tile of the flat city fills on the hills. */
  private onLand(box: THREE.Box3): THREE.Box3 {
    if (!hilly()) return box;
    const { min, max } = this.raised.copy(box);
    const corners = [min.x, (min.x + max.x) / 2, max.x].flatMap((x) =>
      [min.z, (min.z + max.z) / 2, max.z].map((z) => liftAt(x, z)),
    );
    min.y += Math.min(...corners) - 8;
    max.y += Math.max(...corners) + 8;
    return this.raised;
  }

  /** Switch near one CSS pixel per metre. Different entry and exit distances
   * prevent a small zoom or pan around the boundary from rebuilding both ways. */
  level(flat: THREE.Box3, previous?: Level, casts = true): Level {
    if (!this.scale) return 'out'; // No camera yet on the initial city snapshot.
    const box = this.onLand(flat);
    const padded = this.margin.copy(box).expandByScalar(previous && previous !== 'out' ? 128 : 48);
    if (
      !this.view.intersectsBox(padded) &&
      !(casts && this.shadows && this.shadow.intersectsBox(padded))
    )
      return 'out';
    return box.distanceToPoint(this.eye) <= this.scale * (previous === 'near' ? 1.65 : 1.35)
      ? 'near'
      : 'far';
  }
}

// A PointTiles batch shares a few draws between several cells, and only
// needs repacking when their levels change. Keep indices into the source snapshot.
export const CELL = 512;
interface Cell {
  bounds: THREE.Box3;
  indices: number[];
  level?: Level;
}
export class PointTiles {
  private readonly cells = new Map<string, Cell>();
  private reset = true;

  clear() {
    // Keep the previous level across edits and context loss: the camera may
    // be in the band where either representation could be on screen.
    for (const cell of this.cells.values()) cell.indices.length = 0;
    this.reset = true;
  }

  add(i: number, x: number, z: number) {
    const a = Math.floor(x / CELL),
      b = Math.floor(z / CELL);
    const key = `${a},${b}`;
    let cell = this.cells.get(key);
    if (!cell) {
      cell = {
        bounds: new THREE.Box3(
          new THREE.Vector3(a * CELL - 20, 0, b * CELL - 20),
          new THREE.Vector3((a + 1) * CELL + 20, 24, (b + 1) * CELL + 20),
        ),
        indices: [],
      };
      this.cells.set(key, cell);
    }
    cell.indices.push(i);
  }

  update(view: SceneDetail | undefined, draw: (indices: number[], far: boolean) => void) {
    let near = this.reset,
      far = this.reset;
    this.reset = false;
    for (const [key, cell] of this.cells) {
      if (!cell.indices.length) {
        this.cells.delete(key);
        continue;
      }
      const next = view?.level(cell.bounds, cell.level) ?? 'near';
      if (next === cell.level) continue;
      if (view && cell.level && cell.level !== 'out' && next !== 'out' && !view.canRefine())
        continue;
      near ||= cell.level === 'near' || next === 'near';
      far ||= cell.level === 'far' || next === 'far';
      cell.level = next;
    }
    for (const level of ['near', 'far'] as const) {
      if (!(level === 'near' ? near : far)) continue;
      const indices: number[] = [];
      for (const cell of this.cells.values())
        if (cell.level === level) for (const i of cell.indices) indices.push(i);
      draw(indices, level === 'far');
    }
  }
}
