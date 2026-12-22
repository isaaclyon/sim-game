// Static instances that only turn about y: a position and height scale, then the
// rotated +x axis in the ground plane. Six floats instead of a sixteen-float matrix.
import * as THREE from 'three';

export function uprightPoses(count: number) {
  return new THREE.InstancedInterleavedBuffer(new Float32Array(count * 6), 6);
}

/** Expand the two attributes to Three's instance transform for both the lit and
 * depth passes. This keeps normal transforms and shadow positions in sync. */
function upright<T extends THREE.Material>(material: T): T {
  const compile = material.onBeforeCompile;
  const key = material.customProgramCacheKey.bind(material);
  material.customProgramCacheKey = () => `${key()}-upright`;
  material.onBeforeCompile = (shader, renderer) => {
    compile.call(material, shader, renderer);
    // InstancedBufferGeometry (unlike InstancedMesh) doesn't declare instanceMatrix.
    // Keep matrix multiplies identical to InstancedMesh on drivers that reassociate
    // the translation when they can fold the zero terms.
    shader.uniforms.affine = { value: new THREE.Vector2(0, 1) };
    shader.vertexShader = `#define USE_INSTANCING
      uniform vec2 affine;
      attribute vec4 baseHeight;
      attribute vec2 axis;
      ${shader.vertexShader}`.replace(
      '#include <batching_vertex>',
      `mat4 instanceMatrix = mat4(
        vec4(axis.x, affine.x, axis.y, affine.x),
        vec4(affine.x, baseHeight.w, affine.xx),
        vec4(-axis.y, affine.x, axis.x, affine.x),
        vec4(baseHeight.xyz, affine.y)
      );`,
    );
  };
  return material;
}

export class Uprights {
  readonly mesh: THREE.Mesh<THREE.InstancedBufferGeometry>;
  private readonly shape: THREE.BufferGeometry;

  constructor(shape: THREE.BufferGeometry, material: THREE.Material) {
    this.shape = shape;
    this.mesh = new THREE.Mesh(new THREE.InstancedBufferGeometry(), upright(material));
    this.mesh.geometry.instanceCount = 0;
    this.mesh.frustumCulled = false;
    this.mesh.customDepthMaterial = upright(new THREE.MeshDepthMaterial());
  }

  /** A batch changes only on an edit. The template alone does not bound its instances. */
  set(poses: THREE.InstancedInterleavedBuffer) {
    const g = new THREE.InstancedBufferGeometry();
    g.setIndex(this.shape.index);
    for (const [name, attr] of Object.entries(this.shape.attributes)) g.setAttribute(name, attr);
    g.setAttribute('baseHeight', new THREE.InterleavedBufferAttribute(poses, 4, 0));
    g.setAttribute('axis', new THREE.InterleavedBufferAttribute(poses, 2, 4));
    g.instanceCount = poses.count;
    this.mesh.geometry.dispose();
    this.mesh.geometry = g;
  }
}
