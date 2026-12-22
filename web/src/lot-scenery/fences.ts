// Every house can have hundreds of fence boards. Tile meshes keep their rails
// with the other props and draw the repeated boards and posts from two templates.
import * as THREE from 'three';
import { dropArraysOnUpload, MeshBuilder } from '../building-kit/mesh.ts';
import type { Pt } from '../building-kit/polygon.ts';
import { compactMaterial } from '../lighting.ts';

export function board(mb: MeshBuilder, left: Pt, right: Pt, c: Pt, n: Pt, color: THREE.Color) {
  for (const sign of [-1, 1]) {
    const normal: [number, number, number] = [n[0] * sign, 0, n[1] * sign];
    mb.quad(
      [left[0], 0.06, left[1]],
      [right[0], 0.06, right[1]],
      [right[0], 0.84, right[1]],
      [left[0], 0.84, left[1]],
      color,
      normal,
    );
    mb.tri([left[0], 0.84, left[1]], [right[0], 0.84, right[1]], [c[0], 1, c[1]], color, normal);
  }
}

function template(post: boolean) {
  const mb = new MeshBuilder({ compact: true });
  const paint = new THREE.Color();
  if (post) mb.cylinder([0, 0], 0, 1, 1, 4, paint);
  else board(mb, [-1, -1], [1, 1], [0, 0], [-1, 1], paint);
  const shape = mb.geometry();
  const positions = shape.getAttribute('position');
  // Each horizontal component selects the low, middle or high coordinate.
  for (let i = 0; i < positions.count; i++) {
    positions.setX(i, Math.round(positions.getX(i)));
    positions.setZ(i, Math.round(positions.getZ(i)));
  }
  return shape;
}

const POST = template(true);
const BOARD = template(false);

/** Keep exact world coordinates. Adding a small offset to an already rounded
 * centre in the shader would move edges, especially on the far side of the map. */
export function fenceMaterial() {
  const material = compactMaterial(new THREE.MeshLambertMaterial({ vertexColors: true }));
  const compile = material.onBeforeCompile;
  material.customProgramCacheKey = () => 'compact-fence';
  material.onBeforeCompile = (shader, renderer) => {
    compile.call(material, shader, renderer);
    shader.vertexShader = `attribute vec4 ends;
      attribute vec3 middle;
      ${shader.vertexShader}`.replace(
      '#include <begin_vertex>',
      `vec2 p = mix(middle.xy, ends.xy, lessThan(position.xz, vec2(0.0)));
       p = mix(p, ends.zw, greaterThan(position.xz, vec2(0.0)));
       vec3 transformed = vec3(p.x, position.y * middle.z, p.y);`,
    );
  };
  return material;
}

class Batch {
  private readonly coordinates: number[] = [];
  private readonly colors: number[] = [];
  private readonly bounds = new THREE.Box3();
  private readonly point = new THREE.Vector3();

  add(a: Pt, b: Pt, centre: Pt, height: number, color: THREE.Color) {
    this.coordinates.push(...a, ...b, ...centre, height);
    const hex = color.getHex();
    this.colors.push(hex >> 16, (hex >> 8) & 255, hex & 255, 0);
    this.bounds.expandByPoint(this.point.set(a[0], 0, a[1]));
    this.bounds.expandByPoint(this.point.set(b[0], height, b[1]));
  }

  draw(group: THREE.Group, shape: THREE.BufferGeometry, material: THREE.Material) {
    if (!this.coordinates.length) return;
    const data = new THREE.InstancedInterleavedBuffer(new Float32Array(this.coordinates), 7);
    const paint = new THREE.InstancedInterleavedBuffer(new Uint8Array(this.colors), 4);
    const g = new THREE.InstancedBufferGeometry();
    g.instanceCount = data.count;
    g.setIndex(shape.index?.clone() ?? null);
    g.setAttribute('position', shape.getAttribute('position').clone());
    g.setAttribute('ends', new THREE.InterleavedBufferAttribute(data, 4, 0));
    g.setAttribute('middle', new THREE.InterleavedBufferAttribute(data, 3, 4));
    g.setAttribute('color', new THREE.InterleavedBufferAttribute(paint, 3, 0, true));
    g.boundingSphere = this.bounds.getBoundingSphere(new THREE.Sphere());
    dropArraysOnUpload(g);
    group.add(new THREE.Mesh(g, material));
  }
}

export class YardBuilder extends MeshBuilder {
  readonly boards = new Batch();
  readonly posts = new Batch();

  constructor() {
    super({ compact: true });
  }

  drawFences(group: THREE.Group, material: THREE.Material) {
    this.posts.draw(group, POST, material);
    this.boards.draw(group, BOARD, material);
  }
}
