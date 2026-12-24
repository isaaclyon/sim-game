// Draws the sim's bus stops, and the way each line's buses drive when the bus view, the bus
// line tool or a line's card asks for it (ADR 0069). Display only.
import * as THREE from 'three';
import { createBusStop, disposeBusStop } from './bus-stop.ts';
import { gridColor } from './network-tint.ts';
import { clearMesh, flat, mesh, Triangles } from './overlay-mesh.ts';
import { BUS_STOP_STRIDE } from './protocol.ts';

/** Half width of a line's ribbon, and how far apart lines on one road are drawn, metres. */
const HALF = 0.9;
const APART = 2.2;
/** A stop's disc in the bus view, metres. */
const DISC = 2.2;
/** Between the dots of a way on foot, metres. */
const DOT_STEP = 1.8;
/** A click this far from a stop's middle, along the kerb and back from it, is on it, metres. */
const ALONG = 4;
const BACK = 3.2;

/** A line's colour, the same for the same line; never red. */
export const lineColor = (line: number) => gridColor(line);

/** `points` (`[x, y]` each) moved `by` metres to the right of the way they run, so that lines
 * sharing a road show side by side. */
export function sideways(points: ArrayLike<number>, by: number): number[] {
  const out: number[] = [];
  const n = points.length / 2;
  for (let i = 0; i < n; i++) {
    const [a, b] = [Math.max(0, i - 1), Math.min(n - 1, i + 1)];
    const dx = points[2 * b] - points[2 * a];
    const dy = points[2 * b + 1] - points[2 * a + 1];
    const length = Math.hypot(dx, dy) || 1;
    out.push(points[2 * i] + (dy / length) * by, points[2 * i + 1] - (dx / length) * by);
  }
  return out;
}

export class TransitLayer {
  readonly group = new THREE.Group();
  /** One model per stop, for picking. */
  readonly stops = new THREE.Group();
  private places: Float32Array = new Float32Array();
  private routes: Float32Array = new Float32Array();
  /** Over roads and their paint, like the traffic view. */
  private readonly ways = mesh(flat(0.9), 6, 0.06);
  private vias: Float32Array = new Float32Array();
  private readonly draft = mesh(flat(0.92), 6, 0.07);
  private readonly foot = mesh(flat(0.95), 7, 0.08);
  private bulldoze = false;
  private view = false;
  private drawing: number | null = null;
  private picked: number | null = null;

  constructor() {
    this.group.add(this.stops, this.draft, this.foot, this.ways);
  }

  /** See `transit` in protocol-transit.ts. */
  set(stops: Float32Array, routes: Float32Array, vias: Float32Array) {
    this.vias = vias;
    this.stops.children.forEach(disposeBusStop);
    this.stops.clear();
    this.places = stops;
    this.routes = routes;
    for (let i = 0; i < stops.length; i += BUS_STOP_STRIDE) {
      const [x, y, fx, fy, line] = stops.subarray(i, i + BUS_STOP_STRIDE);
      const stop = createBusStop(lineColor(line));
      stop.position.set(x, 0, y);
      // Local +z is the front; turn it to face the road, as stations do.
      stop.rotation.y = Math.atan2(fx, fy);
      this.stops.add(stop);
    }
    this.draw();
  }

  /** The sim sends the round as it would be, including the leg back, and the way people walk to a
   * platform. */
  preview(way?: Float32Array, start = 0, end = 0, walk?: Float32Array) {
    const was = this.draft.visible;
    const line = this.drawing;
    const round = line === null || !way ? [] : sideways(way, ((line % 3) - 1) * APART);
    this.draft.visible = round.length > 0;
    if (was !== this.draft.visible) this.draw();
    // Before a line has its first stop there is only the way to it.
    this.foot.visible = !!walk?.length;
    const t = new Triangles();
    const color = lineColor(line ?? 0);
    const next = color.clone().lerp(new THREE.Color(0xffffff), 0.52);
    for (let k = 0; k + 3 < round.length; k += 2) {
      const active = k >= start && k < end;
      t.segment(
        round[k],
        round[k + 1],
        round[k + 2],
        round[k + 3],
        active ? 1.9 : k < start ? 1.4 : 0.7,
        active ? next : color,
      );
    }
    if (round.length) t.upload(this.draft);
    else clearMesh(this.draft);
    if (!walk?.length) return clearMesh(this.foot);
    const f = new Triangles();
    dots(f, walk);
    f.upload(this.foot);
  }

  showVias(on: boolean) {
    if (this.bulldoze === on) return;
    this.bulldoze = on;
    this.draw();
  }

  /** Whether a stop's pavement holds a ground point. */
  at(x: number, y: number): boolean {
    const s = this.places;
    for (let i = 0; i < s.length; i += BUS_STOP_STRIDE) {
      const [dx, dy, fx, fy] = [x - s[i], y - s[i + 1], s[i + 2], s[i + 3]];
      const back = -(dx * fx + dy * fy);
      if (Math.abs(dx * fy - dy * fx) <= ALONG && back >= -0.5 && back <= BACK) return true;
    }
    return false;
  }

  /** The bus view shows every line. */
  setView(on: boolean) {
    this.view = on;
    this.draw();
  }

  /** The line being drawn stands out from the others. */
  setDrawing(line: number | null) {
    if (this.drawing === line) return;
    this.preview();
    this.drawing = line;
    this.draw();
  }

  /** The line on the inspector card shows even outside the bus view. */
  setPicked(line: number | null) {
    if (this.picked === line) return;
    this.picked = line;
    this.draw();
  }

  private draw() {
    const one = this.drawing ?? this.picked;
    this.ways.visible = this.view || one !== null || this.bulldoze;
    if (!this.ways.visible) return clearMesh(this.ways);
    const shown = (line: number) => this.view || line === one;
    const half = (line: number) => (line === one ? 1.6 * HALF : HALF);
    const t = new Triangles();
    const { routes, places } = this;
    for (let i = 0; i < routes.length; i += 2 + 2 * routes[i + 1]) {
      const [line, n] = [routes[i], routes[i + 1]];
      if (!shown(line) || (this.draft.visible && line === this.drawing)) continue;
      const way = sideways(routes.subarray(i + 2, i + 2 + 2 * n), ((line % 3) - 1) * APART);
      const color = lineColor(line);
      for (let k = 0; k + 1 < n; k++)
        t.segment(way[2 * k], way[2 * k + 1], way[2 * k + 2], way[2 * k + 3], half(line), color);
    }
    for (let i = 0; i < places.length; i += BUS_STOP_STRIDE) {
      const [x, y, fx, fy, line] = places.subarray(i, i + BUS_STOP_STRIDE);
      if (shown(line)) disc(t, x - fx * 1.2, y - fy * 1.2, lineColor(line));
    }
    for (let i = 0; i < this.vias.length; i += 3) {
      const [line, x, y] = this.vias.subarray(i, i + 3);
      if (!shown(line) && !this.bulldoze) continue;
      const diamond = (r: number, c: THREE.Color) =>
        t.ring([x - r, y, x, y - r, x + r, y, x, y + r], 0, 4, c);
      diamond(3.6, new THREE.Color(0xffffff));
      diamond(2.3, lineColor(line));
    }
    t.upload(this.ways);
  }
}

/** A dotted line: the way on foot. */
function dots(t: Triangles, walk: Float32Array) {
  const white = new THREE.Color(0xffffff);
  let due = 0;
  for (let k = 0; k + 3 < walk.length; k += 2) {
    const [ax, ay, bx, by] = walk.subarray(k, k + 4);
    const length = Math.hypot(bx - ax, by - ay);
    for (; due < length; due += DOT_STEP) {
      const f = due / length;
      disc(t, ax + (bx - ax) * f, ay + (by - ay) * f, white, 0.45);
    }
    due -= length;
  }
}

function disc(t: Triangles, x: number, y: number, color: THREE.Color, radius = DISC) {
  const ring = Array.from({ length: 20 }, (_, k) => {
    const a = (k / 20) * Math.PI * 2;
    return [x + Math.cos(a) * radius, y + Math.sin(a) * radius];
  });
  t.ring(ring.flat(), 0, 20, color);
}
