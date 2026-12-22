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
