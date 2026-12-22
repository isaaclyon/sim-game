import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { badgeLabel, groupProblems, ProblemBadges, shareArea } from '../src/problem-badges.ts';

const spot = (x, y, top = 5) => ({ x, y, top });

test('badges share wider areas as the camera pulls back, and none up close', () => {
  assert.equal(shareArea(0.1), 0);
  assert.equal(shareArea(1), 128);
  assert.equal(shareArea(2), 256);
});

test('neighbours merge into one badge with a count, over the tallest roof', () => {
  const spots = [spot(10, 10), spot(20, 30, 12), spot(100, 10)];
  assert.equal(groupProblems(spots, 0).length, 3);
  const [near, far] = groupProblems(spots, 64);
  assert.deepEqual(near, { x: 15, y: 20, top: 12, count: 2 });
  assert.equal(far.count, 1);
  assert.deepEqual([1, 2, 99, 100].map(badgeLabel), ['', '2', '99', '99+']);
});

test('a building without either service shows both badges side by side, and updates clear them', () => {
  const badges = new ProblemBadges(() => new THREE.Texture());
  badges.set('power', [spot(10, 10), spot(200, 10)]);
  badges.set('water', [spot(10, 10)]);
  const draw = (distance) => badges.update(distance, 45, 900);
  draw(50);
  const at = badges.group.children.map((s) => [s.position.x, s.center.x]);
  assert.deepEqual(at, [
    [10, 1],
    [10, 0],
    [200, 0.5],
  ]);
  const before = badges.group.children[0];
  draw(51);
  assert.equal(badges.group.children[0], before, 'the same zoom step rebuilds nothing');
  badges.set('power', []);
  badges.set('water', []);
  draw(51);
  assert.equal(badges.group.children.length, 0);
});

test('badges sharing an area stand over the middle and the tallest of both kinds', () => {
  const badges = new ProblemBadges(() => new THREE.Texture());
  badges.set('power', [spot(10, 10, 5)]);
  badges.set('water', [spot(30, 50, 40)]);
  badges.update(2000, 45, 900);
  const at = badges.group.children.map((s) => s.position.toArray());
  assert.deepEqual(at, [
    [20, 40, 30],
    [20, 40, 30],
  ]);
});
