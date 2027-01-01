import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { Lighting } from '../src/lighting.ts';
import { RoadSurface } from '../src/road-surface.ts';
import { Clearance } from '../src/scenery/clearance.ts';
import { Scenery } from '../src/scenery/index.ts';
import { Sky } from '../src/sky.ts';

const roads = new Float32Array([0, 0, 120, 0, 0, 120, 0, 240, 40, 1]);

function buffers(group) {
  const found = new Set();
  group.traverse((m) => {
    if (!m.isMesh) return;
    const g = m.geometry;
    for (const a of [g.index, ...Object.values(g.attributes), m.instanceMatrix, m.instanceColor]) {
      if (a) found.add(a.data ?? a);
    }
  });
  return [...found];
}

test('ground waits for the camera, survives a return trip and is forgotten on reset', () => {
  const scenery = new Scenery(new Clearance());
  const patches = () => scenery.group.children.filter((m) => m.renderOrder === -10);
  const focus = new THREE.Vector3(100, 0, 100);
  let spare = false;
  const view = {
    seesGround: (box, margin = 0) => box.distanceToPoint(focus) <= margin,
    canRefine: () => spare,
    level: () => 'out',
  };
  scenery.setExtent([0, 0, 4000, 4000], 2000);
  assert.equal(patches().length, 0);
  scenery.update(view);
  const [first] = patches();
  assert.equal(patches().length, 1);
  focus.set(3900, 0, 3900);
  scenery.update(view);
  assert.equal(patches().length, 2, 'a jump cannot wait for spare time');
  focus.set(100, 0, 100);
  scenery.update(view);
  assert.equal(patches().length, 2);
  assert.equal(patches()[0], first);
  focus.set(1800, 0, 1800);
  spare = true;
  scenery.update(view);
  assert.equal(patches().length, 3, 'preload only one of the three nearby patches');
  scenery.restore();
  assert.equal(patches().length, 0);
  spare = false;
  scenery.update(view);
  assert.equal(patches().length, 1);
  assert.notEqual(patches()[0], first);
  scenery.setExtent([0, 0, 400, 400], 2000);
  scenery.update();
  assert.equal(patches().length, 1, 'no pending patch from the old town');
});

test('the PCF shadow map keeps full depth resolution with one colour channel', () => {
  const { map } = new Lighting(new THREE.Scene()).sun.shadow;
  assert.deepEqual([map.width, map.height], [2048, 2048]);
  assert.equal(map.texture.format, THREE.RedFormat);
  assert.equal(map.depthTexture.type, THREE.UnsignedIntType);
  assert.equal(map.depthTexture.compareFunction, THREE.LessEqualCompare);
});

test('sky, countryside and roads release large arrays after upload, then restore the same geometry', () => {
  const clearance = new Clearance();
  const ground = new Scenery(clearance);
  const sky = new Sky(new THREE.Color());
  const surface = new RoadSurface();
  clearance.setRoads(roads);
  ground.setExtent([-800, -800, 800, 800], 2000);
  ground.update();
  surface.set(roads);

  for (const layer of [ground, sky, surface]) {
    const attributes = buffers(layer.group);
    const saved = attributes.map((a) => a.array);
    for (const attr of attributes) attr.onUploadCallback();
    const total = saved.reduce((n, a) => n + a.byteLength, 0);
    const retained = attributes.reduce((n, a) => n + (a.array?.byteLength ?? 0), 0);
    assert.ok(total > 0 && retained < total / 10, `${retained} of ${total} bytes retained`);
    layer.restore();
    ground.update();
    const rebuilt = buffers(layer.group);
    assert.equal(rebuilt.length, saved.length);
    for (const [i, attr] of rebuilt.entries()) assert.deepEqual(attr.array, saved[i]);
  }

  // Redrawing after an edit must also work on the original context.
  for (const attr of buffers(ground.group)) attr.onUploadCallback();
  clearance.setRoads(new Float32Array());
  ground.update();
  assert.ok(buffers(ground.group).some((a) => a.isInstancedBufferAttribute && a.array));
});
