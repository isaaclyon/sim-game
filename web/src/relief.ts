// How high the land is (ADR 0100): the sim's heights, for the shaders that lift the city onto them
// and for what the page places itself. Flat until a hilly map's `land` message. Display only.
import * as THREE from 'three';

/** The land climbs back down to the plain over this many metres past the map. */
const FADE = 2000;
/** Slopes are lit as if this much steeper, so gentle hills still read as hills. */
const RELIEF = 3.5;

let field: { x0: number; y0: number; cell: number; cols: number; rows: number } | null = null;
let heights: Int16Array = new Int16Array();
let top = 0;

export const reliefUniforms = {
  landMap: { value: flatMap() },
  /** The corner, the cell and how far the land reaches past the map before it is flat. */
  landBox: { value: new THREE.Vector4(0, 0, 1, FADE) },
};

function flatMap() {
  const map = new THREE.DataTexture(new Float32Array(1), 1, 1, THREE.RedFormat, THREE.FloatType);
  map.needsUpdate = true;
  return map;
}

/** `cm` is a height per grid point, row by row, over `edges`; empty for a flat map. */
export function setRelief(cm: Int16Array, edges: ArrayLike<number>) {
  reliefUniforms.landMap.value.dispose();
  heights = cm;
  field = null;
  top = 0;
  if (!cm.length) {
    reliefUniforms.landMap.value = flatMap();
    return;
  }
  const [x0, y0, x1, y1] = [edges[0], edges[1], edges[2], edges[3]];
  // As many points as fit: (w / cell + 1) (h / cell + 1) = n.
  const [w, h, n] = [x1 - x0, y1 - y0, cm.length];
  const cell = (w + h + Math.sqrt((w + h) ** 2 + 4 * (n - 1) * w * h)) / (2 * (n - 1));
  const cols = Math.round(w / cell) + 1;
  field = { x0, y0, cell: w / (cols - 1), cols, rows: n / cols };
  const metres = new Float32Array(n);
  for (let i = 0; i < n; i++) {
    metres[i] = Math.max(cm[i], 0) / 100;
    top = Math.max(top, metres[i]);
  }
  const map = new THREE.DataTexture(metres, cols, n / cols, THREE.RedFormat, THREE.FloatType);
  map.needsUpdate = true;
  reliefUniforms.landMap.value = map;
  reliefUniforms.landBox.value.set(x0, y0, field.cell, FADE);
}

export const hilly = () => field !== null;
/** Metres to the highest top. */
export const summit = () => top;

/** Metres above the plain at a sim point; the shaders' `landLift`. */
export function liftAt(x: number, y: number): number {
  if (!field) return 0;
  const { x0, y0, cell, cols, rows } = field;
  const [u, v] = [(x - x0) / cell, (y - y0) / cell];
  const s = Math.min(Math.max(u, 0), cols - 1.001);
  const t = Math.min(Math.max(v, 0), rows - 1.001);
  const [i, k] = [Math.floor(s), Math.floor(t)];
  const at = (o: number) => Math.max(heights[o], 0);
  const o = k * cols + i;
  const low = at(o) + (at(o + 1) - at(o)) * (s - i);
  const high = at(o + cols) + (at(o + cols + 1) - at(o + cols)) * (s - i);
  const beyond = Math.min((Math.hypot(u - s, v - t) * cell) / FADE, 1);
  return ((low + (high - low) * (t - k)) / 100) * (1 - beyond * beyond * (3 - 2 * beyond));
}

export const RELIEF_GLSL = `
uniform highp sampler2D landMap;
uniform highp vec4 landBox;
float landLift(vec2 at) {
  ivec2 size = textureSize(landMap, 0);
  if (size.x < 2) return 0.0;
  vec2 p = (at - landBox.xy) / landBox.z;
  vec2 q = clamp(p, vec2(0.0), vec2(size) - 1.001);
  ivec2 i = ivec2(q);
  vec2 f = q - vec2(i);
  float low = mix(texelFetch(landMap, i, 0).r, texelFetch(landMap, i + ivec2(1, 0), 0).r, f.x);
  float high = mix(texelFetch(landMap, i + ivec2(0, 1), 0).r,
    texelFetch(landMap, i + ivec2(1, 1), 0).r, f.x);
  return mix(low, high, f.y) * (1.0 - smoothstep(0.0, 1.0, length(p - q) * landBox.z / landBox.w));
}
/** Which way is up there, in world axes, where the sim's y is -z. */
vec3 landNormal(vec2 at) {
  vec2 d = vec2(landBox.z, 0.0);
  vec2 rise = vec2(landLift(at + d) - landLift(at - d), landLift(at + d.yx) - landLift(at - d.yx));
  rise *= ${RELIEF.toFixed(1)} / (2.0 * landBox.z);
  return normalize(vec3(-rise.x, 1.0, rise.y));
}`;

/** Where a ray in world axes meets the land, or null for the sky: marching, then halving. */
export function meetLand(ray: THREE.Ray): THREE.Vector3 | null {
  if (!field)
    return ray.intersectPlane(new THREE.Plane(THREE.Object3D.DEFAULT_UP, 0), new THREE.Vector3());
  const p = new THREE.Vector3();
  const above = (t: number) => {
    ray.at(t, p);
    return p.y - liftAt(p.x, -p.z);
  };
  // Nothing to meet above the highest top.
  let t = ray.origin.y > top && ray.direction.y < 0 ? (ray.origin.y - top) / -ray.direction.y : 0;
  let last = t;
  for (let n = 0; n < 2000 && t < 60000; n++) {
    const gap = above(t);
    if (gap <= 0) {
      let [a, b] = [last, t];
      for (let k = 0; k < 20; k++) {
        const m = (a + b) / 2;
        if (above(m) > 0) a = m;
        else b = m;
      }
      ray.at(b, p);
      return p.clone();
    }
    if (ray.direction.y >= 0 && p.y > top) return null;
    last = t;
    t += Math.max(1, gap * 0.7);
  }
  return null;
}
