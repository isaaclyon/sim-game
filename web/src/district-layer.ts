// Districts on the map (ADR 0099): each one's ground in a colour of its own, the streets inside it,
// brighter where they are calm, and its name on a sign. Shown while one is drawn or the council board
// is open. The sim says whose ground it is and which streets count.
import * as THREE from 'three';
import { clearMesh, flat, mesh, Triangles } from './overlay-mesh.ts';
import type { DistrictMap, DistrictPreview } from './protocol.ts';
import { eachRing, outline } from './zone-preview.ts';

const COLORS = [0x4f7fd9, 0xb768e6, 0xe0709a, 0x2ea79b, 0xd9822b, 0x7a9a3a].map(
  (c) => new THREE.Color(c),
);
const color = (id: number) => COLORS[(id - 1) % COLORS.length];
const STREET = new THREE.Color(0xffffff);
const CALM = new THREE.Color(0x7bd88f);
const TAKEN = new THREE.Color(0xe5484d);
const STREET_HALF_M = 2.5;
/** Name signs: height on screen in CSS pixels, and texture pixels for each. */
const SIGN_PX = 32;
const SHARP = 3;
/** Half the view's height at one metre away, for the camera's 45 degrees. */
const VIEW = Math.tan(THREE.MathUtils.degToRad(45 / 2));
/** Metres above the ground, over most roofs. */
const SIGN_TOP_M = 30;

export class DistrictLayer {
  readonly group = new THREE.Group();
  private readonly ground = mesh(flat(0.38), 1.3, 0);
  private readonly streets = mesh(flat(0.85), 6, 0.06);
  private readonly picked = mesh(flat(0.5), 6.5, 0.2);
  private readonly edges = mesh(flat(1), 7, 0.3);
  private readonly signs = new THREE.Group();
  private readonly shownFor = { tool: false, board: false };
  private map: DistrictMap | null = null;

  constructor() {
    this.group.add(this.ground, this.streets, this.picked, this.edges, this.signs);
    this.group.visible = false;
  }

  show(why: 'tool' | 'board', on: boolean) {
    this.shownFor[why] = on;
    const visible = this.shownFor.tool || this.shownFor.board;
    if (visible === this.group.visible) return;
    this.group.visible = visible;
    this.draw();
  }

  set(map: DistrictMap) {
    this.map = map;
    this.draw();
  }

  setPreview(p: DistrictPreview | null) {
    const on = !!p && p.outlines.length > 0;
    this.picked.visible = this.edges.visible = on;
    if (!p || !on) return;
    const c = p.district === 0 ? TAKEN : color(p.district);
    const [fills, edges] = [new Triangles(), new Triangles()];
    eachRing(p.outlines, (ring) => {
      fills.ring(ring, 0, ring.length / 2, c);
      outline(edges, ring, c);
    });
    fills.upload(this.picked);
    edges.upload(this.edges);
  }

  private draw() {
    this.clearSigns();
    const { map } = this;
    const on = this.group.visible && !!map;
    this.ground.visible = this.streets.visible = on;
    if (!on) {
      clearMesh(this.ground);
      clearMesh(this.streets);
      return;
    }
    const ground = new Triangles();
    const [x0, y0, size, cols] = map.layout;
    // One patch per run of cells in a row.
    for (let i = 0; i < map.cells.length; ) {
      const id = map.cells[i];
      const row = Math.floor(i / cols);
      let end = i + 1;
      while (end < (row + 1) * cols && map.cells[end] === id) end++;
      if (id) {
        const [ax, bx] = [i - row * cols, end - row * cols].map((c) => x0 + c * size);
        const [ay, by] = [y0 + row * size, y0 + (row + 1) * size];
        ground.ring([ax, ay, bx, ay, bx, by, ax, by], 0, 4, color(id));
      }
      i = end;
    }
    ground.upload(this.ground);
    const streets = new Triangles();
    for (let i = 0; i < map.streets.length; i += 5) {
      const [ax, ay, bx, by, calm] = map.streets.subarray(i, i + 5);
      streets.segment(ax, ay, bx, by, STREET_HALF_M, calm ? CALM : STREET);
    }
    streets.upload(this.streets);
    for (const n of map.names) this.signs.add(nameSign(n));
  }

  private clearSigns() {
    for (const s of this.signs.children as THREE.Sprite[]) {
      s.material.map?.dispose();
      s.material.dispose();
    }
    this.signs.clear();
  }
}

/** A blue sign with the name, and a 30 roundel if its streets are calm. */
function nameSign(n: DistrictMap['names'][number]): THREE.Sprite {
  const canvas = document.createElement('canvas');
  const g = canvas.getContext('2d') as CanvasRenderingContext2D;
  const font = '700 17px Overpass, sans-serif';
  g.font = font;
  const text = g.measureText(n.name).width;
  const width = Math.ceil(text + 24 + (n.calm ? 28 : 0));
  canvas.width = width * SHARP;
  canvas.height = SIGN_PX * SHARP;
  g.scale(SHARP, SHARP);
  g.fillStyle = '#ffffff';
  g.beginPath();
  g.roundRect(0, 0, width, SIGN_PX, 7);
  g.fill();
  g.fillStyle = '#12508f';
  g.beginPath();
  g.roundRect(2, 2, width - 4, SIGN_PX - 4, 5);
  g.fill();
  g.fillStyle = '#ffffff';
  g.font = font;
  g.textBaseline = 'middle';
  g.fillText(n.name, 12, SIGN_PX / 2 + 1.5);
  if (n.calm) {
    const x = width - 20;
    const y = SIGN_PX / 2;
    g.beginPath();
    g.arc(x, y, 11.5, 0, 7);
    g.fill();
    g.strokeStyle = '#c8202f';
    g.lineWidth = 3;
    g.beginPath();
    g.arc(x, y, 9.5, 0, 7);
    g.stroke();
    g.fillStyle = '#1a1a1a';
    g.font = '800 11px Overpass, sans-serif';
    g.textAlign = 'center';
    g.fillText('30', x, y + 1);
  }
  const map = new THREE.CanvasTexture(canvas);
  map.colorSpace = THREE.SRGBColorSpace;
  const sprite = new THREE.Sprite(
    new THREE.SpriteMaterial({
      map,
      sizeAttenuation: false,
      depthTest: false,
      depthWrite: false,
      fog: false,
      toneMapped: false,
    }),
  );
  const pixel = (2 * VIEW) / innerHeight;
  sprite.position.set(n.x, SIGN_TOP_M, n.y);
  sprite.center.set(0.5, 0);
  sprite.scale.set(width * pixel, SIGN_PX * pixel, 1);
  sprite.renderOrder = 9;
  return sprite;
}
