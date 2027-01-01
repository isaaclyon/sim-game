import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { Lighting, moonDirection, sunDirection } from '../src/lighting.ts';
import { createSimScene } from '../src/scene.ts';
import { Sky, twilight } from '../src/sky.ts';

const HOUR = 3600;

test('the sun is up by day, the moon by night, and both stay where the camera can see the moon', () => {
  const [sun, moon] = [new THREE.Vector3(), new THREE.Vector3()];
  for (let hour = 0; hour < 24; hour += 0.5) {
    if (hour === 6 || hour === 18) continue;
    const day = hour > 6 && hour < 18;
    assert.equal(sunDirection(hour * HOUR, sun).y > 0, day, `sun at ${hour}`);
    assert.equal(moonDirection(hour * HOUR, moon).y > 0, !day, `moon at ${hour}`);
    assert.ok(Math.asin(moon.y) < THREE.MathUtils.degToRad(15));
  }
});

test('the drawn sun is where the daytime light comes from', () => {
  const lighting = new Lighting(createSimScene());
  for (const hour of [8, 12, 16]) {
    lighting.setTime(hour * HOUR);
    lighting.update(createSimScene(), new THREE.Vector3(), 300);
    const from = lighting.sun.position.clone().sub(lighting.sun.target.position).normalize();
    assert.ok(from.distanceTo(sunDirection(hour * HOUR, new THREE.Vector3())) < 1e-6);
  }
});

test('twilight peaks at sunrise and sunset only', () => {
  assert.equal(twilight(0), 0);
  assert.equal(twilight(12 * HOUR), 0);
  assert.equal(twilight(6 * HOUR), 1);
  assert.equal(twilight(18 * HOUR), 1);
});

test('every sky layer draws first, in the opaque pass, without touching depth', () => {
  const sky = new Sky(new THREE.Color());
  sky.update({ secondOfDay: 20 * HOUR, overcast: 0 }, 100);
  assert.equal(sky.group.children.length, 3);
  for (const { renderOrder, material, frustumCulled } of sky.group.children) {
    assert.ok(renderOrder < -11, 'behind the hills');
    assert.equal(material.transparent, false, 'transparent objects draw over the city');
    assert.equal(material.depthTest || material.depthWrite, false);
    assert.equal(frustumCulled, false);
  }
});
