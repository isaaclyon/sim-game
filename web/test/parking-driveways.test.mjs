import assert from 'node:assert/strict';
import test from 'node:test';
import { garageEnd, houseDoorAt } from '../src/building-kit/houses.ts';
import { edge } from '../src/building-kit/polygon.ts';
import { apron, carsOn, driveway, frontWall, portal } from '../src/parking-driveways.ts';
import { lotStall, ParkingLayer } from '../src/parking-layer.ts';

/** A lot 18 m wide whose sidewalk starts `depth` metres in front of a wall facing +y. */
const lot = (depth) => [
  [-9, -20],
  [9, -20],
  [9, depth],
  [-9, depth],
];
const wall = frontWall(0, 0, 0, 1, 12);

test('the front wall runs as the building edge does', () => {
  const house = [
    [6, 0],
    [-6, 0],
    [-6, -14],
    [6, -14],
  ];
  const e = edge(house, 0);
  for (const key of ['a', 'u', 'n'])
    for (const i of [0, 1]) assert.ok(Math.abs(wall[key][i] - e[key][i]) < 1e-9, key);
});

test('driveways and aprons stop at the edge of the lot', () => {
  for (const depth of [1, 4, 6, 12]) {
    const drive = driveway(lot(depth), wall);
    assert.ok(drive.depth < depth && drive.depth > depth - 0.1);
    assert.ok(apron(lot(depth), wall, portal(2, wall)).depth < depth);
  }
  assert.equal(driveway(lot(0.2), wall), null);
  assert.equal(apron(lot(0.2), wall, portal(2, wall)), null);
});

test('a slanted edge stops the whole width of the paving', () => {
  const slanted = lot(0);
  slanted[2] = [9, 2];
  slanted[3] = [-9, 11];
  const drive = driveway(slanted, wall);
  const right = 6 - drive.s + drive.width / 2;
  assert.ok(drive.depth <= 6.5 - right / 2);
});

test('a garage door never covers the front door or its path', () => {
  for (let x = 0; x < 200; x++) {
    const L = 5 + (x % 10);
    const ring = [
      [x + L, 0],
      [x, 0],
      [x, -10],
      [x + L, -10],
    ];
    const door = houseDoorAt({ ring, front: 0 });
    const drive = driveway(
      [
        [x - 4, -20],
        [x + L + 4, -20],
        [x + L + 4, 8],
        [x - 4, 8],
      ],
      edge(ring, 0),
    );
    assert.ok(drive.s + drive.width / 2 <= door - 0.8, `${L} m wide`);
    assert.ok(garageEnd(L) >= 0.3);
  }
});

test('cars that would stick out over the sidewalk are in the garage', () => {
  assert.deepEqual(carsOn(driveway(lot(4.5), wall), [4.6]), []);
  assert.equal(carsOn(driveway(lot(6), wall), [4.6, 4.6]).length, 1);
  const [near, far] = carsOn(driveway(lot(12), wall), [4.6, 4.6]);
  assert.ok(near - 2.3 > 0 && far - near > 4.6 && far + 2.3 < 12);
});

test('the stalls of a public lot are inside it and apart', () => {
  const stalls = Array.from({ length: 36 }, (_, k) => lotStall(28, k));
  for (const [i, a] of stalls.entries()) {
    assert.ok(a.s >= 2.7 && a.s <= 25.3 && a.back >= 1.5 && a.back <= 26.5);
    for (const b of stalls.slice(i + 1))
      assert.ok(Math.abs(a.s - b.s) >= 4.99 || Math.abs(a.back - b.back) >= 2.9);
  }
});

test('a minute of parking moves cars without building anything again', () => {
  const layer = new ParkingLayer();
  const [garages, doors] = layer.group.children;
  const snapshot = (used) => ({
    garageUse: new Uint16Array([used]),
    lotUse: new Uint16Array([used]),
    curbUse: new Uint16Array(),
    pressure: new Float32Array(),
    curbCars: new Float32Array([1, 2, 0, 7]),
  });
  const cars = () => {
    let n = 0;
    layer.group.children[2].traverse((o) => {
      if (o.isInstancedMesh) n += o.count;
    });
    return n / 2;
  };
  layer.update({
    ...snapshot(0),
    garages: new Float32Array([0, 50, 50, 14, 0, 1, 36, 0]),
    curbs: new Float32Array(),
    lots: new Float32Array([1, 0, 1, 0, 0, 0, 1, 12, 4, ...lot(8).flat()]),
  });
  const built = [garages.geometry, doors.geometry];
  assert.ok(built.every((g) => g.getAttribute('position').count > 0));
  assert.equal(cars(), 1);
  layer.update(snapshot(1));
  assert.deepEqual([garages.geometry, doors.geometry], built);
  assert.equal(cars(), 3);
  layer.clear();
  assert.equal(cars(), 0);
  assert.equal(garages.geometry.getAttribute('position').count, 0);
});

test('the Parking view colours kerbs, private stalls and public lots over the road surface', () => {
  const layer = new ParkingLayer();
  layer.update({
    garages: new Float32Array([1, 50, 50, 16, 0, 1, 180, 0]),
    garageUse: new Uint16Array([180]),
    lotUse: new Uint16Array([0]),
    curbs: new Float32Array([0, 0, 20, 0, 0, 3]),
    curbUse: new Uint16Array([0, 0]),
    pressure: new Float32Array([0]),
    curbCars: new Float32Array(),
    lots: new Float32Array([2, 0, 1, 0, 0, 0, 1, 12, 4, ...lot(8).flat()]),
  });
  layer.setParkingView(true);
  const view = layer.group.children[3];
  assert.ok(view.visible && view.renderOrder > 5.5);
  const heights = new Set();
  const at = view.geometry.getAttribute('position');
  for (let i = 0; i < at.count; i++) heights.add(Math.round(at.getY(i) * 10) / 10);
  assert.deepEqual(
    [...heights].sort((a, b) => a - b),
    [0.2, 0.3, 10.9],
  );
});
