// Puts the time of year and the weather on the town (ADR 0115): the one place that tells the light, the
// sky, the land and the streets about them. Display only.
import * as THREE from 'three';
import { LEVEL } from '../drape.ts';
import type { Lighting } from '../lighting.ts';
import type { Scenery } from '../scenery/index.ts';
import { dressAll, seasonUniforms, wear } from './dress.ts';
import { Falling } from './falling.ts';
import { MistMap } from './mist-map.ts';
import { Weather } from './weather.ts';

const WHITE = new THREE.Color(0xf4f7f8);

export class Seasons {
  readonly weather = new Weather();
  readonly falling = new Falling();
  private readonly mist = new MistMap();
  private readonly fog = new THREE.Vector2(1, 1);

  private readonly scene: THREE.Scene;
  private readonly scenery: Scenery;
  private readonly lighting: Lighting;

  constructor(scene: THREE.Scene, scenery: Scenery, lighting: Lighting) {
    this.scene = scene;
    this.scenery = scenery;
    this.lighting = lighting;
    this.falling.group.userData = LEVEL;
    scene.add(this.falling.group);
  }

  /** Call before the lighting's own update, as clouds dim it. */
  begin() {
    const { scenery, lighting } = this;
    this.weather.climate = scenery.climate;
    const now = this.weather.now();
    lighting.overcast = now.overcast;
    scenery.year = scenery.changes ? now.year : null;
  }

  /** The distance land fades over on a clear day, metres. */
  setFog(color: number, near: number, far: number) {
    this.fog.set(near, far);
    this.scene.fog = new THREE.Fog(color, near, far);
  }

  /** Once the light is set; `seconds` is real time, or null to hold still what moves, and `height` the
   * picture's in pixels. */
  update(camera: THREE.PerspectiveCamera, seconds: number | null, height: number) {
    const { scene, scenery } = this;
    const { sky, night } = this.lighting;
    const now = this.weather.now();
    this.mist.update(scenery.land);
    const day = 1 - night.value;
    seasonUniforms.seasonShine.value.copy(sky);
    seasonUniforms.mistColor.value.copy(sky).lerp(WHITE, 0.45 * day);
    // A town's own lights keep fog from going black.
    if (day < 1) seasonUniforms.mistColor.value.addScalar(0.035 * (1 - day));
    wear(now, seconds ?? 0, scenery.changes);
    if (scene.fog instanceof THREE.Fog) {
      const thick = Math.max(now.rain * 0.55, now.snowfall * 0.72, now.mist * 0.3);
      scene.fog.near = this.fog.x * (1 - thick);
      scene.fog.far = this.fog.y * (1 - 0.6 * thick);
    }
    // Rain that hangs in the air would look broken, so without motion there is none to see.
    this.falling.group.visible = seconds !== null;
    const light = seasonUniforms.mistColor.value.clone().addScalar(0.06);
    this.falling.update(now, seconds ?? 0, light, camera.fov, height);
    dressAll(scene);
  }
}
