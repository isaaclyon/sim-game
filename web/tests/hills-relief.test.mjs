import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { standOnLand } from '../src/building-kit/stand.ts';
import { drape } from '../src/drape.ts';
import { liftAt, meetLand, setRelief, summit } from '../src/relief.ts';
import { subdivide } from '../src/subdivide.ts';

/** A map 320 m square in cells of 16 m that climbs 1 m in 10 to the east, with a river at x = 0. */
const N = 21;
function slope() {
  const cm = new Int16Array(N * N);
  for (let k = 0; k < cm.length; k++) cm[k] = k % N === 0 ? -400 : (k % N) * 160;
  setRelief(cm, [100, -50, 420, 270]);
}
const flat = () => setRelief(new Int16Array(), []);
const near = (a, b, by = 0.05) => assert.ok(Math.abs(a - b) < by, `${a} is not ${b}`);

test('the page finds the height of the land between its grid points and past its edge', () => {
  slope();
  near(summit(), 32);
  near(liftAt(100, 0), 0);
  near(liftAt(260, 0), 16);
  near(liftAt(268, 13), 16.8);
  near(liftAt(420 + 5000, 0), 0);
  flat();
  assert.equal(liftAt(260, 0), 0);
});

test('a ray meets the side of the hill, not the plain under it', () => {
  slope();
  const down = new THREE.Ray(new THREE.Vector3(260, 200, 0), new THREE.Vector3(0, -1, 0));
  near(meetLand(down).y, 16);
  const across = new THREE.Ray(new THREE.Vector3(120, 20, 0), new THREE.Vector3(1, 0, 0));
  near(meetLand(across).x, 300, 0.2);
  assert.equal(
    meetLand(new THREE.Ray(new THREE.Vector3(260, 60, 0), new THREE.Vector3(0, 1, 0))),
    null,
  );
  flat();
  assert.equal(meetLand(down).y, 0);
});

test('long triangles are cut up without holes or changed colours', () => {
  const g = new THREE.BufferGeometry();
  g.setAttribute(
    'position',
    new THREE.Float32BufferAttribute([0, 0, 0, 300, 0, 0, 300, 0, 10, 0, 0, 10, 0, 1, 0], 3),
  );
  g.setAttribute(
    'color',
    new THREE.Float32BufferAttribute([0, 0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0], 3),
  );
  g.setIndex([0, 1, 2, 0, 2, 3]);
  subdivide(g);
  const [p, c, index] = [g.getAttribute('position'), g.getAttribute('color'), g.index.array];
  let area = 0;
  for (let i = 0; i < index.length; i += 3) {
    const [a, b, d] = [0, 1, 2].map((k) =>
      new THREE.Vector3().fromBufferAttribute(p, index[i + k]),
    );
    area += b.clone().sub(a).cross(d.clone().sub(a)).length() / 2;
    for (const [u, v] of [
      [a, b],
      [b, d],
      [d, a],
    ])
      assert.ok(u.distanceTo(v) <= 40);
  }
  near(area, 3000);
  for (let i = 0; i < p.count; i++) near(c.getX(i), p.getX(i) / 300, 1e-4);
});

test('a building stands level on the high side of its lot and reaches down to the low side', () => {
  slope();
  const g = new THREE.BoxGeometry(10, 8, 10).translate(265, 4, 5);
  g.clearGroups();
  g.addGroup(0, g.index.count, 0);
  standOnLand(g, new Float32Array([1, 8, 0, 0, 0, 4, 260, 0, 270, 0, 270, 10, 260, 10]));
  g.computeBoundingBox();
  near(g.boundingBox.max.y, 17 + 8);
  near(g.boundingBox.min.y, 16 - 0.4);
  flat();
});

test('a model with a place of its own moves up once, on a base; a flat map moves nothing', () => {
  const scene = new THREE.Scene();
  const plant = new THREE.Group().add(
    new THREE.Mesh(new THREE.BoxGeometry(20, 6, 20).translate(0, 3, 0)),
  );
  plant.position.set(260, 0, 0);
  scene.add(plant);
  drape(scene);
  assert.equal(plant.position.y, 0);
  slope();
  drape(scene);
  drape(scene);
  near(plant.position.y, 17);
  assert.equal(plant.children.length, 2);
  assert.ok(new THREE.Box3().setFromObject(plant).min.y < 15);
  flat();
});
