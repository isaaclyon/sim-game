// How high the land is (ADR 0100): the sim's heights, for the shaders that lift the city onto them
// and for what the page places itself. Flat until a hilly map's `land` message. Display only.
import * as THREE from 'three';
import type { BeyondLand } from './protocol-land.ts';
import { grids, type Height } from './relief-beyond.ts';

/** The land climbs back down to the plain over this many metres past what is known of it. */
const FADE = 2000;
/** Gentle slopes are lit as if this much steeper, so that hills still read as hills; steep ones less and
 * less so, or their far sides would be black. */
const RELIEF = 3.5;
const RELIEF_EASE = 4.5;
/** GLSL for the slope to light one by; needs no uniforms. */
export const RELIEF_LIGHT = `
vec2 reliefLight(vec2 rise) {
  return rise * ${RELIEF.toFixed(1)} / (1.0 + ${RELIEF_EASE.toFixed(1)} * length(rise));
}`;

interface Grid {
  x0: number;
  y0: number;
  cell: number;
  cols: number;
  rows: number;
}

let field: Grid | null = null;
/** Metres per grid point, the river's bed counted as the plain. */
let heights: Float32Array = new Float32Array();
let top = 0;
let wild: Height = () => 0;

export const reliefUniforms = {
  landMap: { value: flatMap() },
  /** The corner, the cell and how far the land reaches past the map before it is flat. */
  landBox: { value: new THREE.Vector4(0, 0, 1, FADE) },
  /** 1 while contour lines should show on hilly ground (road tool active), 0 otherwise. */
  contourOpacity: { value: 0 },
};

/** Shows or hides topographic contour lines on hilly ground (display only). */
export function setContours(on: boolean) {
  reliefUniforms.contourOpacity.value = on && hilly() ? 1 : 0;
}

function flatMap() {
  const map = new THREE.DataTexture(new Float32Array(1), 1, 1, THREE.RedFormat, THREE.FloatType);
  map.needsUpdate = true;
  return map;
}

/** `cm` is a height per grid point, row by row, over `edges`; empty for a level map. `beyond` is the
 * land past them, of which the shaders know `margin` metres. */
export function setRelief(
  cm: Int16Array,
  edges: ArrayLike<number>,
  beyond?: BeyondLand,
  margin = 0,
) {
  reliefUniforms.landMap.value.dispose();
  heights = new Float32Array();
  const past = beyond?.frames.length ? grids(beyond) : null;
  wild = past ?? (() => 0);
  field = null;
  top = 0;
  if (!cm.length) {
    reliefUniforms.landMap.value = flatMap();
    reliefUniforms.contourOpacity.value = 0;
    return;
  }
  const [x0, y0, x1, y1] = [edges[0], edges[1], edges[2], edges[3]];
  // As many points as fit: (w / cell + 1) (h / cell + 1) = n.
  const [w, h, n] = [x1 - x0, y1 - y0, cm.length];
  const cell = (w + h + Math.sqrt((w + h) ** 2 + 4 * (n - 1) * w * h)) / (2 * (n - 1));
  const cols = Math.round(w / cell) + 1;
  const step = w / (cols - 1);
  heights = Float32Array.from(cm, (h) => Math.max(h, 0) / 100);
  for (const h of heights) top = Math.max(top, h);
  field = { x0, y0, cell: step, cols, rows: n / cols };
  const [inner, known] = [field, heights];
  wild = (x, y) =>
    past && (x < x0 || x > x1 || y < y0 || y > y1) ? past(x, y) : sample(inner, known, x, y);
  if (past && margin > 0) {
    const pad = Math.ceil(margin / step);
    const wide = { x0: x0 - pad * step, y0: y0 - pad * step, cell: step };
    field = { ...wide, cols: cols + 2 * pad, rows: inner.rows + 2 * pad };
    heights = new Float32Array(field.cols * field.rows);
    for (let k = 0, o = 0; k < field.rows; k++)
      for (let i = 0; i < field.cols; i++, o++) {
        const [u, v] = [i - pad, k - pad];
        heights[o] =
          u >= 0 && v >= 0 && u < cols && v < inner.rows
            ? known[v * cols + u]
            : wild(wide.x0 + i * step, wide.y0 + k * step);
      }
  } else wild = liftAt;
  const map = new THREE.DataTexture(
    heights,
    field.cols,
    field.rows,
    THREE.RedFormat,
    THREE.FloatType,
  );
  map.needsUpdate = true;
  reliefUniforms.landMap.value = map;
  reliefUniforms.landBox.value.set(field.x0, field.y0, step, FADE);
}

/** The height at a point of a grid, or at the nearest on its edge. */
function sample(g: Grid, h: Float32Array, x: number, y: number): number {
  const s = Math.min(Math.max((x - g.x0) / g.cell, 0), g.cols - 1.001);
  const t = Math.min(Math.max((y - g.y0) / g.cell, 0), g.rows - 1.001);
  const [i, k] = [Math.floor(s), Math.floor(t)];
  const o = k * g.cols + i;
  const low = h[o] + (h[o + 1] - h[o]) * (s - i);
  const high = h[o + g.cols] + (h[o + g.cols + 1] - h[o + g.cols]) * (s - i);
  return low + (high - low) * (t - k);
}

/** Metres above the plain anywhere, out to the horizon: past what the shaders know, for land
 * built with its height in it. */
export const wildLift: Height = (x, y) => wild(x, y);

export const hilly = () => field !== null;
/** Metres to the highest top. */
export const summit = () => top;

/** Upper bound for a ground patch, including the countryside outside the map.
 * Bilinear interpolation can't exceed the highest grid point it samples. */
export function groundTop(x0: number, y0: number, x1: number, y1: number) {
  if (!field) return 0;
  const { x0: x, y0: y, cell, cols, rows } = field;
  const clamp = (v: number, n: number) => Math.min(n - 1, Math.max(0, v));
  const left = clamp(Math.floor((x0 - x) / cell), cols);
  const right = clamp(Math.ceil((x1 - x) / cell), cols);
  const bottom = clamp(Math.floor((y0 - y) / cell), rows);
  const end = clamp(Math.ceil((y1 - y) / cell), rows);
  let highest = 0;
  for (let k = bottom; k <= end; k++)
    for (let i = k * cols + left; i <= k * cols + right; i++)
      highest = Math.max(highest, heights[i]);
  return highest;
}

/** Metres above the plain at a sim point; the shaders' `landLift`. */
export function liftAt(x: number, y: number): number {
  if (!field) return 0;
  const { x0, y0, cell, cols, rows } = field;
  const dx = Math.max(x0 - x, 0, x - x0 - (cols - 1) * cell);
  const dy = Math.max(y0 - y, 0, y - y0 - (rows - 1) * cell);
  const past = Math.min(Math.hypot(dx, dy) / FADE, 1);
  return sample(field, heights, x, y) * (1 - past * past * (3 - 2 * past));
}

export const RELIEF_GLSL = `
${RELIEF_LIGHT}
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
  rise = reliefLight(rise / (2.0 * landBox.z));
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
