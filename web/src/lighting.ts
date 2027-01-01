// Display-only lighting: the simulation's secondOfDay is the only time input.
import * as THREE from 'three';
import { HOUR_STEPS } from './building-kit/mesh.ts';
import { LIGHT, SKY, SKY_LOOK } from './palette.ts';

const NIGHT_SKY = new THREE.Color(0x101c35);
const DAY_SKY = new THREE.Color(SKY);
const DUSK_SKY = new THREE.Color(SKY_LOOK.dusk);
const WARM = new THREE.Color(0xff9e54);
const DAY_AMBIENT = new THREE.Color(LIGHT.sky);
const NIGHT_AMBIENT = new THREE.Color(0x6b8fd4);
const DAY_GROUND = new THREE.Color(LIGHT.groundBounce);
const DUSK_GROUND = new THREE.Color(0x6b4c3b);
const NIGHT_GROUND = new THREE.Color(0x2d241c);
const DAY_SUN = new THREE.Color(LIGHT.sun);
const MOON_COLOR = new THREE.Color(0x9bbcff);
const DAY_FILL = new THREE.Color(0x9fc2f5);
const DUSK_FILL = new THREE.Color(0xd992a8);
const NIGHT_FILL = new THREE.Color(0xffb86b);
const MOON_INTENSITY = 0.42;
const CLOUD_SKY = new THREE.Color(0xaab4bb);
const CLOUDED = new THREE.Color();

/** Smooth sunrise 05:00–07:00 and sunset 17:00–19:00; continuous across midnight. */
export function daylight(secondOfDay: number): number {
  const hour = (((secondOfDay % 86400) + 86400) % 86400) / 3600;
  return THREE.MathUtils.smoothstep(hour, 5, 7) * (1 - THREE.MathUtils.smoothstep(hour, 17, 19));
}

/** Mid-morning: full daylight, with shadows long enough to show shapes. */
const HELD_TIME = 10 * 3600;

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
 *
 * Also adds subtle ground-contact AO on building bases and, when `streetlights` is supplied,
 * warm street-level upward light bounce on lower vertical walls at night.
 */
export function compactMaterial<T extends THREE.MeshLambertMaterial>(
  material: T,
  streetlights?: { value: number },
): T {
  const { onBeforeCompile } = material;
  const key = material.customProgramCacheKey.bind(material);
  material.flatShading = true;
  material.customProgramCacheKey = () => `${key()}-compact${streetlights ? '-streetbounce' : ''}`;
  material.onBeforeCompile = (shader, renderer) => {
    onBeforeCompile.call(material, shader, renderer);
    if (streetlights) shader.uniforms.streetlights = streetlights;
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
    const bounceUniform = streetlights ? 'uniform float streetlights;\n' : '';
    const bounceCode = streetlights
      ? `totalEmissiveRadiance += vec3( 0.24, 0.15, 0.06 ) * streetlights * wallMask * exp( -max( flatWorldPosition.y, 0.0 ) / 5.5 ) * diffuseColor.rgb;`
      : '';
    shader.fragmentShader =
      `${bounceUniform}#if defined( USE_SHADOWMAP ) && NUM_DIR_LIGHT_SHADOWS > 0
      uniform mat4 directionalShadowMatrix[ NUM_DIR_LIGHT_SHADOWS ];
    #endif
    ${shader.fragmentShader}`.replace(
        '#include <lights_fragment_begin>',
        `// The view matrix is a rotation plus a translation, so its transpose undoes the rotation.
      vec3 flatWorldNormal = ( vec4( normal, 0.0 ) * viewMatrix ).xyz;
      vec3 flatWorldPosition = cameraPosition + ( vec4( - vViewPosition, 0.0 ) * viewMatrix ).xyz;
      float wallMask = 1.0 - abs( flatWorldNormal.y );
      float contactAo = mix( 1.0, 0.84 + 0.16 * smoothstep( 0.0, 2.2, flatWorldPosition.y ), wallMask );
      diffuseColor.rgb *= contactAo * ( 1.0 + 0.05 * max( flatWorldNormal.y, 0.0 ) );
      ${bounceCode}
      ${lights}`,
      );
  };
  return material;
}

/** One-channel depth target for PCF shadow maps (saves 12 MiB vs RGBA colour attachment). */
function attachShadowMap(light: THREE.DirectionalLight, size: number) {
  light.castShadow = true;
  light.shadow.mapSize.set(size, size);
  const depthTexture = new THREE.DepthTexture(size, size, THREE.UnsignedIntType);
  depthTexture.compareFunction = THREE.LessEqualCompare;
  depthTexture.magFilter = depthTexture.minFilter = THREE.LinearFilter;
  light.shadow.map = new THREE.WebGLRenderTarget(size, size, {
    format: THREE.RedFormat,
    depthTexture,
  });
  light.shadow.bias = -0.0002;
  light.shadow.normalBias = 0.3;
}

export class Lighting {
  readonly night = { value: 0 };
  /** Streetlights switch on together as dusk deepens, rather than fading in with the sky. */
  readonly streetlights = { value: 0 };
  readonly lightHour = { value: 6 };
  readonly sky = new THREE.Color(SKY);
  readonly sun = new THREE.DirectionalLight(LIGHT.sun, LIGHT.sunIntensity);
  /** Cool silver-blue moonlight casting soft directional shadows once the sun sets. */
  readonly moon = new THREE.DirectionalLight(MOON_COLOR, 0);
  /** Shadowless opposite-side fill: sky bounce by day, warm urban glow by night. */
  readonly fill = new THREE.DirectionalLight(DAY_FILL, 0.3);
  readonly ambient = new THREE.HemisphereLight(LIGHT.sky, LIGHT.groundBounce, LIGHT.hemisphere);
  /** The time of day the light shows: the city's, noon before there is one, or `HELD_TIME` while it is held. */
  secondOfDay = 43200;
  /** How far clouds shut out the sun and moon, 0 to 1; see `seasons/`. */
  overcast = 0;
  private clock = 43200;
  private held = false;
  private readonly target = new THREE.Vector3();

  constructor(scene: THREE.Scene) {
    scene.background = this.sky;
    attachShadowMap(this.sun, 2048);
    attachShadowMap(this.moon, 1024);
    this.moon.castShadow = false;
    // They follow the camera's focus, which is on the ground already.
    for (const light of [this.sun, this.moon, this.fill]) light.target.userData.level = true;
    scene.add(
      this.sun,
      this.sun.target,
      this.moon,
      this.moon.target,
      this.fill,
      this.fill.target,
      this.ambient,
    );
  }

  /** Material for compact tiled buildings: scheduled windows, contact AO and night street bounce. */
  buildingMaterial(): THREE.MeshLambertMaterial {
    return compactMaterial(nightMaterial(this.night, this.lightHour), this.streetlights);
  }

  /** Whichever directional light is currently casting shadows (sun by day, moon by night). */
  get shadowLight(): THREE.DirectionalLight {
    return this.sun.castShadow ? this.sun : this.moon;
  }

  setTime(clock: number) {
    this.clock = clock;
    const secondOfDay = this.held ? HELD_TIME : clock;
    this.secondOfDay = secondOfDay;
    this.lightHour.value = (((secondOfDay % 86400) + 86400) % 86400) / 3600;
  }

  /** Keeps it light whatever the city's clock says; false goes back to the clock. */
  holdDay(on: boolean) {
    this.held = on;
    this.setTime(this.clock);
  }

  /** A bounded shadow map follows the camera focus instead of covering the whole city. */
  update(scene: THREE.Scene, focus: THREE.Vector3, distance: number) {
    const day = daylight(this.secondOfDay);
    const dusk = 4 * day * (1 - day);
    this.night.value = 1 - day;
    this.streetlights.value = THREE.MathUtils.smoothstep(this.night.value, 0.3, 0.5);
    this.sky
      .copy(NIGHT_SKY)
      .lerp(DAY_SKY, day)
      .lerp(DUSK_SKY, dusk * 0.65);
    const { overcast } = this;
    this.sky.lerp(CLOUDED.copy(CLOUD_SKY).multiplyScalar(0.035 + 0.965 * day), overcast * 0.75);
    const clear = 1 - 0.68 * overcast;
    if (scene.fog) scene.fog.color.copy(this.sky);
    this.ambient.intensity = 0.32 + (LIGHT.hemisphere - 0.32) * day;
    this.ambient.color.copy(NIGHT_AMBIENT).lerp(DAY_AMBIENT, day);
    this.ambient.groundColor
      .copy(NIGHT_GROUND)
      .lerp(DAY_GROUND, day)
      .lerp(DUSK_GROUND, dusk * 0.6);

    const angle = sunAngle(this.secondOfDay);
    // Focus is world space; lights live under the scene's z reflection.
    this.target.copy(focus);
    scene.worldToLocal(this.target);

    // Primary sun light (daytime & twilight).
    this.sun.intensity = LIGHT.sunIntensity * day * clear;
    this.sun.color.copy(WARM).lerp(DAY_SUN, day ** 0.7);
    this.sun.castShadow = day > 0;
    this.sun.target.position.copy(this.target);
    this.sun.position
      .copy(this.target)
      .add(new THREE.Vector3(-Math.cos(angle) * 600, Math.max(0.12, Math.sin(angle)) * 800, 350));

    // Moonlight takes over shadow casting cleanly at night (at most one shadow map active).
    const moonPower = THREE.MathUtils.smoothstep(this.night.value, 0.6, 1.0);
    this.moon.intensity = MOON_INTENSITY * moonPower * clear;
    this.moon.castShadow = day === 0 && moonPower > 0;
    this.moon.target.position.copy(this.target);
    this.moon.position
      .copy(this.target)
      .add(
        new THREE.Vector3(
          Math.cos(angle) * 600,
          Math.max(0.28, -Math.sin(angle) * 0.75) * 650,
          350,
        ),
      );

    // Opposite-side fill light gives shaded building faces cool sky or warm city-bounce depth.
    this.fill.color
      .copy(NIGHT_FILL)
      .lerp(DAY_FILL, day)
      .lerp(DUSK_FILL, dusk * 0.55);
    this.fill.intensity = 0.22 + 0.14 * day + 0.08 * dusk;
    this.fill.target.position.copy(this.target);
    const keyX = day > 0 ? Math.cos(angle) : -Math.cos(angle);
    this.fill.position.copy(this.target).add(new THREE.Vector3(keyX * 450, 260, -320));

    const radius = THREE.MathUtils.clamp(distance * 0.7, 100, 1400);
    for (const light of [this.sun, this.moon]) {
      const camera = light.shadow.camera;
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
}
