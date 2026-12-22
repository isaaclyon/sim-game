import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { FireLayer } from '../src/fire-layer.ts';
import { createSimScene } from '../src/scene.ts';
import { SchoolLayer } from '../src/school-layer.ts';
import { schoolAt } from '../src/school-view.ts';
import { thingUnder } from '../src/thing-pick.ts';

const none = new Float32Array();

/** A station at (100, 0) and a high school at (0, 100), both facing +y, with a click's ray. */
function setup(wall = null) {
  const scene = createSimScene();
  const [fire, schools] = [new FireLayer(), new SchoolLayer()];
  fire.set({
    stations: new Float32Array([100, 0, 12, 0, 1]),
    fires: none,
    ruins: none,
    coverRoads: none,
    coverBuildings: none,
  });
  schools.set(new Float32Array([1, 0, 100, 18, 0, 1]));
  scene.add(fire.group, schools.group);
  scene.updateMatrixWorld(true);
  const view = new Float32Array([0, 100, 18, 0, 1, 1, 120, 0, 31]);
  return (from, to) => {
    const origin = scene.localToWorld(new THREE.Vector3(...from));
    const target = scene.localToWorld(new THREE.Vector3(...to));
    const ray = new THREE.Raycaster(origin, target.sub(origin).normalize());
    // Where the same line meets the ground, in sim metres.
    const k = from[1] / (from[1] - to[1]);
    const ground = { x: from[0] + (to[0] - from[0]) * k, z: from[2] + (to[2] - from[2]) * k };
    return thingUnder(ray, ground, {
      buildings: { hit: () => wall },
      schools: schools.group,
      stations: fire.stations,
      schoolAt: (x, y) => schoolAt(view, x, y),
      stationAt: (x, y) => fire.at(x, y),
    });
  };
}

test('a click on a roof picks the station or school it is on, not the ground behind', () => {
  const click = setup();
  const station = { kind: 'station', x: 100, y: 0 };
  // A low view from the road: the line through the roof meets the ground far behind the site.
  assert.deepEqual(click([100, 14, 80], [100, 5, 0]), station);
  assert.deepEqual(click([0, 14, 200], [0, 5, 100]), { kind: 'building', id: 31 });
  assert.equal(click([50, 50, 50], [50, 0, 50.1]), null);
});

test('open ground on a site counts, and a building in front wins', () => {
  assert.equal(setup()([111, 60, 11], [111, 0, 11.1]).kind, 'station');
  const front = setup({ distance: 1, id: 7 });
  assert.deepEqual(front([100, 14, 80], [100, 5, 0]), { kind: 'building', id: 7 });
  const behind = setup({ distance: 1e4, id: 7 });
  assert.equal(behind([100, 14, 80], [100, 5, 0]).kind, 'station');
});
