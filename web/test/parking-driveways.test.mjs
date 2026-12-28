import assert from 'node:assert/strict';
import test from 'node:test';
import { apron, carOn, carsAcross, driveway } from '../src/parking-driveways.ts';

/** A lot 16 m wide whose sidewalk starts `depth` metres in front of a wall facing +y. */
const lot = (depth) => [
  [-8, -20],
  [8, -20],
  [8, depth],
  [-8, depth],
];
const wall = { x: 0, y: 0, fx: 0, fy: 1, width: 12 };

test('driveways and aprons stop at the edge of the lot', () => {
  for (const depth of [1, 4, 6, 12]) {
    for (const stalls of [1, 2]) {
      const drive = driveway(lot(depth), wall, stalls);
      assert.ok(drive.depth < depth && drive.depth > depth - 0.1);
      assert.equal(carsAcross(drive), stalls);
    }
    assert.ok(apron(lot(depth), wall, 5).depth < depth);
  }
  assert.equal(driveway(lot(0.2), wall, 1), null);
  assert.equal(apron(lot(0.2), wall, 5), null);
});

test('a slanted edge stops the whole width of the paving', () => {
  const slanted = [
    [-8, -20],
    [8, -20],
    [8, 2],
    [-8, 10],
  ];
  const drive = driveway(slanted, wall, 2);
  // The wall's right is +x here, where the edge comes nearer.
  assert.ok(drive.depth <= 6 - (drive.side + drive.width / 2) / 2);
});

test('cars that would stick out over the sidewalk are in the garage', () => {
  assert.equal(carOn(driveway(lot(4.5), wall, 1), 0, 4.6), null);
  for (const depth of [5.5, 7, 12]) {
    const drive = driveway(lot(depth), wall, 2);
    for (const k of [0, 1]) {
      const at = carOn(drive, k, 4.6);
      assert.ok(at.out - 2.3 > 0 && at.out + 2.3 < depth);
      assert.ok(Math.abs(at.side - drive.side) + 0.95 <= drive.width / 2);
    }
  }
});
