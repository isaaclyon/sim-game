// How the bare land looks up close (ADR 0107): rock on what is steep, in faces and layers, under light
// that falls on the land's own slope. The countryside and the land past it share it, so that no line
// shows where one ends. Display only.
import * as THREE from 'three';
import type { Biome } from './biome.ts';

/** Snow lies on slopes this many times as steep before rock shows through. */
const CLINGS = 2.1;
/** Rock begins and ends raggedly: by up to this much of a slope sooner or later. */
const RAGGED = 0.13;
/** From where rock begins, slopes this much steeper are all rock, and these darken. */
const SOFT = 0.045;
const DARKENS = [0.12, 0.42];
/** Metres up from one layer of rock to the next. */
const LAYER = 6.5;
/** How much lighter ground is for the slope it faces the upper left with. */
const SHADE = 1.3;

const PARS = `
uniform vec3 rock, rockDark;
/** The slope rock begins at, the snow line, and how strongly the layers show. */
uniform vec3 rockAt;
float landHash(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }
float landNoise(vec2 p) {
  vec2 i = floor(p), f = p - i;
  f *= f * (3.0 - 2.0 * f);
  return mix(mix(landHash(i), landHash(i + vec2(1.0, 0.0)), f.x),
    mix(landHash(i + vec2(0.0, 1.0)), landHash(i + 1.0), f.x), f.y);
}`;

/** Needs `landRise`, the slope each way; `landFacet`, the same of the triangle
 * (`flat`, or its shade would be speckled); `landHigh`, metres up;
 * `landAt`, the sim point; and `landPixel`, metres to the next pixel. */
const LOOK = `
  float landSteep = length(landRise);
  float landRock = 0.0;
  if (landSteep > rockAt.x - ${(RAGGED * 0.5).toFixed(3)}) {
    float landBreak = landNoise(landAt / 46.0) * 0.6 + landNoise(landAt / 15.0) * 0.4;
    float landHeld = landSteep / (1.0 + ${(CLINGS - 1).toFixed(2)} * smoothstep(rockAt.y, rockAt.y + 40.0, landHigh))
      + (landBreak - 0.5) * ${RAGGED.toFixed(2)};
    // Specks far off would only flicker.
    float landSoft = ${SOFT.toFixed(3)} + min(landPixel * 0.002, 0.08);
    landRock = smoothstep(rockAt.x, rockAt.x + landSoft, landHeld);
    vec3 landStone = mix(rock, rockDark, smoothstep(rockAt.x + ${DARKENS[0]}, rockAt.x + ${DARKENS[1]}, landSteep));
    // Every face a little its own shade, and layers one over the other.
    float landLayer = (landHigh + landBreak * 5.0) / ${LAYER.toFixed(1)};
    float landFine = 1.0 - smoothstep(0.25, 0.8, landPixel * landSteep / ${LAYER.toFixed(1)});
    landStone *= 1.0 + (landHash(landFacet * 61.0) - 0.5) * 0.12
      + (landHash(vec2(floor(landLayer), 7.0)) - 0.5) * rockAt.z * landFine;
    // In a desert a ledge catches the light on top of each layer and shades the foot of the next. On
    // mountains, with their long slopes, they would look like a map's contour lines.
    float landLedge = fract(landLayer);
    landStone *= 1.0 + max(rockAt.z - 0.12, 0.0) * landFine * 0.83
      * (smoothstep(0.78, 0.84, landLedge) - 1.6 * (1.0 - smoothstep(0.1, 0.16, landLedge)));
    diffuseColor.rgb = mix(diffuseColor.rgb, landStone, landRock);
  }
  // Slopes this gentle hardly change how light falls on them, and from above that is all there is to see.
  diffuseColor.rgb *= 1.0 + clamp(dot(landRise, vec2(1.0, -1.0)) * ${SHADE.toFixed(1)}, -0.16, 0.12);`;

const NORMAL = `
  vec2 landFace = reliefLight(mix(landRise, landFacet, landRock * 0.75));
  normal = normalize((viewMatrix * vec4(-landFace.x, 1.0, landFace.y, 0.0)).xyz);`;

type Shader = Pick<THREE.WebGLProgramParametersWithUniforms, 'uniforms' | 'fragmentShader'>;

/** Gives a ground's shader the look of `biome`'s land. `slopes` is GLSL that declares what `LOOK` needs,
 * `pars` what goes before it all; `reliefLight` must be there too. */
export function groundLook(shader: Shader, { ground, rock }: Biome, slopes: string, pars: string) {
  shader.uniforms.rock = { value: new THREE.Color(ground.cliff) };
  shader.uniforms.rockDark = { value: new THREE.Color(ground.cliffDark) };
  shader.uniforms.rockAt = { value: new THREE.Vector3(rock.from, rock.snow, rock.layers) };
  shader.fragmentShader = `${pars}\n${PARS}\n${shader.fragmentShader}`
    .replace('#include <color_fragment>', `#include <color_fragment>\n${slopes}\n${LOOK}`)
    .replace('#include <normal_fragment_begin>', `#include <normal_fragment_begin>\n${NORMAL}`);
}
