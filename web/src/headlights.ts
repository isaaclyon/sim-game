// Forward headlight beam cones projected onto the road at dusk and night.
// Drawn as one additive instanced mesh in `AgentLayer`; costs zero draw calls during the day.
import * as THREE from 'three';

/** Length of the forward headlight cone ahead of the front bumper, metres. */
const BEAM_LENGTH = 14.5;
/** Half-width at the bumper and at the far edge of the beam, metres. */
const NEAR_HALF = 0.72;
const FAR_HALF = 3.2;
/** Height above y = 0 so the beam sits cleanly above road markings and light pools. */
const BEAM_Y = 0.08;
/** Warm-white halogen/LED headlight tint. */
const BEAM_COLOR = new THREE.Color(0xfff1cc);

/**
 * Dual-lamp ground light cone extending along +x from x = 0 (front bumper) to x = BEAM_LENGTH.
 * Vertex colours encode smooth axial + lateral falloff with a subtle bright core ahead of each
 * headlamp and zero intensity at every outer edge, so additive blending leaves no hard seam.
 */
export function HEADLIGHT_BEAM(): THREE.BufferGeometry {
  const rows = 6;
  const cols = 6;
  const positions: number[] = [];
  const colors: number[] = [];
  const indices: number[] = [];

  for (let r = 0; r <= rows; r++) {
    const t = r / rows; // 0 at bumper, 1 at far tip
    const x = t * BEAM_LENGTH;
    const half = NEAR_HALF + (FAR_HALF - NEAR_HALF) * t ** 0.85;
    // Smooth fade-in right in front of the bumper, quadratic falloff toward the far tip.
    const axial = THREE.MathUtils.smoothstep(t, 0.0, 0.08) * (1 - t) * (1 - t);
    for (let c = 0; c <= cols; c++) {
      const s = (c / cols) * 2 - 1; // -1..+1 across beam width
      const z = s * half;
      // Two bright headlamp cores near s = ±0.35 merging into a soft central pool, fading to 0 at |s| = 1.
      const edge = Math.max(0, 1 - s * s);
      const dual = 0.65 + 0.35 * Math.exp(-(((Math.abs(s) - 0.38) * 3.0) ** 2));
      const b = axial * edge * edge * dual;
      positions.push(x, BEAM_Y, z);
      colors.push(b, b, b);
    }
  }

  const stride = cols + 1;
  for (let r = 0; r < rows; r++) {
    for (let c = 0; c < cols; c++) {
      const a = r * stride + c;
      const b = a + 1;
      const d = a + stride;
      const e = d + 1;
      // Winding so front face points +Y (up).
      indices.push(a, d, b, b, d, e);
    }
  }

  const geo = new THREE.BufferGeometry();
  geo.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  geo.setAttribute('color', new THREE.Float32BufferAttribute(colors, 3));
  geo.setIndex(indices);
  return geo;
}

/** Additive beam material whose brightness tracks the shared `streetlights` / night uniform. */
export function headlightMaterial(level: { value: number }): THREE.MeshBasicMaterial {
  const mat = new THREE.MeshBasicMaterial({
    color: BEAM_COLOR,
    vertexColors: true,
    transparent: true,
    opacity: 0.42,
    blending: THREE.AdditiveBlending,
    depthWrite: false,
    fog: false,
    side: THREE.DoubleSide,
  });
  mat.userData.level = level;
  return mat;
}
