import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { PowerLayer } from '../src/power-layer.ts';
import { Clearance } from '../src/scenery/clearance.ts';
import { Scenery } from '../src/scenery/index.ts';
import { WATER_Y } from '../src/scenery/river-bed.ts';

/** A river 100 m wide between x = 300 and x = 400. */
const RINGS = new Float32Array([4, 300, -800, 400, -800, 400, 800, 300, 800]);
const NONE = new Float32Array();
const EDGES = new Float32Array([-800, -800, 800, 800]);

test('power poles in the river reach down to its water', () => {
  const low = (river) => {
    const layer = new PowerLayer();
    layer.river = new Scenery(new Clearance()).setRiver(river, EDGES);
    layer.set(NONE, new Float32Array([200, 0, 500, 0]), NONE);
    return new THREE.Box3().setFromObject(layer.group).min.y;
  };
  assert.ok(Math.abs(low(NONE)) < 0.01);
  assert.ok(Math.abs(low(RINGS) - WATER_Y) < 0.01);
});

test('street trees keep off a bridge and its ends', () => {
  const clearance = new Clearance();
  const scenery = new Scenery(clearance);
  // An avenue across the river.
  clearance.setRoads(new Float32Array([0, 0, 700, 0, 3]));
  const near = () => {
    scenery.setExtent([-800, -800, 800, 800], 2000);
    scenery.update();
    let n = 0;
    const [m, at] = [new THREE.Matrix4(), new THREE.Vector3()];
    scenery.group.traverse((mesh) => {
      if (!mesh.isInstancedMesh) return;
      for (let i = 0; i < mesh.count; i++) {
        mesh.getMatrixAt(i, m);
        at.setFromMatrixPosition(m);
        if (at.x > 292 && at.x < 408 && Math.abs(at.z) < 9) n++;
      }
    });
    return n;
  };
  assert.ok(near() > 5);
  scenery.setRiver(RINGS, EDGES);
  assert.equal(near(), 0);
});
