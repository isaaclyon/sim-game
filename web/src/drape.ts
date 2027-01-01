// Lays the drawn city over the hills (ADR 0100). Every layer is still built flat, as on a flat map;
// before each frame on a hilly one, what is new in the scene gets the land under it:
// - a model standing somewhere (a plant, a school, a sign) moves up whole, on a base if it is large;
// - anything else, from asphalt to cars and trees, has each vertex raised in its shader by the
//   height under it, with long triangles cut up so that they bend with the land.
// Buildings see to themselves (`building-kit/stand.ts`), and so does the river, which is level.
import * as THREE from 'three';
import { hilly, liftAt, RELIEF_GLSL, reliefUniforms, summit } from './relief.ts';
import { subdivide, subdivideLines } from './subdivide.ts';

/** Put in `userData` to leave an object and what is in it alone. */
export const LEVEL = { level: true };
const BASE = new THREE.MeshLambertMaterial({ color: 0xb9b2a4 });
/** A base may be this much out of level before it needs one, metres. */
const UNEVEN = 0.35;

const LIFT = `
  vec4 landWorld = modelMatrix * mvPosition;
  float landUp = 0.0;
  // A model with a place of its own was moved there by \`drape\`.
  if (dot(modelMatrix[3].xz, modelMatrix[3].xz) < 1.0) {
    vec2 landAt = vec2(landWorld.x, -landWorld.z);
    landUp = landLift(landAt);
    #if defined(LAMBERT) && !defined(FLAT_SHADED)
      if (objectNormal.y > 0.99)
        vNormal = normalize((viewMatrix * vec4(landNormal(landAt), 0.0)).xyz);
    #endif
  }
  landWorld.y += landUp;
  mvPosition = viewMatrix * landWorld;`;

/** Topographic contour lines drawn on hilly ground while laying roads: minor every 2 m, major every 10 m. */
const CONTOURS = `
  if (contourOpacity > 0.01) {
    float landH = landLift(vLandAt);
    if (landH > 0.25) {
      float fw = max(fwidth(landH), 0.001);
      float minor = abs(fract(landH / 2.0 - 0.5) - 0.5) * 2.0 / fw;
      float major = abs(fract(landH / 10.0 - 0.5) - 0.5) * 10.0 / fw;
      float mLine = 1.0 - smoothstep(0.4, 1.35, minor);
      float MLine = 1.0 - smoothstep(0.6, 1.65, major);
      float fade = smoothstep(0.25, 1.0, landH);
      float ink = max(mLine * 0.22, MLine * 0.48) * contourOpacity * fade;
      diffuseColor.rgb = mix(diffuseColor.rgb, vec3(0.24, 0.21, 0.16), ink);
    }
  }`;

/**
 * The ground's depth is that of its triangle's plane (`groundPlane`) lowered by as much as a road may
 * lie below it, so what lies on it never sinks in, from whatever side it is seen. Scaling the plane
 * away from the camera lowers it: by the same metres near and far, and at any tilt. The last
 * bit is for how coarse depths get far away.
 */
const SINK = `
  float landAbove = cameraPosition.y - landWorld.y
    - dot(landPlane.xy, vec2(cameraPosition.x - landWorld.x, landWorld.z - cameraPosition.z));
  float landDeeper = min(landPlane.z / max(landAbove, 0.001), 1.0) + 0.002;
  vec4 landDeep = projectionMatrix * vec4(mvPosition.xyz * (1.0 + landDeeper), 1.0);
  gl_Position.z = landDeep.z / landDeep.w * gl_Position.w;`;

const patched = new WeakSet<THREE.Material>();

/** For a copy whose `onBeforeCompile` calls the original's: lifted there already, so not again. */
export function liftedWith(copy: THREE.Material, original: THREE.Material) {
  if (patched.has(original)) patched.add(copy);
}

/** Teaches a material to raise its vertices; `ground` for the land itself (`groundMaterial`). */
export function lift(material: THREE.Material, ground = false) {
  if (patched.has(material) || material instanceof THREE.ShaderMaterial) return;
  patched.add(material);
  const compile = material.onBeforeCompile;
  const key = material.customProgramCacheKey.bind(material);
  // By default the key is the text of `onBeforeCompile`, which from here on is the same for every
  // lifted material: without their own, fields could be given the ground's shader.
  const own = key();
  material.customProgramCacheKey = () => `${own}${key()}-land${ground}`;
  material.onBeforeCompile = (shader, renderer) => {
    compile.call(material, shader, renderer);
    if (shader.uniforms.landMap) return;
    Object.assign(shader.uniforms, reliefUniforms);
    const { project_vertex, worldpos_vertex } = THREE.ShaderChunk;
    const groundVarying = ground ? 'varying vec2 vLandAt;\n' : '';
    const groundSet = ground ? '\nvLandAt = vec2(landWorld.x, -landWorld.z);' : '';
    const project = project_vertex.replace(
      'mvPosition = modelViewMatrix * mvPosition;',
      LIFT + groundSet,
    );
    shader.vertexShader = `${groundVarying}${RELIEF_GLSL}\n${shader.vertexShader}`
      .replace('#include <project_vertex>', ground ? project + SINK : project)
      .replace(
        '#include <worldpos_vertex>',
        worldpos_vertex.replace(
          'worldPosition = modelMatrix * worldPosition;',
          'worldPosition = modelMatrix * worldPosition;\n\tworldPosition.y += landUp;',
        ),
      );
    if (ground) {
      shader.fragmentShader =
        `uniform float contourOpacity;\nvarying vec2 vLandAt;\n${RELIEF_GLSL}\n${shader.fragmentShader}`.replace(
          '#include <color_fragment>',
          `#include <color_fragment>\n${CONTOURS}`,
        );
    }
  };
  material.needsUpdate = true;
}

const shadow = new THREE.MeshDepthMaterial();
const cut = new WeakSet<object>();
const grown = new WeakMap<THREE.Sphere, number>();
const placed = new WeakMap<THREE.Object3D, number>();

/** Bounds are of the flat city; let them reach the tops. */
function grow(o: { boundingSphere: THREE.Sphere | null; computeBoundingSphere(): void }) {
  if (!o.boundingSphere) o.computeBoundingSphere();
  const s = o.boundingSphere;
  if (!s || grown.get(s) === s.radius) return;
  s.radius += summit();
  grown.set(s, s.radius);
}

/** Moves a model up to the highest ground under it, on a base down to the lowest. */
function place(o: THREE.Object3D) {
  if (placed.get(o) === o.position.y) return;
  const { x, z } = o.position;
  const inverse = new THREE.Matrix4();
  const stands = new THREE.Box3();
  if (!(o instanceof THREE.Sprite)) {
    o.updateWorldMatrix(true, true);
    inverse.copy(o.matrixWorld).invert();
    const local = new THREE.Matrix4();
    o.traverse((part) => {
      if (!(part instanceof THREE.Mesh) || !part.geometry.getAttribute('position')?.array) return;
      part.geometry.computeBoundingBox();
      const box = (part.geometry.boundingBox as THREE.Box3).clone();
      // Transform once: enclosing a rotated box in world axes first would widen the base.
      box.applyMatrix4(local.multiplyMatrices(inverse, part.matrixWorld));
      // Blades and wires hang over the ground; they do not stand on it.
      if (box.min.y < 1) stands.union(box);
    });
  }
  let [high, low] = [liftAt(x, z), liftAt(x, z)];
  if (!stands.isEmpty()) {
    o.updateMatrix();
    const p = new THREE.Vector3();
    for (const u of [0, 0.5, 1])
      for (const v of [0, 0.5, 1]) {
        p.set(
          THREE.MathUtils.lerp(stands.min.x, stands.max.x, u),
          0,
          THREE.MathUtils.lerp(stands.min.z, stands.max.z, v),
        ).applyMatrix4(o.matrix);
        high = Math.max(high, liftAt(p.x, p.z));
        low = Math.min(low, liftAt(p.x, p.z));
      }
  }
  if (high - low > UNEVEN) {
    const depth = high - low + 0.5;
    const [w, d] = [stands.max.x - stands.min.x, stands.max.z - stands.min.z];
    const base = new THREE.Mesh(new THREE.BoxGeometry(w, depth, d), BASE);
    base.position.set(stands.min.x + w / 2, -depth / 2 - 0.02, stands.min.z + d / 2);
    base.castShadow = base.receiveShadow = true;
    o.add(base);
  }
  o.position.y += high;
  placed.set(o, o.position.y);
}

/** Fits everything new in `scene` to the land. Call before each frame; a flat map costs nothing. */
export function drape(scene: THREE.Object3D) {
  if (!hilly()) return;
  const visit = (o: THREE.Object3D) => {
    if (o.userData.level) return;
    if (o.position.x !== 0 || o.position.z !== 0) {
      if (!(o instanceof THREE.Light)) place(o);
      return;
    }
    if ('geometry' in o && 'material' in o) {
      const mesh = o as THREE.Mesh<THREE.BufferGeometry, THREE.Material | THREE.Material[]>;
      for (const m of [mesh.material].flat()) lift(m);
      if (mesh.castShadow) {
        mesh.customDepthMaterial ??= shadow;
        lift(mesh.customDepthMaterial);
      }
      const p = mesh.geometry.getAttribute('position');
      const copies = mesh.geometry instanceof THREE.InstancedBufferGeometry;
      const many = mesh instanceof THREE.InstancedMesh;
      if (mesh instanceof THREE.Mesh && !copies && !many && p && !cut.has(p)) {
        subdivide(mesh.geometry);
        cut.add(mesh.geometry.getAttribute('position'));
      }
      if (o instanceof THREE.Line && p && !cut.has(p)) {
        subdivideLines(o);
        cut.add(o.geometry.getAttribute('position'));
      }
      if (mesh.frustumCulled && p) grow(many ? mesh : mesh.geometry);
    }
    for (const child of o.children) visit(child);
  };
  visit(scene);
}
