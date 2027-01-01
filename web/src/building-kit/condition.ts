import * as THREE from 'three';
import { Zone } from '../protocol.ts';

/** Dev-only colour study, never a command or stored in the city. */
export function study(
  of: { data: Float32Array; ids: Uint32Array } | undefined,
  looks: Int8Array,
): Int8Array {
  if (!import.meta.env.DEV || !of) return looks;
  const { data, ids } = of;
  const params = new URLSearchParams(location.search);
  const mode = params.get('homes');
  if (!params.has('test') || !mode) return looks;
  const out = looks.slice();
  for (let i = 0, o = 0; i < ids.length; i++, o += 6 + data[o + 5] * 2) {
    const z = data[o];
    if (
      z !== Zone.ResidentialLow &&
      z !== Zone.ResidentialHigh &&
      z !== Zone.Mixed &&
      z !== Zone.Townhouse &&
      z !== Zone.Plex &&
      z !== Zone.WalkUp
    )
      continue;
    if (mode === 'street') {
      let x = 0;
      for (let j = 0; j < data[o + 5]; j++) x += data[o + 6 + 2 * j];
      out[i] = THREE.MathUtils.euclideanModulo(Math.floor(x / data[o + 5] / 40), 3) - 1;
    }
    if (mode === 'worn') out[i] = -1;
    if (mode === 'plain') out[i] = 0;
    if (mode === 'kept') out[i] = 1;
  }
  return out;
}

/** A signed byte per visible vertex. Tint the original paint, including at far LOD, without
 * replacing any geometry, picking data, light schedule or shadow. World-space blocks of old
 * tiles and rain streaks stay put when changing view or level of detail. */
export function homeMaterial(material: THREE.MeshLambertMaterial) {
  const { onBeforeCompile } = material;
  const key = material.customProgramCacheKey();
  material.customProgramCacheKey = () => `${key}-homes`;
  // Rising houses and scaffolds don't have this attribute.
  Object.assign(Reflect.get(material, 'defaultAttributeValues'), { homeCare: [0] });
  material.onBeforeCompile = (shader, renderer) => {
    onBeforeCompile.call(material, shader, renderer);
    shader.vertexShader =
      `attribute float homeCare; varying float vCare;\n${shader.vertexShader}`.replace(
        '#include <begin_vertex>',
        '#include <begin_vertex>\nvCare = homeCare;',
      );
    shader.fragmentShader = `varying float vCare;\n${shader.fragmentShader}`.replace(
      '#include <lights_lambert_fragment>',
      `
      if (vCare < 0.0) {
        vec3 p = cameraPosition + (vec4(-vViewPosition, 0.0) * viewMatrix).xyz;
        vec3 n = (vec4(normal, 0.0) * viewMatrix).xyz;
        bool roof = n.y > 0.25;
        vec2 cell = roof ? floor(p.xz * vec2(0.46, 0.75)) : floor(vec2(dot(p.xz, vec2(n.z,-n.x))*1.7, 0.0));
        float seed = fract(52.982 * fract(dot(cell, vec2(0.06311,0.02584))));
        float stain = roof ? step(0.82, seed) : step(0.68, seed) * max(0.0,1.0 - p.y/(seed*3.4));
        vec3 faded = mix(diffuseColor.rgb, vec3(0.25,0.225,0.18),0.65);
        faded *= (roof ? 0.81 : 0.96) * (1.0 - 0.40 * stain);
        diffuseColor.rgb = mix(diffuseColor.rgb, faded, -vCare);
      } else if (vCare > 0.0) {
        vec3 c = diffuseColor.rgb;
        float luma = dot(c, vec3(0.30,0.59,0.11));
        vec3 paint = max(vec3(0.0), mix(vec3(luma), c, 1.24)) * 1.24;
        paint += vec3(0.035,0.075,0.075) * (1.0 - smoothstep(0.05,0.30,luma));
        diffuseColor.rgb = mix(c, min(paint,vec3(1.0)),vCare);
      }
      #include <lights_lambert_fragment>`,
    );
  };
  return material;
}

/** One attribute per tile, with a range per building. Only the bytes for homes changing
 * condition need another upload. The geometry's other arrays can still be dropped. */
export class Paint {
  private byte?: THREE.BufferAttribute;
  private readonly geometry: THREE.BufferGeometry;
  private readonly ends: number[];
  constructor(geometry: THREE.BufferGeometry, ends: number[]) {
    this.ends = ends;
    this.geometry = geometry;
  }
  set(i: number, amount: number) {
    const start = this.ends[i - 1] ?? 0;
    const end = this.ends[i];
    const value = Math.round(amount * 127);
    if (end <= start) return;
    if (!this.byte) {
      if (!value) return;
      const geometry = this.geometry;
      this.byte = new THREE.BufferAttribute(
        new Int8Array(geometry.getAttribute('position').count),
        1,
        true,
      );
      this.byte.setUsage(THREE.DynamicDrawUsage);
      geometry.setAttribute('homeCare', this.byte);
    }
    if (this.byte.array[start] === value) return;
    this.byte.array.fill(value, start, end);
    // One upload per tile, even when fast-forwarding. Keep an undrawn tile's outstanding
    // range bounded too, e.g. when only its shadow is visible for the entire change.
    const pending = this.byte.updateRanges[0];
    if (pending) {
      const lo = Math.min(pending.start, start);
      pending.count = Math.max(pending.start + pending.count, end) - lo;
      pending.start = lo;
    } else this.byte.addUpdateRange(start, end - start);
    this.byte.needsUpdate = true;
  }
}
