// Display-only lighting: the simulation's secondOfDay is the only time input.
import * as THREE from 'three';
import { HOUR_STEPS } from './building-kit/mesh.ts';
import { LIGHT, SKY, SKY_LOOK } from './palette.ts';

const NIGHT_SKY = new THREE.Color(0x101c35);
const DAY_SKY = new THREE.Color(SKY);
const DUSK_SKY = new THREE.Color(SKY_LOOK.dusk);
const WARM = new THREE.Color(0xffb777);
const DAY_AMBIENT = new THREE.Color(LIGHT.sky);
const NIGHT_AMBIENT = new THREE.Color(0x7c9cdb);
const DAY_SUN = new THREE.Color(LIGHT.sun);

/** Smooth sunrise 05:00–07:00 and sunset 17:00–19:00; continuous across midnight. */
export function daylight(secondOfDay: number): number {
  const hour = (((secondOfDay % 86400) + 86400) % 86400) / 3600;
  return THREE.MathUtils.smoothstep(hour, 5, 7) * (1 - THREE.MathUtils.smoothstep(hour, 17, 19));
}

/** Radians the sun has turned since sunrise at 06:00; it sets at pi. */
const sunAngle = (secondOfDay: number) => (secondOfDay / 86400) * Math.PI * 2 - Math.PI / 2;

/** Unit direction toward the drawn sun in scene-local axes; below the horizon at night. */
export function sunDirection(secondOfDay: number, out: THREE.Vector3): THREE.Vector3 {
  const angle = sunAngle(secondOfDay);
  return out.set(-Math.cos(angle) * 600, Math.sin(angle) * 800, 350).normalize();
}

/** The moon crosses opposite the sun, on an arc low enough for the camera to see. */
export function moonDirection(secondOfDay: number, out: THREE.Vector3): THREE.Vector3 {
  const angle = sunAngle(secondOfDay);
  return out.set(Math.cos(angle) * 600, -Math.sin(angle) * 55, 350).normalize();
}

/**
 * Per-face emission shared by tiled buildings and instanced vehicle lamps. With `lightHour`,
 * faces light only between their `lightOn` and `lightOff` hours, which compact meshes store.
 */
export function nightMaterial(
  night: { value: number },
  lightHour?: { value: number },
): THREE.MeshLambertMaterial {
  const material = new THREE.MeshLambertMaterial({ vertexColors: true });
  // Meshes without any glow leave these attributes out (see MeshBuilder), so WebGL reads the
  // constant value of their slot. It starts at zero; this keeps it there if a later material
  // (such as a ShaderMaterial, whose colour default is white) shares the slot.
  Object.assign(material, {
    defaultAttributeValues: { nightEmission: [0, 0, 0], lightOn: [0], lightOff: [0] },
  });
  material.customProgramCacheKey = () => (lightHour ? 'scheduled-night' : 'night');
  material.onBeforeCompile = (shader) => {
    shader.uniforms.night = night;
    shader.vertexShader =
      `attribute vec3 nightEmission;\nvarying vec3 vNightEmission;\n${shader.vertexShader}`.replace(
        '#include <begin_vertex>',
        '#include <begin_vertex>\nvNightEmission = nightEmission;',
      );
    if (lightHour) {
      shader.uniforms.lightHour = lightHour;
      shader.vertexShader =
        `attribute float lightOn;\nattribute float lightOff;\nuniform float lightHour;\n${shader.vertexShader}`.replace(
          'vNightEmission = nightEmission;',
          `float on = lightOn * ${(255 / HOUR_STEPS).toFixed(3)};
        float elapsed = mod(lightHour - on + 24.0, 24.0);
        float duration = lightOff * ${(255 / HOUR_STEPS).toFixed(3)} - on;
        float lit = step(0.3, duration) * smoothstep(0.0, 0.15, elapsed)
          * (1.0 - smoothstep(max(0.0, duration - 0.15), max(0.15, duration), elapsed));
        vNightEmission = nightEmission * lit;`,
        );
    }
    shader.fragmentShader =
      `uniform float night;\nvarying vec3 vNightEmission;\n${shader.fragmentShader}`.replace(
        'vec3 totalEmissiveRadiance = emissive;',
        'vec3 totalEmissiveRadiance = emissive + vNightEmission * night;',
      );
  };
  return material;
}

/**
 * Adapts `material` to MeshBuilder's compact format: decodes its sRGB byte colours, and shades
 * per face from screen-space derivatives, as there are no normals. three.js offsets sun shadow
 * lookups along vertex normals (`normalBias`) in the vertex shader, so without them the
 * fragment shader redoes that lookup along the face's own normal; otherwise faces would shadow
 * themselves in stripes.
 */
export function compactMaterial<T extends THREE.MeshLambertMaterial>(material: T): T {
  const { onBeforeCompile } = material;
  const key = material.customProgramCacheKey.bind(material);
  material.flatShading = true;
  material.customProgramCacheKey = () => `${key()}-compact`;
  material.onBeforeCompile = (shader, renderer) => {
    onBeforeCompile.call(material, shader, renderer);
    // Faces are evenly coloured, so decoding per vertex matches decoding per pixel.
    shader.vertexShader = shader.vertexShader.replace(
      '#include <color_vertex>',
      `#include <color_vertex>
      #ifdef USE_COLOR
        vColor.rgb = mix( vColor.rgb / 12.92, pow( ( vColor.rgb + 0.055 ) / 1.055, vec3( 2.4 ) ),
          step( 0.04045, vColor.rgb ) );
      #endif`,
    );
    const lights = THREE.ShaderChunk.lights_fragment_begin.replace(
      'vDirectionalShadowCoord[ i ]',
      '( directionalShadowMatrix[ i ] * vec4( flatWorldPosition + flatWorldNormal * directionalLightShadow.shadowNormalBias, 1.0 ) )',
    );
    shader.fragmentShader = `#if defined( USE_SHADOWMAP ) && NUM_DIR_LIGHT_SHADOWS > 0
      uniform mat4 directionalShadowMatrix[ NUM_DIR_LIGHT_SHADOWS ];
    #endif
    ${shader.fragmentShader}`.replace(
      '#include <lights_fragment_begin>',
      `// The view matrix is a rotation plus a translation, so its transpose undoes the rotation.
      vec3 flatWorldNormal = ( vec4( normal, 0.0 ) * viewMatrix ).xyz;
      vec3 flatWorldPosition = cameraPosition + ( vec4( - vViewPosition, 0.0 ) * viewMatrix ).xyz;
      ${lights}`,
    );
  };
  return material;
}

export class Lighting {
  readonly night = { value: 0 };
  /** Streetlights switch on together as dusk deepens, rather than fading in with the sky. */
  readonly streetlights = { value: 0 };
  readonly lightHour = { value: 6 };
  readonly sky = new THREE.Color(SKY);
  readonly sun = new THREE.DirectionalLight(LIGHT.sun, LIGHT.sunIntensity);
  readonly ambient = new THREE.HemisphereLight(LIGHT.sky, LIGHT.groundBounce, LIGHT.hemisphere);
  secondOfDay = 21600;
  private readonly target = new THREE.Vector3();

  constructor(scene: THREE.Scene) {
    scene.background = this.sky;
    this.sun.castShadow = true;
    // PCF reads only the depth texture. Three also allocates a colour attachment;
    // one red byte there instead of RGBA saves 12 MiB without changing the depth map.
    const size = 2048;
    this.sun.shadow.mapSize.set(size, size);
    const depthTexture = new THREE.DepthTexture(size, size, THREE.UnsignedIntType);
    depthTexture.compareFunction = THREE.LessEqualCompare;
    depthTexture.magFilter = depthTexture.minFilter = THREE.LinearFilter;
    this.sun.shadow.map = new THREE.WebGLRenderTarget(size, size, {
      format: THREE.RedFormat,
      depthTexture,
    });
    this.sun.shadow.bias = -0.0002;
    this.sun.shadow.normalBias = 0.3;
    scene.add(this.sun, this.sun.target, this.ambient);
  }

  setTime(secondOfDay: number) {
    this.secondOfDay = secondOfDay;
    this.lightHour.value = (((secondOfDay % 86400) + 86400) % 86400) / 3600;
  }

  /** A bounded shadow map follows the camera focus instead of covering the whole city. */
  update(scene: THREE.Scene, focus: THREE.Vector3, distance: number) {
    const day = daylight(this.secondOfDay);
    this.night.value = 1 - day;
    this.streetlights.value = THREE.MathUtils.smoothstep(this.night.value, 0.3, 0.5);
    this.sky
      .copy(NIGHT_SKY)
      .lerp(DAY_SKY, day)
      .lerp(DUSK_SKY, 4 * day * (1 - day) * 0.6);
    if (scene.fog) scene.fog.color.copy(this.sky);
    this.ambient.intensity = 0.38 + (LIGHT.hemisphere - 0.38) * day;
    this.ambient.color.copy(NIGHT_AMBIENT).lerp(DAY_AMBIENT, day);
    this.sun.intensity = LIGHT.sunIntensity * day;
    this.sun.color.copy(WARM).lerp(DAY_SUN, day);
    this.sun.castShadow = day > 0;
    const angle = sunAngle(this.secondOfDay);
    // Focus is world space; lights live under the scene's z reflection.
    this.target.copy(focus);
    scene.worldToLocal(this.target);
    this.sun.target.position.copy(this.target);
    this.sun.position
      .copy(this.target)
      .add(new THREE.Vector3(-Math.cos(angle) * 600, Math.max(0.18, Math.sin(angle)) * 800, 350));
    const radius = THREE.MathUtils.clamp(distance * 0.7, 100, 1400);
    const camera = this.sun.shadow.camera;
    Object.assign(camera, {
      left: -radius,
      right: radius,
      top: radius,
      bottom: -radius,
      near: 1,
      far: 2400,
    });
    camera.updateProjectionMatrix();
  }
}
