import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { createCoalPlant } from '../src/coal-plant.ts';
import { plantNight } from '../src/plant-lights.ts';
import { PowerLayer } from '../src/power-layer.ts';
import { PlantKind } from '../src/protocol.ts';
import { SmokeLayer } from '../src/smoke-layer.ts';
import { createCharge, createThermalPlant, THERMAL_HALF, VENTS } from '../src/thermal-plants.ts';

const KINDS = [PlantKind.Gas, PlantKind.Geothermal, PlantKind.Nuclear, PlantKind.Battery];
const none = new Float32Array();
/** [kind, x, y, half, front, terminal, output, grid, charge], as in protocol.ts. */
const record = (kind, output = 0, charge = 0) =>
  new Float32Array([kind, 100, 200, THERMAL_HALF[kind], 0, 1, 0, 0, output, 0, charge]);

test('each model stays on its land and draws as one shared mesh', () => {
  for (const kind of KINDS) {
    const half = THERMAL_HALF[kind];
    const plant = createThermalPlant(kind, half);
    const { min, max } = new THREE.Box3().setFromObject(plant);
    assert.equal(min.y, 0);
    const edge = half + 1e-3;
    assert.ok(min.x >= -edge && max.x <= edge && min.z >= -edge && max.z <= edge, `${kind}`);
    assert.ok(plant.geometry.getAttribute('position').count / 3 < 6000);
    assert.equal(createThermalPlant(kind, half).geometry, plant.geometry);
    for (const vent of VENTS[kind] ?? []) assert.ok(Math.abs(vent.top - max.y) < 0.1);
  }
});

test('a battery shows how full it is', () => {
  const layer = new PowerLayer();
  const strip = (charge) => {
    layer.set(record(PlantKind.Battery, 0, charge), none, none);
    return layer.plants.children[0].children[1];
  };
  assert.ok(Math.abs(strip(1).scale.x - 2 * strip(0.5).scale.x) < 1e-6);
  assert.equal(strip(0).visible, false);
});

test('the charge strip and a few windows glow at night', () => {
  const glow = (mesh) => {
    const at = mesh.geometry.getAttribute('nightEmission');
    let most = 0;
    for (let i = 0; at && i < at.count; i++) most = Math.max(most, at.getX(i), at.getY(i));
    return most;
  };
  assert.ok(glow(createCharge(1)) > 0.5);
  for (const kind of [PlantKind.Gas, PlantKind.Geothermal, PlantKind.Nuclear])
    assert.ok(glow(createThermalPlant(kind, 10)) > 0.5, `${kind}`);
  assert.ok(glow(createCoalPlant(22)) > 0.5);
  const layer = new PowerLayer();
  layer.animate(0, 0.8);
  assert.equal(plantNight.value, 0.8);
  layer.animate(0, 0);
});

test('gas smokes only while it burns fuel, and cooling towers always steam', () => {
  const layer = new SmokeLayer();
  const puffs = (plants) => {
    layer.setPlants(plants);
    layer.animate(100, [100, 200]);
    return layer.group.children[0].count;
  };
  assert.equal(puffs(record(PlantKind.Gas)), 0);
  assert.ok(puffs(record(PlantKind.Gas, 500)) > 0);
  assert.ok(puffs(record(PlantKind.Nuclear, 20000)) > 0);
  assert.equal(puffs(record(PlantKind.Geothermal, 1500)), 0);
});
