// Display-only sky behind everything: a gradient following the game clock, the sun and moon,
// stars and drifting clouds. It is drawn first, around the camera and without depth, so land
// and the city always cover it and it needs no size. The camera never looks far above the
// horizon (see `maxTilt` in camera.ts), so all of it is composed within about 25° of it.
import * as THREE from 'three';
import { cloudGeometry } from './clouds.ts';
import { daylight, type Lighting, moonDirection, sunDirection } from './lighting.ts';
import { SKY_LOOK } from './palette.ts';
import { rng } from './scenery/noise.ts';

/** Turns with the camera but ignores its position; drawn before the ground (-11 and up). */
const PROJECT = 'gl_Position = projectionMatrix * vec4(mat3(modelViewMatrix) * position, 1.0);';
const ORDER = -30;
const BEHIND = { depthTest: false, depthWrite: false };
const STARS = 900;
/** Radians a real second: a full circle in about two hours. */
const CLOUD_DRIFT = 0.0009;

const colors = (day: number, dusk: number, night: number) => ({
  day: new THREE.Color(day),
  dusk: new THREE.Color(dusk),
  night: new THREE.Color(night),
});
const ZENITH = colors(...SKY_LOOK.zenith);
const CLOUD_LIT = colors(...SKY_LOOK.cloudLit);
const CLOUD_SHADE = colors(...SKY_LOOK.cloudShade);

/** 0 by day and night, 1 at the middle of sunrise and sunset. */
export function twilight(secondOfDay: number): number {
  const day = daylight(secondOfDay);
  return 4 * day * (1 - day);
}

export class Sky {
  readonly group = new THREE.Group();
  private readonly zenith = new THREE.Color();
  private readonly lit = new THREE.Color();
  private readonly shade = new THREE.Color();
  private readonly sun = new THREE.Vector3();
  private readonly moon = new THREE.Vector3();
  private readonly cloudLight = new THREE.Vector3();
  private readonly night = { value: 0 };
  private readonly dusk = { value: 0 };
  private readonly overcast = { value: 0 };
  private readonly clouds: THREE.Mesh;
  private readonly horizon: THREE.Color;

  /** `horizon` is the fog's colour, shared so distant land melts into the sky. */
  constructor(horizon: THREE.Color) {
    this.horizon = horizon;
    const shared = {
      horizon: { value: horizon },
      moon: { value: this.moon },
      night: this.night,
      overcast: this.overcast,
    };
    const dome = new THREE.Mesh(
      new THREE.IcosahedronGeometry(10, 3),
      new THREE.ShaderMaterial({
        ...BEHIND,
        side: THREE.DoubleSide,
        uniforms: {
          ...shared,
          zenith: { value: this.zenith },
          sun: { value: this.sun },
          dusk: this.dusk,
          sunColor: { value: new THREE.Color(SKY_LOOK.sun) },
          glowColor: { value: new THREE.Color(SKY_LOOK.glow) },
          moonColor: { value: new THREE.Color(SKY_LOOK.moon) },
        },
        vertexShader: `varying vec3 vDirection;
          void main() { vDirection = position; ${PROJECT} }`,
        fragmentShader: `uniform vec3 horizon, zenith, sun, moon, sunColor, glowColor, moonColor;
          uniform float night, dusk, overcast;
          varying vec3 vDirection;
          float disc(vec3 d, vec3 at, float radius) {
            return 1.0 - smoothstep(radius * 0.94, radius, distance(d, at));
          }
          void main() {
            vec3 d = normalize(vDirection);
            float up = max(d.y, 0.0);
            vec3 color = mix(horizon, zenith, 1.0 - exp(-up * 5.0));
            float open = 1.0 - smoothstep(0.2, 0.9, overcast);
            float toSun = max(dot(d, sun), 0.0);
            color = mix(color, glowColor, open * dusk * (0.55 * pow(toSun, 6.0) + 0.3 * pow(toSun, 60.0)));
            color += open * (1.0 - night) * 0.12 * pow(toSun, 40.0);
            float above = smoothstep(-0.004, 0.004, d.y);
            color = mix(color, sunColor, open * above * (1.0 - night * night) * disc(d, sun, 0.035));
            color += open * night * above * vec3(0.025, 0.04, 0.075) * exp(-distance(d, moon) * 9.0);
            color = mix(color, moonColor, open * above * night * disc(d, moon, 0.026));
            // A little noise hides colour bands in the dark gradient.
            float noise = fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453);
            gl_FragColor = vec4(color, 1.0);
            #include <colorspace_fragment>
            gl_FragColor.rgb += (noise - 0.5) / 255.0;
          }`,
      }),
    );
    const stars = new THREE.Points(
      starGeometry(),
      new THREE.ShaderMaterial({
        ...BEHIND,
        // Not `transparent`: that would draw them after, and over, the city.
        blending: THREE.AdditiveBlending,
        uniforms: {
          ...shared,
          pixelRatio: { value: Math.min(globalThis.devicePixelRatio ?? 1, 2) },
        },
        vertexShader: `attribute float brightness;
          uniform vec3 moon;
          uniform float night, overcast, pixelRatio;
          varying float vGlow;
          void main() {
            vec3 d = normalize(position);
            vGlow = (1.0 - overcast) * brightness * smoothstep(0.6, 1.0, night) * smoothstep(0.01, 0.14, d.y)
              * smoothstep(0.03, 0.06, distance(d, moon));
            gl_PointSize = (1.0 + 1.6 * brightness * brightness) * pixelRatio;
            ${PROJECT}
          }`,
        fragmentShader: `varying float vGlow;
          void main() {
            float edge = 1.0 - smoothstep(0.3, 0.5, distance(gl_PointCoord, vec2(0.5)));
            gl_FragColor = vec4(vec3(0.85, 0.91, 1.0) * vGlow, edge);
            #include <colorspace_fragment>
          }`,
      }),
    );
    this.clouds = new THREE.Mesh(
      cloudGeometry(),
      new THREE.ShaderMaterial({
        ...BEHIND,
        uniforms: {
          ...shared,
          lit: { value: this.lit },
          shade: { value: this.shade },
          light: { value: this.cloudLight },
        },
        vertexShader: `uniform vec3 light, lit, shade, horizon;
          varying vec3 vColor;
          void main() {
            float facing = 0.5 + 0.5 * dot(normal, light);
            float haze = exp(-max(normalize(position).y, 0.0) * 9.0);
            vColor = mix(mix(shade, lit, facing), horizon, haze);
            ${PROJECT}
          }`,
        fragmentShader: `varying vec3 vColor;
          void main() {
            gl_FragColor = vec4(vColor, 1.0);
            #include <colorspace_fragment>
          }`,
      }),
    );
    for (const [i, object] of [dome, stars, this.clouds].entries()) {
      object.renderOrder = ORDER + i;
      object.frustumCulled = false;
      this.group.add(object);
    }
  }

  /** Only the GPU holds the cloud vertices. The same seed rebuilds every puff. */
  restore() {
    this.clouds.geometry.dispose();
    this.clouds.geometry = cloudGeometry();
  }

  /** The sky at a game time; `seconds` of real time drift the clouds (hold it for no motion). */
  update({ secondOfDay, overcast }: Pick<Lighting, 'secondOfDay' | 'overcast'>, seconds: number) {
    const day = daylight(secondOfDay);
    const dusk = twilight(secondOfDay);
    this.night.value = 1 - day;
    this.dusk.value = dusk;
    for (const [out, c] of [
      [this.zenith, ZENITH],
      [this.lit, CLOUD_LIT],
      [this.shade, CLOUD_SHADE],
    ] as const)
      out
        .copy(c.night)
        .lerp(c.day, day)
        .lerp(c.dusk, dusk * 0.7);
    this.overcast.value = overcast;
    // Under a closed sky the horizon's grey goes all the way up, and clouds hardly stand out from it.
    this.zenith.lerp(this.horizon, overcast * 0.85);
    this.lit.lerp(this.horizon, overcast * 0.7);
    this.shade.lerp(this.horizon, overcast * 0.55).multiplyScalar(1 - 0.12 * overcast);
    sunDirection(secondOfDay, this.sun);
    moonDirection(secondOfDay, this.moon);
    const drift = (seconds * CLOUD_DRIFT) % (Math.PI * 2);
    this.clouds.rotation.y = drift;
    // Light in the turned clouds' own frame, always partly from above.
    this.cloudLight.copy(day > 0 ? this.sun : this.moon);
    this.cloudLight.y = Math.max(this.cloudLight.y, 0) + 0.8;
    this.cloudLight.normalize().applyAxisAngle(THREE.Object3D.DEFAULT_UP, -drift);
  }
}

/** Fixed stars from the horizon to a little above the highest view. */
function starGeometry(): THREE.BufferGeometry {
  const r = rng(903);
  const positions = new Float32Array(STARS * 3);
  const brightness = new Float32Array(STARS);
  for (let i = 0; i < STARS; i++) {
    const [turn, y] = [r() * Math.PI * 2, r() * 0.6];
    const flat = Math.sqrt(1 - y * y) * 10;
    positions.set([Math.cos(turn) * flat, y * 10, Math.sin(turn) * flat], i * 3);
    brightness[i] = 0.25 + 0.75 * r() ** 3;
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute('position', new THREE.BufferAttribute(positions, 3));
  geometry.setAttribute('brightness', new THREE.BufferAttribute(brightness, 1));
  return geometry;
}
