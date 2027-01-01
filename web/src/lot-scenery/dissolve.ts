import * as THREE from 'three';
import { liftedWith } from '../drape.ts';
import { dressedWith } from '../seasons/dress.ts';

/** Compile the same program for settled and changing gardens. Compiling a new shader on the
 * first change can stall the whole town. The common case skips the mask entirely. */
export function gardenMaterial(original: THREE.Material, blend = new THREE.Vector2()) {
  const material = original.clone();
  material.customProgramCacheKey = () => `${original.customProgramCacheKey()}-garden`;
  material.onBeforeCompile = (shader, renderer) => {
    original.onBeforeCompile(shader, renderer);
    shader.uniforms.gardenBlend = { value: blend };
    shader.fragmentShader = `uniform vec2 gardenBlend;\n${shader.fragmentShader}`.replace(
      '#include <opaque_fragment>',
      `
      if(gardenBlend.y != 0.) {
        float grain = fract(52.982 * fract(dot(floor(gl_FragCoord.xy), vec2(0.06711,0.00584))));
        if ((grain >= gardenBlend.x) == (gardenBlend.y > 0.)) discard;
      }
      #include <opaque_fragment>`,
    );
  };
  return material;
}

/** Complementary masks: identical scenery in the tile neither flickers nor goes translucent. */
export class Dissolve {
  private readonly outgoing = new THREE.Vector2(0, -1);
  private readonly incoming = new THREE.Vector2(0, 1);
  private readonly originals = new Map<THREE.Mesh, THREE.Material>();
  private readonly before: THREE.Group;
  private readonly start: number;

  constructor(before: THREE.Group, after: THREE.Group, now: number) {
    this.before = before;
    this.start = now;
    for (const group of [before, after]) {
      const blend = group === after ? this.incoming : this.outgoing;
      for (const child of group.children) {
        const mesh = child as THREE.Mesh;
        const original = mesh.material as THREE.Material;
        this.originals.set(mesh, original);
        const masked = original.clone();
        masked.customProgramCacheKey = original.customProgramCacheKey;
        masked.onBeforeCompile = (shader, renderer) => {
          original.onBeforeCompile(shader, renderer);
          shader.uniforms.gardenBlend.value = blend;
        };
        dressedWith(masked, original);
        liftedWith(masked, original);
        mesh.material = masked;
      }
    }
  }

  update(now: number) {
    this.incoming.x = this.outgoing.x = THREE.MathUtils.smoothstep(now - this.start, 0, 2);
    return this.incoming.x === 1;
  }

  finish() {
    for (const [mesh, material] of this.originals) {
      (mesh.material as THREE.Material).dispose();
      mesh.material = material;
    }
    release(this.before);
  }
}

export function release(group: THREE.Group) {
  group.removeFromParent();
  for (const mesh of group.children) (mesh as THREE.Mesh).geometry.dispose();
  group.clear();
}
