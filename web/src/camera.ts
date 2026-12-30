import CameraControls from 'camera-controls';
import * as THREE from 'three';
import { hilly, liftAt, summit } from './relief.ts';

export function configureCamera(controls: CameraControls, onUserPan: () => void) {
  // City-builder mapping: left pans, right orbits, wheel zooms toward the cursor.
  controls.mouseButtons.left = CameraControls.ACTION.TRUCK;
  controls.mouseButtons.right = CameraControls.ACTION.ROTATE;
  controls.dollyToCursor = true;
  controls.verticalDragToForward = true;
  controls.minPolarAngle = 0;
  controls.maxPolarAngle = STREET_TILT;
  controls.minDistance = 30;
  const pans =
    CameraControls.ACTION.TRUCK |
    CameraControls.ACTION.SCREEN_PAN |
    CameraControls.ACTION.TOUCH_TRUCK |
    CameraControls.ACTION.TOUCH_SCREEN_PAN |
    CameraControls.ACTION.TOUCH_DOLLY_TRUCK |
    CameraControls.ACTION.TOUCH_ZOOM_TRUCK;
  controls.addEventListener('control', () => {
    if (controls.currentAction & pans) onUserPan();
  });
}

const offset = new THREE.Vector3();
const now = new THREE.Vector3();
const end = new THREE.Vector3();
const spherical = new THREE.Spherical();

/** Starts a city's view over the middle of its map, `[x0, y0, x1, y1]`, and keeps it near. */
export function frameMap(
  controls: CameraControls,
  [x0, y0, x1, y1]: [number, number, number, number],
  firstStreet: Float32Array | null,
) {
  // Empty land is seen from where its first street would end, if it has a road to start one from.
  const [cx, cz] = firstStreet?.length
    ? [firstStreet[2], -firstStreet[3]]
    : [(x0 + x1) / 2, -(y0 + y1) / 2];
  const span = Math.max(x1 - x0, y1 - y0);
  // Empty land is seen from low enough to draw a first street on.
  const back = firstStreet ? Math.min(span, 1100) : span;
  const ground = liftAt(cx, -cz);
  controls.setLookAt(cx, ground + back * 0.9, cz + back * 0.5, cx, ground, cz, false);
  controls.maxDistance = span * 2;
  const pad = span * 0.25;
  controls.setBoundary(
    new THREE.Box3(
      new THREE.Vector3(x0 - pad, 0, -y1 - pad),
      new THREE.Vector3(x1 + pad, summit(), -y0 + pad),
    ),
  );
}

/**
 * Pans the view along the ground: `toRight` toward the screen's right edge, `forward` toward
 * the top of the screen, both in multiples of the current camera distance, so the speed follows
 * zoom, facing `azimuth` (default: the current view). Height, pitch and zoom stay unchanged.
 *
 * Called every frame at a steady rate, so it moves the current target directly rather than
 * starting a transition: each transition leaves a camera-controls 'rest' listener behind until
 * the camera settles, which piles up thousands during a long pan. Any unfinished mouse pan is
 * shifted by the same step and keeps easing in, instead of being completed in one jump; only
 * that case starts a transition, so listeners stay bounded by the mouse pan's settling time.
 */
export function panAlongGround(
  controls: CameraControls,
  toRight: number,
  forward: number,
  azimuth = controls.azimuthAngle,
) {
  // With y up, screen right on the ground is (cos, 0, -sin) of the azimuth and ahead is
  // (-sin, 0, -cos): the camera sits at +z of its target at azimuth 0, looking down -z.
  const [cos, sin] = [Math.cos(azimuth), Math.sin(azimuth)];
  const distance = controls.distance;
  offset.set(toRight * cos - forward * sin, 0, -toRight * sin - forward * cos);
  offset.multiplyScalar(distance);
  controls.getTarget(now, false).add(offset);
  controls.getTarget(end, true).add(offset);
  controls.moveTo(now.x, now.y, now.z, false);
  if (!end.equals(now)) controls.moveTo(end.x, end.y, end.z, true);
}

/** Keeps what the view looks at on the ground as it moves over hills, by moving the view up and
 * down with it; true if it did. */
export function rideLand(controls: CameraControls, seconds: number): boolean {
  controls.getTarget(now, false);
  const gap = liftAt(now.x, -now.z) - now.y;
  if (Math.abs(gap) < 0.02) return false;
  const step = gap * Math.min(seconds * 6, 1);
  controls.getTarget(end, true);
  const settled = end.equals(now);
  controls.moveTo(now.x, now.y + step, now.z, false);
  if (!settled) controls.moveTo(end.x, end.y + step, end.z, true);
  return true;
}

/** Lifts a camera that ended up inside a hill out of it, for the frame about to be drawn. */
export function clearLand(camera: THREE.Camera) {
  if (!hilly()) return;
  const { x, y, z } = camera.position;
  camera.position.y = Math.max(y, liftAt(x, -z) + 6);
}

/**
 * Turns the view around the point it looks at by `angle` radians (positive turns the view to
 * the left, as Q does). Like `panAlongGround`, it moves the current angle directly and keeps
 * any unfinished mouse orbit easing in, starting a transition only while one is settling.
 */
export function turnAroundTarget(controls: CameraControls, angle: number) {
  const now = controls.azimuthAngle;
  controls.getSpherical(spherical, true);
  controls.azimuthAngle = now + angle;
  if (spherical.theta !== now) controls.rotateTo(spherical.theta + angle, spherical.phi, true);
}

/** Lowest views, measured from straight down: near street level up close, higher from afar. */
export const STREET_TILT = THREE.MathUtils.degToRad(85);
export const FAR_TILT = THREE.MathUtils.degToRad(70);
/** Camera distances between which the lowest view changes from one to the other. */
const TILT_NEAR = 350;
const TILT_FAR = 2200;

/** The furthest the view may tilt from straight down at this camera distance. */
export function maxTilt(distance: number): number {
  const away = THREE.MathUtils.smoothstep(distance, TILT_NEAR, TILT_FAR);
  return THREE.MathUtils.lerp(STREET_TILT, FAR_TILT, away);
}

/**
 * Applies `maxTilt` each frame, lifting a low view as it zooms out. camera-controls checks its
 * limit only when the user orbits. Like `turnAroundTarget`, it moves the current angle directly
 * and keeps any unfinished mouse orbit easing in. Returns true if it lifted the view.
 */
export function limitTilt(controls: CameraControls): boolean {
  const max = maxTilt(controls.distance);
  controls.maxPolarAngle = max;
  controls.getSpherical(spherical, true);
  if (controls.polarAngle <= max && spherical.phi <= max) return false;
  const { theta, phi } = spherical;
  const azimuth = controls.azimuthAngle;
  controls.rotateTo(azimuth, Math.min(controls.polarAngle, max), false);
  if (theta !== azimuth || phi < max) controls.rotateTo(theta, Math.min(phi, max), true);
  return true;
}

/** Seconds for a followed car's camera to cover about two thirds of the gap to it. */
export const FOLLOW_EASE = 0.15;

/**
 * Eases the camera's target toward `point` over `seconds`, keeping zoom and angle. It moves the
 * target directly, like `panAlongGround`, so following every frame starts no transitions.
 */
export function followPoint(controls: CameraControls, point: THREE.Vector3, seconds: number) {
  controls.getTarget(now, false);
  now.lerp(point, 1 - Math.exp(-Math.max(seconds, 0) / FOLLOW_EASE));
  controls.moveTo(now.x, now.y, now.z, false);
}

/** Top keyboard pan speed in camera distances per second, so it looks the same at any zoom. */
export const KEY_PAN_SPEED = 1;
/** Top keyboard turn speed in radians per second: a quarter turn. */
export const KEY_TURN_SPEED = Math.PI / 2;
/**
 * Seconds for keyboard motion to cover about two thirds of the change to a new speed. Speed
 * eases toward the keys' speed on this curve, so motion builds up when a key goes down and
 * glides to a stop when it comes up.
 */
export const KEY_EASE = 0.2;
/** Longest frame step, so a stalled or background tab cannot jump the camera. */
const MAX_STEP = 0.1;
/**
 * Longest integration step. Panning while turning follows an arc; short steps that pan along
 * the mid-step heading keep that arc the same at any frame rate.
 */
const SUBSTEP = 1 / 240;

/** Keyboard camera motion with eased speed: pan along the ground and turn around the target. */
export class KeyCamera {
  /** Current speeds: right and forward pan, then turn. */
  private readonly speed = [0, 0, 0];

  private readonly controls: CameraControls;

  constructor(controls: CameraControls) {
    this.controls = controls;
  }

  /**
   * Advances `seconds` with the keys asking for `right`, `forward` and `turn`, each -1 to 1
   * (positive turn is to the left). Diagonal pans are no faster than straight ones. The ease is
   * solved exactly and arcs are integrated in short steps, so frame rate does not change the
   * path. Returns true if the camera moved.
   */
  update(right: number, forward: number, turn: number, seconds: number): boolean {
    const dt = Math.min(Math.max(seconds, 0), MAX_STEP);
    const pan = Math.max(Math.hypot(right, forward), 1);
    const wanted = [
      (right / pan) * KEY_PAN_SPEED,
      (forward / pan) * KEY_PAN_SPEED,
      Math.sign(turn) * KEY_TURN_SPEED,
    ];
    const steps = Math.ceil(dt / SUBSTEP);
    const h = dt / steps;
    const keep = Math.exp(-h / KEY_EASE);
    const moved = [0, 0, 0];
    let any = false;
    for (let step = 0; step < steps; step++) {
      for (let i = 0; i < 3; i++) {
        const gap = this.speed[i] - wanted[i];
        moved[i] = wanted[i] * h + gap * KEY_EASE * (1 - keep);
        this.speed[i] = wanted[i] + gap * keep;
        // Settle exactly once the glide is too slow to see.
        if (wanted[i] === 0 && Math.abs(this.speed[i]) < 1e-3) this.speed[i] = 0;
      }
      const azimuth = this.controls.azimuthAngle;
      if (moved[0] !== 0 || moved[1] !== 0)
        panAlongGround(this.controls, moved[0], moved[1], azimuth + moved[2] / 2);
      if (moved[2] !== 0) turnAroundTarget(this.controls, moved[2]);
      any ||= moved.some((m) => m !== 0);
    }
    return any;
  }

  /** Stops panning at once and keeps any turn, for a camera that starts following a car. */
  stopPan() {
    this.speed[0] = 0;
    this.speed[1] = 0;
  }

  /** Stops at once, for focus loss and hidden tabs. */
  stop() {
    this.speed.fill(0);
  }
}

/** How far off a sim offset is, metres, and which way it lies on screen for a camera turned to
 * `azimuth` radians: degrees clockwise from straight up. Sim y runs up the screen at 0. */
export function bearing(dx: number, dy: number, azimuth: number) {
  const right = dx * Math.cos(azimuth) + dy * Math.sin(azimuth);
  const up = dy * Math.cos(azimuth) - dx * Math.sin(azimuth);
  const degrees = (Math.atan2(right, up) * 180) / Math.PI;
  return { distance: Math.hypot(dx, dy), degrees };
}
