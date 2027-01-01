// Rain and snow: drops in a box that goes where the camera goes. Each keeps its own place in the world
// while it falls, so the camera moves through them. Display only.
import * as THREE from 'three';
import { rng } from '../scenery/noise.ts';
import type { Conditions } from './weather.ts';

const DROPS = 5200;
const FLAKES = 7000;

const PLACE = `
uniform float time, wind;
uniform vec3 tint;
varying float vSeen;
/** Where a drop is now, from its place in the box; "falls" is metres a second. */
vec3 dropAt(vec3 seed, vec3 box, vec3 falls) {
  vec3 at = mod(seed * box + falls * time - cameraPosition, box) - 0.5 * box;
  vec3 edge = abs(at) / (0.5 * box);
  vSeen = (1.0 - smoothstep(0.7, 1.0, max(edge.x, max(edge.y, edge.z)))) * smoothstep(1.5, 6.0, length(at));
  return cameraPosition + at;
}`;
const PAINT = { transparent: true, depthWrite: false };

/** `each` vertices per drop, the last number telling them apart. */
function drops(count: number, each: number): THREE.BufferGeometry {
  const random = rng(count);
  const seeds = new Float32Array(count * each * 4);
  for (let i = 0; i < count; i++) {
    const seed = [random(), random(), random()];
    for (let k = 0; k < each; k++)
      seeds.set([...seed, each > 1 ? k : random()], (i * each + k) * 4);
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.BufferAttribute(new Float32Array(count * each * 3), 3));
  g.setAttribute('seed', new THREE.BufferAttribute(seeds, 4));
  return g;
}

export class Falling {
  readonly group = new THREE.Group();
  private readonly shared = {
    time: { value: 0 },
    wind: { value: 0 },
    tint: { value: new THREE.Color() },
    /** Pixels a flake a metre wide is from a metre off. */
    pixels: { value: 1 },
  };
  private readonly rain = new THREE.LineSegments(
    drops(DROPS, 2),
    new THREE.ShaderMaterial({
      ...PAINT,
      uniforms: this.shared,
      vertexShader: `${PLACE}
        attribute vec4 seed;
        void main() {
          vec3 falls = vec3(7.0 * wind, -34.0 - 8.0 * fract(seed.x * 7.0), 2.0 * wind);
          vec3 at = dropAt(seed.xyz, vec3(74.0, 52.0, 74.0), falls) + seed.w * falls * 0.032;
          gl_Position = projectionMatrix * viewMatrix * vec4(at, 1.0);
        }`,
      fragmentShader: `uniform vec3 tint; varying float vSeen;
        void main() { gl_FragColor = vec4(tint, 0.34 * vSeen);
          #include <colorspace_fragment>
        }`,
    }),
  );
  private readonly snow = new THREE.Points(
    drops(FLAKES, 1),
    new THREE.ShaderMaterial({
      ...PAINT,
      uniforms: this.shared,
      vertexShader: `${PLACE}
        uniform float pixels;
        attribute vec4 seed;
        void main() {
          vec3 falls = vec3(3.5 * wind, -1.9 - 1.1 * seed.w, 1.2 * wind);
          vec3 at = dropAt(seed.xyz, vec3(82.0, 56.0, 82.0), falls);
          at.xz += 0.5 * vec2(sin(time * 1.1 + seed.w * 40.0), cos(time * 0.9 + seed.x * 40.0));
          gl_Position = projectionMatrix * viewMatrix * vec4(at, 1.0);
          gl_PointSize = clamp((0.07 + 0.07 * seed.w) * pixels / gl_Position.w, 1.5, 14.0);
        }`,
      fragmentShader: `uniform vec3 tint; varying float vSeen;
        void main() {
          float edge = 1.0 - smoothstep(0.25, 0.5, distance(gl_PointCoord, vec2(0.5)));
          gl_FragColor = vec4(tint, 0.9 * edge * vSeen);
          #include <colorspace_fragment>
        }`,
    }),
  );

  constructor() {
    for (const o of [this.rain, this.snow]) {
      o.frustumCulled = false;
      o.visible = false;
      // Over everything in town.
      o.renderOrder = 40;
      this.group.add(o);
    }
  }

  /** `light` is what shows them, and `pixels` how many tall the view is. */
  update(now: Conditions, seconds: number, light: THREE.Color, fov: number, pixels: number) {
    const { time, wind, tint } = this.shared;
    // Short enough for the shader to still tell a hundredth of a second.
    time.value = seconds % 4096;
    // Steady while it blows: drops would jump if all of their path changed at once.
    wind.value = now.wind > 0 ? 0.8 : 0;
    tint.value.copy(light);
    this.shared.pixels.value = pixels / (2 * Math.tan(THREE.MathUtils.degToRad(fov) / 2));
    for (const [o, much, most] of [
      [this.rain, now.rain, DROPS * 2],
      [this.snow, now.snowfall, FLAKES],
    ] as const) {
      o.visible = much > 0;
      o.geometry.setDrawRange(0, 2 * Math.ceil((much * most) / 2));
    }
  }
}
