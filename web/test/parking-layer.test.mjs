import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { ParkingLayer } from '../src/parking-layer.ts';
import { Zone } from '../src/protocol.ts';
import { VEHICLES } from '../src/vehicle-models.ts';

function meshes(group) {
  const result = [];
  group.traverse((m) => {
    if (m.isMesh) result.push(m);
  });
  return result;
}

function lots(n, depth = 8) {
  // Building 0 was removed. The first record is building 1, with its front facing +y.
  const data = [];
  for (let i = 0; i < n; i++) {
    const x = i * 24;
    data.push(
      1,
      i + 1,
      Zone.ResidentialLow,
      x + 10,
      4,
      0,
      1,
      12,
      4,
      x,
      0,
      x + 20,
      0,
      x + 20,
      4 + depth,
      x,
      4 + depth,
    );
  }
  return new Float32Array(data);
}

function layout(n) {
  const curbs = [];
  const garages = [];
  for (let i = 0; i < n; i++) {
    const x = i * 24;
    curbs.push(x, 21, x + 24, 21, i * 2, 4, x + 24, 27, x, 27, i * 2 + 1, 4);
    garages.push(i % 2, x, 60, 14, 0, 1, 36, i);
  }
  return { lots: lots(n), curbs: new Float32Array(curbs), garages: new Float32Array(garages) };
}

function activity(n) {
  const parked = [];
  for (let i = 0; i < n; i++) parked.push(i * 24 + 3, 21, 0, i * 31);
  const lotUse = new Uint16Array(n + 1);
  lotUse.fill(1, 1);
  return {
    curbCars: new Float32Array(parked),
    curbUse: new Uint16Array(2 * n).fill(1),
    garageUse: new Uint16Array(n),
    pressure: new Float32Array(n),
    lotUse,
  };
}

test('hundreds of garages, lots and kerbs share batches; leaving Parking frees the overlay', () => {
  const layer = new ParkingLayer();
  const n = 240;
  layer.update({ ...layout(n), ...activity(n) });
  const before = meshes(layer.group).filter((m) => m.isInstancedMesh);
  assert.ok(before.length <= VEHICLES.length * 2 + 3);
  const buffers = before.map((m) => m.instanceMatrix);
  layer.setParkingView(true);
  const overlay = meshes(layer.group).find((m) => m.renderOrder === 6);
  assert.ok(overlay.visible);
  const vertices = () => overlay.geometry.attributes.position?.count ?? 0;
  // Four vertices per driveway, public site and kerb on each side.
  assert.equal(vertices(), 16 * n);
  const geometry = overlay.geometry;
  const old = geometry.attributes.color.getX(0);
  const dynamic = activity(n);
  dynamic.lotUse[1] = 0;
  layer.update(dynamic);
  assert.equal(overlay.geometry, geometry);
  assert.notEqual(geometry.attributes.color.getX(0), old, 'activity changes colour in place');
  const current = meshes(layer.group).filter((m) => m.isInstancedMesh);
  assert.equal(current.length, before.length);
  for (const [i, m] of current.entries()) assert.equal(m.instanceMatrix, buffers[i]);
  let dropped = false;
  geometry.addEventListener('dispose', () => {
    dropped = true;
  });
  layer.setParkingView(false);
  assert.ok(dropped);
  assert.equal(vertices(), 0);
  layer.setParkingView(true);
  assert.equal(vertices(), 16 * n);

  // A fresh city must not retain a single visible instance or the old city's large arrays.
  layer.update({ ...layout(0), ...activity(0) });
  assert.equal(vertices(), 0);
  for (const m of meshes(layer.group)) {
    if (!m.isInstancedMesh) continue;
    assert.equal(m.count, 0);
    assert.ok(m.instanceMatrix.count <= 256);
  }
});

test('curb cars use the sim pose exactly once, even beside a multi-segment bend', () => {
  const layer = new ParkingLayer();
  const frame = { ...layout(0), ...activity(0) };
  frame.curbs = new Float32Array([0, 0, 6, 4, 2, 4, 6, 4, 14, 5, 2, 4]);
  frame.curbUse = new Uint16Array([0, 0, 1, 0]);
  frame.pressure = new Float32Array(2);
  frame.curbCars = new Float32Array([88, 43, Math.PI / 2, 11]);
  layer.update(frame);
  const cars = meshes(layer.group).filter((m) => m.isInstancedMesh && m.count > 0);
  assert.equal(cars.length, 2, 'body and trim');
  for (const m of cars) {
    assert.equal(m.count, 1);
    const matrix = new THREE.Matrix4();
    m.getMatrixAt(0, matrix);
    assert.equal(matrix.elements[12], 88);
    assert.equal(matrix.elements[14], 43);
    assert.ok(Math.abs(matrix.elements[2] - 1) < 1e-5);
  }
});

test('short front yards stop at the lot edge, with no car poking into the street', () => {
  const layer = new ParkingLayer();
  const frame = { ...layout(0), ...activity(0), lotUse: new Uint16Array([0, 1]) };
  const count = () =>
    meshes(layer.group)
      .filter((m) => m.isInstancedMesh)
      .reduce((n, m) => n + m.count, 0);
  layer.update({ ...frame, lots: lots(1, 2) });
  assert.equal(count(), 0, 'car stays inside the garage');
  layer.update({ ...frame, lots: lots(1, 9) });
  assert.equal(count(), 2, 'the car at building 1 has a body and trim');
  layer.update({ ...activity(0), lotUse: new Uint16Array([1, 0]) });
  assert.equal(count(), 0, 'removed building 0 cannot take over the driveway');
});
