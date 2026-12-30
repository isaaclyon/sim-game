import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { BridgeLayer, railGeometry, underGeometry } from '../src/bridge-layer.ts';
import { BRIDGES } from '../src/palette.ts';
import { roadHalfWidth } from '../src/road-widths.ts';
import { Clearance } from '../src/scenery/clearance.ts';
import { River } from '../src/scenery/river.ts';
import { riverMeshes, WATER_Y } from '../src/scenery/river-bed.ts';

/** A street and a main road over a river 100 m wide. */
const BRIDGE = new Float32Array([0, 0, 100, 0, 0]);
const MAIN = new Float32Array([0, 0, 0, 100, 1]);
const box = (geometry) =>
  new THREE.Box3().setFromBufferAttribute(geometry.getAttribute('position'));

test('a bridge stands in the water, under the road, with railings at its edges', () => {
  for (const [data, cls, across] of [
    [BRIDGE, 0, 'z'],
    [MAIN, 1, 'x'],
  ]) {
    const half = roadHalfWidth(cls) + 2;
    const under = box(underGeometry(data, BRIDGES.town));
    assert.ok(Math.abs(under.max[across] - half) < 0.01);
    assert.equal(under.min.y, WATER_Y);
    assert.ok(under.max.y < 0, 'the road draws over it');
    const rails = box(railGeometry(data, BRIDGES.town));
    assert.ok(rails.max[across] < half + 0.2 && rails.max[across] > half - 0.5);
    assert.ok(rails.min.y === 0 && rails.max.y > 1);
  }
});

test('railings leave a road at the bank open', () => {
  const clearance = new Clearance();
  // The bridge meets a street at its east end.
  clearance.setRoads(new Float32Array([-50, 0, 100, 0, 0, 100, -80, 100, 80, 0]));
  const layer = new BridgeLayer(clearance);
  layer.set(BRIDGE);
  const rails = layer.group.children[1];
  const far = box(rails.geometry).max.x;
  assert.ok(far < 100 - roadHalfWidth(0) && far > 85, `${far}`);
  layer.set(new Float32Array());
  assert.equal(rails.visible, false);
});

test('the river opens the ground only inside its outline', () => {
  const river = new River(
    new Float32Array([4, 0, 0, 100, 0, 100, 1000, 0, 1000]),
    [-500, 0, 500, 1000],
    // Its middle goes on past both ends of the map.
    new Float32Array([50, 3, 50, 0, 50, -300, 50, -600, 50, 3, 50, 1000, 50, 1300, 50, 1600]),
  );
  const [shore, opening, water] = riverMeshes(river, -9);
  assert.ok(shore.renderOrder < opening.renderOrder && opening.renderOrder < water.renderOrder);
  const inside = (mesh) => box(mesh.geometry);
  assert.ok(inside(opening).min.z < -400 && inside(opening).max.z > 1400, 'and past the map');
  assert.equal(inside(water).min.y, WATER_Y);
  // Marks its pixels; the water draws on those alone.
  assert.equal(opening.material.stencilZPass, THREE.ReplaceStencilOp);
  assert.equal(opening.material.colorWrite, false);
  assert.equal(water.material.stencilFunc, THREE.EqualStencilFunc);
});
