// What stands under a click: a building, school, fire station or bus stop (ADR 0029, 0056, 0069). The model
// nearest the camera wins; a click on the open ground of a school's or station's site counts too.
import type * as THREE from 'three';
import { STATION_STRIDE } from './protocol.ts';

export type Thing =
  /** A stable building ID; schools are buildings. */
  | { kind: 'building'; id: number }
  /** A point on the station's site, which is how the sim is asked about it. */
  | { kind: 'station'; x: number; y: number }
  /** A bus stop, asked about the same way. */
  | { kind: 'stop'; x: number; y: number };

export interface PickLayers {
  buildings: { hit(ray: THREE.Raycaster): { distance: number; id: number } | null };
  /** One child per school, station or stop, standing at its middle. */
  schools: THREE.Object3D;
  stations: THREE.Object3D;
  stops: THREE.Object3D;
  /** The school whose site holds a ground point. */
  schoolAt(x: number, y: number): number | null;
  stationAt(x: number, y: number): boolean;
  stopAt(x: number, y: number): boolean;
}

/** The middle and distance of the nearest of `group`'s models the ray hits. */
function nearest(ray: THREE.Raycaster, group: THREE.Object3D) {
  group.updateWorldMatrix(true, true);
  let best: { distance: number; x: number; y: number } | null = null;
  for (const model of group.children) {
    const hit = ray.intersectObject(model)[0];
    if (hit && (!best || hit.distance < best.distance))
      best = { distance: hit.distance, x: model.position.x, y: model.position.z };
  }
  return best;
}

/** What `ray` hits first; `ground` is where it meets the ground, if it does. */
export function thingUnder(
  ray: THREE.Raycaster,
  ground: { x: number; z: number } | null,
  on: PickLayers,
): Thing | null {
  const building = on.buildings.hit(ray);
  const school = nearest(ray, on.schools);
  const station = nearest(ray, on.stations);
  const stop = nearest(ray, on.stops);
  const hits = [building, school, station, stop];
  const first = Math.min(...hits.map((h) => h?.distance ?? Infinity));
  if (stop && stop.distance === first) return { kind: 'stop', x: stop.x, y: stop.y };
  if (station && station.distance === first) return { kind: 'station', x: station.x, y: station.y };
  const id =
    school && school.distance === first ? on.schoolAt(school.x, school.y) : (building?.id ?? null);
  if (id !== null) return { kind: 'building', id };
  if (!ground) return null;
  if (on.stopAt(ground.x, ground.z)) return { kind: 'stop', x: ground.x, y: ground.z };
  const site = on.schoolAt(ground.x, ground.z);
  if (site !== null) return { kind: 'building', id: site };
  return on.stationAt(ground.x, ground.z) ? { kind: 'station', x: ground.x, y: ground.z } : null;
}

/** Whether a site in the sim's `stations` snapshot, a square facing its road, holds (x, y). */
export function onStation(stations: Float32Array, x: number, y: number): boolean {
  for (let i = 0; i < stations.length; i += STATION_STRIDE) {
    const [cx, cy, half, fx, fy] = stations.subarray(i, i + STATION_STRIDE);
    const [dx, dy] = [x - cx, y - cy];
    if (Math.max(Math.abs(dx * fx + dy * fy), Math.abs(dx * fy - dy * fx)) <= half) return true;
  }
  return false;
}
