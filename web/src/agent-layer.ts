// Cars as instanced low-poly vehicles and walkers as instanced figures (ADR 0026, issue #29),
// interpolated between two agent snapshots. Keeps where each agent was drawn for picking and
// follow. Models, paint and clothes are display only, chosen from each stable agent id.
// Agents off screen are skipped, and far ones drawn simpler (see `agent-lod.ts`).

import * as THREE from 'three';
import { CAR_DETAIL_PX, Detail, detail, WALKER_DETAIL_PX, WALKER_HIDE_PX } from './agent-lod.ts';
import { AgentMotion, onFoot } from './agent-motion.ts';
import { HEADLIGHT_BEAM, headlightMaterial } from './headlights.ts';
import { drawFirst, ensureInstances } from './instances.ts';
import { AgentKind } from './protocol.ts';
import {
  BUS,
  BUS_PAINT,
  FIRE_RED,
  FIRE_TRUCK,
  GOODS_TRUCK,
  truckPaint,
  VEHICLES,
  vehicleModel,
  vehiclePaint,
} from './vehicle-models.ts';
import {
  BIKE,
  bikeOf,
  FAR_WALKER,
  FIGURE,
  hairOf,
  hairStyle,
  LIMBS,
  pedal,
  RIDING,
  shirtOf,
  sizeOf,
  skinOf,
  swing,
  trousersOf,
} from './walker-figure.ts';

/** Citizens' cars, then the fire truck (ADR 0053) and the bus (ADR 0069). */
const MODELS = [...VEHICLES, FIRE_TRUCK, BUS, GOODS_TRUCK];
/** The model and paint of agents that are nobody's car, by kind. */
const SERVICE: Record<number, { model: number; paint?: THREE.Color } | undefined> = {
  [AgentKind.FireTruck]: { model: VEHICLES.length, paint: FIRE_RED },
  [AgentKind.Bus]: { model: VEHICLES.length + 1, paint: BUS_PAINT },
  [AgentKind.Truck]: { model: VEHICLES.length + 2 },
};
const SELECTED_COLOR = new THREE.Color(0x3fd0ff);
const WHITE = new THREE.Color(0xffffff);
const Z = new THREE.Vector3(0, 0, 1);
/** A child walker's size next to an adult's (ADR 0055). */
const CHILD_SCALE = 0.62;
/** A walker's height in metres, for level of detail. */
const WALKER_HEIGHT = 1.75;

/** A brake light, over the dull tail light of the model. */
const BRAKE_LAMP = () => new THREE.BoxGeometry(0.08, 0.18, 0.4);

type Part = keyof typeof FIGURE;
const PARTS = Object.keys(FIGURE) as Part[];
/** Instances per walker for each part; hair counts are capacities, filled per style. */
const PER_WALKER: Record<Part, number> = {
  torso: 1,
  head: 1,
  hair: 1,
  longHair: 1,
  leg: 2,
  arm: 2,
};

export class AgentLayer {
  /** Per vehicle model: painted body, then trim. */
  private readonly bodies: (THREE.InstancedMesh | undefined)[] = [];
  private readonly trims: (THREE.InstancedMesh | undefined)[] = [];
  private readonly fars: (THREE.InstancedMesh | undefined)[] = [];
  private farWalkers?: THREE.InstancedMesh;
  private bikes?: THREE.InstancedMesh;
  private brakes?: THREE.InstancedMesh;
  private headlights?: THREE.InstancedMesh;
  private readonly headlightLevel: { value: number };
  private readonly headlightMat: THREE.MeshBasicMaterial;
  private readonly frustum = new THREE.Frustum();
  private readonly view = new THREE.Matrix4();
  /** What the last draw showed, so a paused, still view is not drawn and uploaded again. */
  private readonly lastView = new THREE.Matrix4();
  private last: unknown[] = [];
  private readonly sphere = new THREE.Sphere();
  private readonly eye = new THREE.Vector3();
  private readonly figure: Partial<Record<Part, THREE.InstancedMesh>> = {};
  private readonly material: THREE.MeshLambertMaterial;
  /** Lit by itself, day and night. */
  private readonly brakeMaterial = new THREE.MeshBasicMaterial({ color: 0xff2414 });
  private readonly matrix = new THREE.Matrix4();
  /** How high the platform is that somebody at a point stands on, metres. */
  floor: (x: number, y: number) => number = () => 0;
  private readonly limb = new THREE.Matrix4();
  private readonly quat = new THREE.Quaternion();
  private readonly pos = new THREE.Vector3();
  private readonly scale = new THREE.Vector3(1, 1, 1);
  private readonly size = new THREE.Vector3();
  /** Walkers drawn so far this frame with short and with long hair. */
  private hairs = [0, 0];
  private readonly up = new THREE.Vector3(0, 1, 0);
  private readonly color = new THREE.Color();
  private readonly scene: THREE.Object3D;
  private readonly motion = new AgentMotion();
  /** Model index per agent id, cached because the hash runs for every car every frame. */
  private models = new Uint8Array();
  /** Detail per entry of `motion`, from the sizing pass. */
  private levels = new Uint8Array();
  /** Colours cars by speed instead of paint: red stopped, yellow slow, green at the limit. */
  trafficView = false;

  constructor(
    scene: THREE.Object3D,
    material = new THREE.MeshLambertMaterial({ vertexColors: true, flatShading: true }),
    headlightLevel = { value: 0 },
  ) {
    this.scene = scene;
    this.material = material;
    material.userData.season = 'bare';
    this.headlightLevel = headlightLevel;
    this.headlightMat = headlightMaterial(headlightLevel);
  }

  /** `[x, y]` per agent id as last drawn, NaN when hidden; for picking and follow. */
  get drawn(): Float32Array {
    return this.motion.drawn;
  }

  /**
   * Draws agents interpolated between two snapshots. `t` in [0, 1] blends prev → curr.
   * Trips starting and ending grow in and roll out over `seconds` of game time (`AgentMotion`). Agent
   * `selected`, an agent id, is drawn in the highlight colour. Agents outside `camera`'s view
   * are skipped; `pxPerMetre` (see `pixelsPerMetre`) sets how far away detail drops. Draws
   * nothing new when the snapshots, inputs and view all match the last call.
   */
  draw(
    prev: Float32Array | undefined,
    curr: Float32Array,
    t: number,
    selected: number | null,
    camera: THREE.Camera,
    pxPerMetre: number,
    seconds = 0,
  ) {
    // The camera may move again before this frame renders, so the view test keeps a margin.
    camera.updateMatrixWorld();
    // In the scene's own coordinates, which reflect z, so agent positions need no conversion.
    this.view
      .multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse)
      .multiply(this.scene.matrixWorld);
    const beamLevel = Math.round(this.headlightLevel.value * 50) / 50;
    const inputs = [prev, curr, t, selected, pxPerMetre, this.trafficView, beamLevel];
    if (inputs.every((v, i) => v === this.last[i]) && this.view.equals(this.lastView)) return;
    this.last = inputs;
    this.lastView.copy(this.view);
    this.headlightMat.opacity = 0.46 * beamLevel;
    const motion = this.motion;
    motion.update(prev, curr, t, seconds);
    const agents = motion.drawn.length / 2;
    if (this.models.length !== agents) {
      this.models = new Uint8Array(agents);
      for (let i = 0; i < agents; i++) this.models[i] = vehicleModel(i);
    }
    const count = motion.count;
    if (this.levels.length < count) this.levels = new Uint8Array(motion.agent.length);

    // Count visible instances by detail first. At map zoom we need distant cars
    // but no body or trim batches for them, and no limbs for distant walkers.
    const perModel = MODELS.map(() => 0);
    const perFar = MODELS.map(() => 0);
    let walkers = 0;
    let bikes = 0;
    let distantWalkers = 0;
    let braking = 0;
    this.frustum.setFromProjectionMatrix(this.view);
    const eye = this.scene.worldToLocal(this.eye.copy(camera.position));
    for (let i = 0; i < count; i++) {
      this.levels[i] = Detail.Hidden;
      const kind = motion.kind[i];
      this.pos.set(motion.x[i], 0, motion.y[i]);
      const distance = this.pos.distanceTo(eye);
      this.sphere.set(this.pos, 4 + distance * 0.05);
      if (!this.frustum.intersectsSphere(this.sphere)) continue;
      if (onFoot(kind)) {
        const tall = WALKER_HEIGHT * (kind === AgentKind.Child ? CHILD_SCALE : 1);
        const d = detail(tall, distance, pxPerMetre, WALKER_DETAIL_PX, WALKER_HIDE_PX);
        this.levels[i] = d;
        if (d === Detail.Full) walkers++;
        if (d === Detail.Full && kind === AgentKind.Cyclist) bikes++;
        else if (d === Detail.Simple) distantWalkers++;
      } else {
        const m = SERVICE[kind]?.model ?? this.models[motion.agent[i]];
        const d = detail(MODELS[m].length, distance, pxPerMetre, CAR_DETAIL_PX);
        this.levels[i] = d;
        if (d === Detail.Simple) perFar[m]++;
        else {
          perModel[m]++;
          braking += motion.brakes[i];
        }
      }
    }
    MODELS.forEach((v, m) => {
      this.bodies[m] = ensureInstances(
        this.scene,
        this.bodies[m],
        perModel[m],
        v.body,
        this.material,
      );
      this.trims[m] = ensureInstances(
        this.scene,
        this.trims[m],
        perModel[m],
        v.trim,
        this.material,
      );
      this.fars[m] = ensureInstances(this.scene, this.fars[m], perFar[m], v.far, this.material);
    });
    this.farWalkers = ensureInstances(
      this.scene,
      this.farWalkers,
      distantWalkers,
      FAR_WALKER,
      this.material,
    );
    this.bikes = ensureInstances(this.scene, this.bikes, bikes, BIKE, this.material);
    const fullVehicles = perModel.reduce((a, b) => a + b, 0);
    const beamCount = beamLevel > 0.01 ? fullVehicles : 0;
    this.brakes = ensureInstances(
      this.scene,
      this.brakes,
      braking * 2,
      BRAKE_LAMP,
      this.brakeMaterial,
    );
    this.headlights = ensureInstances(
      this.scene,
      this.headlights,
      beamCount,
      HEADLIGHT_BEAM,
      this.headlightMat,
    );
    if (this.headlights) this.headlights.renderOrder = 2;
    for (const p of PARTS) {
      const n = walkers * PER_WALKER[p];
      this.figure[p] = ensureInstances(this.scene, this.figure[p], n, FIGURE[p], this.material);
    }

    const used = MODELS.map(() => 0);
    const usedFar = MODELS.map(() => 0);
    let w = 0;
    let fw = 0;
    let bk = 0;
    this.hairs = [0, 0];
    let lamps = 0;
    let beams = 0;
    for (let e = 0; e < count; e++) {
      const d = this.levels[e];
      if (d === Detail.Hidden) continue;
      const i = motion.agent[e];
      const ratio = motion.ratio[e];
      const kind = motion.kind[e];
      const x = motion.x[e];
      const y = motion.y[e];
      const h = motion.heading[e];
      const grown = motion.size[e];
      this.pos.set(x, onFoot(kind) ? this.floor(x, y) : 0, y);
      // Local +z holds sim +y, so negate here; the scene reflects all positions and headings.
      this.quat.setFromAxisAngle(this.up, -h);
      this.matrix.compose(this.pos, this.quat, this.scale.setScalar(grown));
      if (onFoot(kind)) {
        const small = (kind === AgentKind.Child ? CHILD_SCALE : 1) * grown;
        if (d === Detail.Full) {
          const rides = kind === AgentKind.Cyclist;
          if (rides) {
            const bike = this.bikes as THREE.InstancedMesh;
            bike.setMatrixAt(bk, this.matrix);
            bike.setColorAt(bk++, i === selected ? SELECTED_COLOR : bikeOf(i));
            this.pos.y += RIDING.lift * grown;
          }
          const along = x * Math.cos(h) + y * Math.sin(h);
          this.drawWalker(w++, i, along, ratio, i === selected, small, rides);
        } else if (d === Detail.Simple) {
          const [height, build] = sizeOf(i);
          this.size.set(build * small, height * small, build * small);
          this.matrix.compose(this.pos, this.quat, this.size);
          const far = this.farWalkers as THREE.InstancedMesh;
          far.setMatrixAt(fw, this.matrix);
          far.setColorAt(fw++, i === selected ? SELECTED_COLOR : shirtOf(i));
        }
        continue;
      }
      const m = SERVICE[kind]?.model ?? this.models[i];
      const body = this.bodies[m] as THREE.InstancedMesh;
      const trim = this.trims[m] as THREE.InstancedMesh;
      if (i === selected) this.color.copy(SELECTED_COLOR);
      else if (this.trafficView) this.color.setHSL(Math.min(ratio, 1) * 0.33, 0.85, 0.55);
      else
        this.color.copy(
          SERVICE[kind]?.paint ?? (kind === AgentKind.Truck ? truckPaint(i) : vehiclePaint(i)),
        );
      if (d === Detail.Simple) {
        const far = this.fars[m] as THREE.InstancedMesh;
        far.setMatrixAt(usedFar[m], this.matrix);
        far.setColorAt(usedFar[m]++, this.color);
        continue;
      }
      body.setMatrixAt(used[m], this.matrix);
      body.setColorAt(used[m], this.color);
      trim.setMatrixAt(used[m], this.matrix);
      trim.setColorAt(used[m], WHITE);
      used[m]++;
      if (beamCount > 0 && this.headlights) {
        this.limb.makeTranslation(MODELS[m].length / 2, 0, 0).premultiply(this.matrix);
        this.headlights.setMatrixAt(beams++, this.limb);
      }
      if (motion.brakes[e] === 0) continue;
      const lights = this.brakes as THREE.InstancedMesh;
      const [back, height, side] = MODELS[m].tail;
      for (const z of [-side, side]) {
        this.limb.makeTranslation(back, height, z).premultiply(this.matrix);
        lights.setMatrixAt(lamps++, this.limb);
      }
    }
    MODELS.forEach((_, m) => {
      finish(this.bodies[m], used[m]);
      finish(this.trims[m], used[m]);
      finish(this.fars[m], usedFar[m]);
    });
    finish(this.farWalkers, fw);
    finish(this.bikes, bk);
    finish(this.brakes, lamps);
    finish(this.headlights, beams);
    for (const p of PARTS) finish(this.figure[p], w * PER_WALKER[p]);
    finish(this.figure.hair, this.hairs[0]);
    finish(this.figure.longHair, this.hairs[1]);
  }

  /** Walker `w` of this frame, agent `agent`, posed from `walked` metres along its heading
   * and scaled by `small` (1 = adult), sitting on a bike if it `rides`. A child's shorter legs take the same swing. */
  private drawWalker(
    w: number,
    agent: number,
    walked: number,
    ratio: number,
    selected: boolean,
    small: number,
    rides: boolean,
  ) {
    const f = this.figure as Record<Part, THREE.InstancedMesh>;
    const shirt = selected ? SELECTED_COLOR : shirtOf(agent);
    const [height, build] = sizeOf(agent);
    this.size.set(build * small, height * small, build * small);
    this.matrix.compose(this.pos, this.quat, this.size);
    const style = hairStyle(agent);
    if (style > 0) {
      const hair = style === 1 ? f.hair : f.longHair;
      hair.setMatrixAt(this.hairs[style - 1], this.matrix);
      hair.setColorAt(this.hairs[style - 1]++, hairOf(agent));
    }
    f.torso.setMatrixAt(w, this.matrix);
    f.torso.setColorAt(w, shirt);
    f.head.setMatrixAt(w, this.matrix);
    f.head.setColorAt(w, skinOf(agent));
    const angles = rides ? pedal(walked, ratio) : swing(walked, ratio, agent);
    const forward = rides ? [RIDING.legs, RIDING.arms] : [0, 0];
    for (const [k, p] of (['leg', 'arm'] as const).entries()) {
      const { y, z } = LIMBS[p];
      for (const [side, sign] of [
        [0, 1],
        [1, -1],
      ]) {
        this.limb.makeRotationAxis(Z, forward[k] + angles[k] * sign).setPosition(0, y, z[side]);
        f[p].setMatrixAt(w * 2 + side, this.limb.premultiply(this.matrix));
        f[p].setColorAt(w * 2 + side, p === 'leg' ? trousersOf(agent) : shirt);
      }
    }
  }
}

function finish(mesh: THREE.InstancedMesh | undefined, count: number) {
  if (mesh) drawFirst(mesh, count);
}
