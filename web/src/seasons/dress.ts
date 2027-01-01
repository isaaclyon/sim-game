// The look of the year on everything that stands in town: snow on whatever faces up, leaves and grass
// by the season, wet roads, and fog lying over the rivers. Materials are made without any of it, and
// learn it here the first time they are drawn. Display only.
import * as THREE from 'three';
import { TREES } from '../palette.ts';
import type { Conditions } from './weather.ts';

/** How something takes the year; put it in `userData.season` of a material, or of an object for all
 * that is in it:
 * - `built`, the default: snow lies on it
 * - `ground`: and its greens turn
 * - `canopy`: round crowns, one to an instance
 * - `garden`: ground whose crowns are told by their colours, `TREES.garden` and `TREES.park`
 * - `road`: cleared of most of its snow, and it shines when wet
 * - `bare`: only fog hides it */
export type Kind = 'built' | 'ground' | 'canopy' | 'garden' | 'road' | 'bare';
const SNOW_SHARE: Record<Kind, number> = {
  built: 1,
  ground: 1,
  canopy: 0.85,
  garden: 1,
  road: 0.34,
  bare: 0,
};

export const seasonUniforms = {
  /** Blossom, fresh, turned and bare leaves. */
  seasonLeaves: { value: new THREE.Vector4() },
  /** How snowy, how wet, and how foggy. */
  seasonSky: { value: new THREE.Vector3() },
  /** What grass turns to, and by how much. */
  seasonGrass: { value: new THREE.Vector4(1, 1, 1, 0) },
  /** What wet ground mirrors, and the colour of fog. */
  seasonShine: { value: new THREE.Color() },
  mistColor: { value: new THREE.Color() },
  /** Where fog lies, 0 to 1, over `mistBox`: its corner and its size. */
  mistMap: { value: null as THREE.Texture | null },
  mistBox: { value: new THREE.Vector4(0, 0, 1, 1) },
  /** Seconds, for what drifts. */
  seasonTime: { value: 0 },
};

const rgb = (hex: number) => {
  const { r, g, b } = new THREE.Color(hex);
  return `vec3(${[r, g, b].map((v) => v.toFixed(4)).join(', ')})`;
};

const VERTEX_PARS = `
varying vec2 vLeaf;
bool leafIs(vec3 a, vec3 b) { vec3 d = a - b; return dot(d, d) < 0.00012; }
float leafHash(vec2 p) { return fract(sin(dot(floor(p * 4.0), vec2(12.9898, 78.233))) * 43758.5453); }`;

/** `vLeaf`: which tree it is, 0 to 1, -1 for none and -2 for an evergreen, and whether someone planted it. */
const CANOPY_LEAF = `
  vLeaf = vec2(0.5, 0.0);
  #ifdef USE_INSTANCING
    vLeaf.x = leafHash(instanceMatrix[3].xz);
  #endif
  #ifdef USE_INSTANCING_COLOR
    if (leafIs(instanceColor.rgb, ${rgb(TREES.street)})) vLeaf.y = 1.0;
  #endif`;
const GARDEN_LEAF = `
  vLeaf = vec2(-1.0, 1.0);
  #ifdef USE_COLOR
  ${[...TREES.garden, ...TREES.park]
    .map(
      (hex, i) =>
        `if (leafIs(vColor.rgb, ${rgb(hex)})) vLeaf.x = ${[0.1, 0.72, 0.45, 0.25, 0.88, 0.3, 0.6, 0.05][i]};`,
    )
    .join('\n  ')}
  ${TREES.evergreen.map((hex) => `if (leafIs(vColor.rgb, ${rgb(hex)})) vLeaf.x = -2.0;`).join('\n  ')}
  #endif`;

const PARS = `
uniform vec4 seasonLeaves, seasonGrass, mistBox;
uniform vec3 seasonSky, seasonShine, mistColor;
uniform sampler2D mistMap;
uniform float seasonTime;
float yearHash(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }
float yearNoise(vec2 p) {
  vec2 i = floor(p), f = p - i;
  f *= f * (3.0 - 2.0 * f);
  return mix(mix(yearHash(i), yearHash(i + vec2(1.0, 0.0)), f.x),
    mix(yearHash(i + vec2(0.0, 1.0)), yearHash(i + 1.0), f.x), f.y);
}`;

const LEAF_PARS = `
varying vec2 vLeaf;
vec3 leafNow(vec3 c, float tree, float planted) {
  float other = fract(tree * 7.31);
  vec3 petals = other < 0.6 ? ${rgb(0xf3b3c6)} : ${rgb(0xf7ece6)};
  c = mix(c, c * vec3(1.12, 1.14, 0.72), seasonLeaves.y * 0.7);
  c = mix(c, petals, seasonLeaves.x * step(fract(tree * 3.17), planted > 0.5 ? 0.5 : 0.07) * 0.92);
  vec3 gold = other < 0.3 ? ${rgb(0xb9482c)} : other < 0.62 ? ${rgb(0xd5812f)} : ${rgb(0xddb244)};
  // Some turn first, and a few hardly at all.
  float turned = smoothstep(tree * 0.5, tree * 0.5 + 0.45, seasonLeaves.z) * (tree > 0.93 ? 0.3 : 0.9);
  c = mix(c, gold, turned);
  return mix(c, ${rgb(0x87796a)}, seasonLeaves.w * 0.9);
}`;

const GRASS = `
    float green = diffuseColor.g > 0.001
      ? smoothstep(-0.02, 0.16, 1.0 - diffuseColor.r / diffuseColor.g)
        * smoothstep(0.12, 0.35, 1.0 - diffuseColor.b / diffuseColor.g)
      : 0.0;
    float tone = dot(diffuseColor.rgb, vec3(0.3, 0.6, 0.1));
    diffuseColor.rgb = mix(diffuseColor.rgb, tone * seasonGrass.rgb, green * seasonGrass.a);`;

const snow = (share: number) => `
    if (seasonSky.x > 0.0) {
      // Patches meet as it gets deeper. Far off they would only flicker.
      float fine = 1.0 - smoothstep(0.3, 1.4, length(fwidth(yearAt.xz)));
      float patchy = yearNoise(yearAt.xz * 0.06) * 0.5
        + mix(0.25, yearNoise(yearAt.xz * 0.55) * 0.5, fine);
      float deep = seasonSky.x * ${share.toFixed(2)};
      float lies = smoothstep(0.28, 0.62, yearUp.y)
        * smoothstep(patchy * 0.75, patchy * 0.75 + 0.3, deep * 1.05);
      diffuseColor.rgb = mix(diffuseColor.rgb, ${rgb(0xeef3f8)}, lies * 0.94);
    }`;

const WET = `
    if (seasonSky.y > 0.0) {
      vec3 sight = normalize(cameraPosition - yearAt);
      float puddle = smoothstep(0.42, 0.7, yearNoise(yearAt.xz * 0.23) * 0.7 + yearNoise(yearAt.xz * 1.1) * 0.3);
      diffuseColor.rgb *= 1.0 - seasonSky.y * (0.3 + 0.16 * puddle);
      totalEmissiveRadiance += seasonShine * seasonSky.y * (0.25 + 0.75 * puddle)
        * (0.04 + 0.7 * pow(1.0 - clamp(sight.y, 0.0, 1.0), 3.0));
    }`;

/** Fog lies level, whatever the land does, and thicker to look along than down into. */
const MIST = `
  if (seasonSky.z > 0.0) {
    vec3 mistAt = cameraPosition + (vec4(-vViewPosition, 0.0) * viewMatrix).xyz;
    vec2 over = (vec2(mistAt.x, -mistAt.z) - mistBox.xy) / mistBox.zw;
    if (over == clamp(over, 0.0, 1.0)) {
      float lies = texture2D(mistMap, over).r * seasonSky.z;
      if (lies > 0.0) {
        vec2 drift = vec2(seasonTime * 1.3, seasonTime * 0.5);
        float billow = yearNoise((mistAt.xz + drift) / 95.0) * 0.65 + yearNoise((mistAt.xz - drift) / 34.0) * 0.35;
        vec3 sight = cameraPosition - mistAt;
        float far = length(sight);
        float thick = lies * (0.16 + 0.85 * smoothstep(0.2, 0.85, billow)) * (1.0 - smoothstep(3.0, 13.0 + 14.0 * billow, mistAt.y));
        float through = min(1.0 / max(abs(sight.y) / far, 0.001), 4.5) * smoothstep(5.0, 160.0, far);
        outgoingLight = mix(outgoingLight, mistColor, 1.0 - exp(-thick * through * 0.5));
      }
    }
  }
#include <opaque_fragment>`;

const dressed = new WeakSet<THREE.Material>();

/** For a copy whose `onBeforeCompile` calls the original's: it has the year's look with it. */
export function dressedWith(copy: THREE.Material, original: THREE.Material) {
  if (dressed.has(original)) dressed.add(copy);
}

/** Teaches a lit material the year. Others, such as signs, lamps and overlays, are left as they are. */
export function dress(material: THREE.Material, inherited: Kind = 'built') {
  if (dressed.has(material) || !(material instanceof THREE.MeshLambertMaterial)) return;
  dressed.add(material);
  const kind: Kind = material.userData.season ?? inherited;
  const compile = material.onBeforeCompile;
  const key = material.customProgramCacheKey.bind(material);
  const own = key();
  const leafy = kind === 'canopy' || kind === 'garden';
  const parts = [
    leafy
      ? 'if (vLeaf.x >= 0.0) diffuseColor.rgb = leafNow(diffuseColor.rgb, vLeaf.x, vLeaf.y);\n    else if (vLeaf.x > -1.5) {'
      : '',
    kind === 'ground' || kind === 'garden' ? GRASS : '',
    leafy ? '}' : '',
    SNOW_SHARE[kind] ? snow(SNOW_SHARE[kind]) : '',
    kind === 'road' ? WET : '',
  ].join('\n');
  material.customProgramCacheKey = () => `${own}${key()}-year-${kind}`;
  material.onBeforeCompile = (shader, renderer) => {
    compile.call(material, shader, renderer);
    if (shader.uniforms.seasonSky) return;
    Object.assign(shader.uniforms, seasonUniforms);
    if (leafy)
      shader.vertexShader = `${VERTEX_PARS}\n${shader.vertexShader}`.replace(
        '#include <begin_vertex>',
        `#include <begin_vertex>\n${kind === 'canopy' ? CANOPY_LEAF : GARDEN_LEAF}`,
      );
    shader.fragmentShader = `${PARS}\n${leafy ? LEAF_PARS : ''}\n${shader.fragmentShader}`
      .replace(
        '#include <lights_lambert_fragment>',
        `{
    vec3 yearAt = cameraPosition + (vec4(-vViewPosition, 0.0) * viewMatrix).xyz;
    vec3 yearUp = (vec4(normal, 0.0) * viewMatrix).xyz;
    ${parts}
  }
#include <lights_lambert_fragment>`,
      )
      .replace('#include <opaque_fragment>', MIST);
  };
  material.needsUpdate = true;
}

/** Dresses what is new in `scene`. Call before each frame, and before `drape`. */
export function dressAll(scene: THREE.Object3D, kind: Kind = 'built') {
  for (const child of scene.children) {
    const own: Kind = child.userData.season ?? kind;
    if (child instanceof THREE.Mesh) for (const m of [child.material].flat()) dress(m, own);
    dressAll(child, own);
  }
}

const SPRING = new THREE.Vector4(0.9, 1.12, 0.42, 0.45);
const SUMMER = new THREE.Vector4(1.06, 1.0, 0.5, 0.12);
const AUTUMN = new THREE.Vector4(1.16, 0.98, 0.46, 0.6);
const WINTER = new THREE.Vector4(1.08, 0.96, 0.66, 0.72);
/** From the middle of one season to the next. */
const GRASSES = [SPRING, SUMMER, AUTUMN, WINTER];

/** Shows `now`, at `seconds` of real time. `leafy` is false where the land stays as it is all year. */
export function wear(now: Conditions, seconds: number, leafy = true) {
  const u = seasonUniforms;
  u.seasonLeaves.value.set(now.blossom, now.fresh, now.turn, now.bare);
  u.seasonSky.value.set(now.snow, now.wet, u.mistMap.value ? now.mist : 0);
  const at = now.year + 3.5;
  u.seasonGrass.value
    .copy(GRASSES[Math.floor(at) % 4])
    .lerp(GRASSES[Math.floor(at + 1) % 4], at % 1);
  if (!leafy) u.seasonGrass.value.w = 0;
  u.seasonTime.value = seconds;
}
