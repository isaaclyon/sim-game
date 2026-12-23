import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { FireLayer } from '../src/fire-layer.ts';
import { PowerLayer } from '../src/power-layer.ts';
import { createSimScene } from '../src/scene.ts';
import { SchoolLayer } from '../src/school-layer.ts';
import { schoolAt } from '../src/school-view.ts';
import { thingUnder } from '../src/thing-pick.ts';
import { TransitLayer } from '../src/transit-layer.ts';

const none = new Float32Array();

/** A station at (100, 0), a high school at (0, 100) and a bus stop at (200, 0), all facing +y,
 * with a click's ray. */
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
  const transit = new TransitLayer();
  transit.set(new Float32Array([200, 0, 0, 1, 2]), none);
  const power = new PowerLayer();
  power.set(new Float32Array([3, 300, 0, 14, 0, 1, 300, -16, 0, -1, 0]), none, none);
  scene.add(fire.group, schools.group, transit.group, power.group);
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
      stops: transit.stops,
      schoolAt: (x, y) => schoolAt(view, x, y),
      stationAt: (x, y) => fire.at(x, y),
      stopAt: (x, y) => transit.at(x, y),
      plants: power.plants,
      plantAt: (x, y) => power.at(x, y),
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

test('a bus stop is picked by its shelter or its pavement, but not from the road', () => {
  const click = setup();
  assert.deepEqual(click([200, 8, 30], [200, 2.5, -2.1]), { kind: 'stop', x: 200, y: 0 });
  assert.equal(click([198, 60, -1], [198, 0, -1.1]).kind, 'stop');
  assert.equal(click([200, 60, 3], [200, 0, 3.1]), null);
});

test('a click picks a plant by its roof or its yard, but not by the pole beside it', () => {
  const click = setup();
  const plant = { kind: 'plant', x: 300, y: 0 };
  assert.deepEqual(click([300, 14, 80], [300, 5, 4]), plant);
  assert.equal(click([312, 60, 12], [312, 0, 12.1]).kind, 'plant');
  assert.equal(click([300, 14, -80], [300, 13, -16]), null);
});
