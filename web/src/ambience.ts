// Quiet traffic and birds at the spot the camera looks at. Buildings and walkers only soften
// birdsong; they never invent traffic noise. Pure and read-only; the sim never
// hears about it. `ambient-sound.ts` turns the mix into audio.

import type { AGENT_STRIDE, AgentKind } from './protocol';

// Type-only import keeps this loadable by plain Node in tests; the types pin the values.
const STRIDE: typeof AGENT_STRIDE = 5;
const WALKER: (typeof AgentKind)['Walker'] = 1;
const CYCLIST: (typeof AgentKind)['Cyclist'] = 5;
const CHILD: (typeof AgentKind)['Child'] = 3;

/** Volumes from 0 to 1 per layer. */
export interface AmbientMix {
  traffic: number;
  birds: number;
}

/** Where the camera listens: the sim point it looks at, and its distance from it in metres. */
export interface Listener {
  x: number;
  y: number;
  distance: number;
  azimuth?: number;
  height?: number;
  river?: Pick<import('./scenery/river').River, 'distance' | 'seaAt'> | null;
}

/** Buildings as `[x, y, height]` per building: footprint centre and height in metres. */
export function buildingCentres(data: Float32Array): Float32Array {
  const out: number[] = [];
  for (let i = 0; i < data.length; ) {
    // `[zone, height, roof, front, era, n, x0, y0, …]` per building (see protocol.ts).
    const [height, n] = [data[i + 1], data[i + 5]];
    let [x, y] = [0, 0];
    for (let k = 0; k < n; k++) {
      x += data[i + 6 + 2 * k];
      y += data[i + 7 + 2 * k];
    }
    if (n > 0) out.push(x / n, y / n, height);
    i += 6 + 2 * n;
  }
  return new Float32Array(out);
}

/** Local sounds never collect more sources just because the camera zooms out. */
const HEARING_RADIUS = 120;
/** Camera distance at which sound drops to half; there is no minimum-volume floor. */
const HALF_DISTANCE = 180;
export const proximity = (at: Listener) =>
  1 / (1 + (Math.max(at.distance, 0) / HALF_DISTANCE) ** 2);
/** Weighted moving-car count that brings traffic to about two thirds of full volume. */
const TRAFFIC_FULL = 24;
const OPEN_FULL = 25;

const clamp01 = (v: number) => Math.min(Math.max(v, 0), 1);
/** 0 → 0, `full` → about 0.63, growing toward 1 without overshooting. */
const saturate = (sum: number, full: number) => 1 - Math.exp(-sum / full);

/** Birds sing from dawn to dusk: silent at night, fading in 05:00–06:30 and out 19:00–21:00. */
/** Whether builders are at work, from six to eight in the evening. */
export const builderHours = (secondOfDay: number) =>
  secondOfDay >= 6 * 3600 && secondOfDay < 20 * 3600;

export function daylight(secondOfDay: number): number {
  const h = secondOfDay / 3600;
  return clamp01(Math.min((h - 5) / 1.5, (21 - h) / 2));
}

/**
 * The mix heard at `at`. Each car, building and walker within the hearing radius counts more
 * the closer it is. Only moving cars produce traffic sound. Birds need open, quiet land and
 * daylight. Zooming out only reduces volume, never expands the listening area.
 * `agents` is the agent snapshot, `buildings` comes from `buildingCentres`.
 */
export function ambientMix(
  agents: Float32Array | undefined,
  buildings: Float32Array,
  at: Listener,
  secondOfDay: number,
): AmbientMix {
  const near = proximity(at);
  const weight = (x: number, y: number) => {
    const d = Math.hypot(x - at.x, y - at.y);
    return d < HEARING_RADIUS ? (1 - d / HEARING_RADIUS) ** 2 : 0;
  };
  let traffic = 0;
  let city = 0;
  if (agents) {
    for (let o = 0; o + STRIDE <= agents.length; o += STRIDE) {
      const ratio = agents[o + 3];
      if (ratio < 0) continue;
      const w = weight(agents[o], agents[o + 1]);
      if (w === 0) continue;
      const kind = agents[o + 4];
      if (kind === WALKER || kind === CHILD || kind === CYCLIST) city += w * 0.5;
      else traffic += w * Math.min(ratio, 1);
    }
  }
  for (let i = 0; i + 3 <= buildings.length; i += 3)
    city += weight(buildings[i], buildings[i + 1]) * Math.max(buildings[i + 2], 3) * 0.2;
  const open = Math.exp(-(traffic + city) / OPEN_FULL);
  return {
    traffic: saturate(traffic, TRAFFIC_FULL) * near,
    birds: open * daylight(secondOfDay) * near,
  };
}
