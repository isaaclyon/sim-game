// What a zoning click or drag would change (ADR 0083), drawn over the city: the ground in its new
// colour, striped with the old one where it is zoned already, an edge round each block, side or
// lot picked, buildings that would empty (amber) or be demolished (red), and alleys it would cut.
// The sim decides all of it.
import * as THREE from 'three';
import { mesh, Triangles } from './overlay-mesh.ts';
import { Zone, type ZonePreview } from './protocol.ts';

/** Bright versions of the zone colours, which must stand out over the plain tints. */
export const ZONE_BRIGHT: Record<number, THREE.Color> = Object.fromEntries(
  Object.entries({
    [Zone.Agriculture]: 0xffdf69,
    [Zone.None]: 0xe5484d,
    [Zone.ResidentialLow]: 0x7bd88f,
    [Zone.Townhouse]: 0x58b84a,
    [Zone.ResidentialHigh]: 0x2e9e4f,
    [Zone.Homes]: 0x36b257,
    [Zone.CommercialLow]: 0x6fb3ff,
    [Zone.CommercialHigh]: 0x2f6fd0,
    [Zone.IndustrialLow]: 0xf2c94c,
    [Zone.IndustrialHigh]: 0xd9822b,
    [Zone.Shops]: 0x4a8fee,
    [Zone.Industry]: 0xe6a03a,
    [Zone.Mixed]: 0x3fd6cd,
    [Zone.HomesMixed]: 0x3fd6cd,
    [Zone.ShopsMixed]: 0x3fd6cd,
    [Zone.Office]: 0xb768e6,
  }).map(([zone, hex]) => [zone, new THREE.Color(hex)]),
);
const WHITE = new THREE.Color(0xffffff);
const CLOSING = new THREE.Color(0xf5a524);
const GONE = new THREE.Color(0xe5484d);
const ROAD = new THREE.Color(0xffffff);
const EDGE_M = 0.8;
const ROAD_HALF_M = 2.5;
/** Stripes over ground zoned already: how wide, and how far apart, in metres along the row. */
const STRIPE_M = 2;
const STRIPE_GAP_M = 8;

const material = (opacity: number, onTop = false) =>
  new THREE.MeshBasicMaterial({
    vertexColors: true,
    transparent: true,
    opacity,
    depthWrite: false,
    // In a tall town buildings hide the ground: edges and marks on roofs show through them.
    depthTest: !onTop,
    side: THREE.DoubleSide,
    fog: false,
  });

export class ZonePreviewLayer {
  readonly group = new THREE.Group();
  private readonly ground = mesh(material(0.5), 4, 0.2);
  private readonly stripes = mesh(material(0.9), 5, 0.22);
  private readonly edges = mesh(material(1, true), 7, 0.3);
  private readonly buildings = mesh(material(0.6, true), 8, 0.3);

  constructor() {
    this.group.add(this.ground, this.stripes, this.edges, this.buildings);
    this.group.visible = false;
  }

  set(preview: ZonePreview | null, zone: Zone) {
    this.group.visible = !!preview && preview.outlines.length > 0;
    if (!preview || !this.group.visible) return;
    const color = preview.farm && preview.farm[0] < 0 ? GONE : (ZONE_BRIGHT[zone] ?? WHITE);
    const [ground, stripes, edges, buildings] = [0, 1, 2, 3].map(() => new Triangles());
    const { changes } = preview;
    for (let i = 0; i < changes.length; i += 5) {
      const [x0, y0, x1, y1, old] = changes.subarray(i, i + 5);
      quad(ground, [x0, y0, x1, y0, x1, y1, x0, y1], color);
      if (old === Zone.None || zone === Zone.None) continue;
      const lean = y1 - y0;
      // On a fixed lattice, so rows line up into long diagonals.
      const first = Math.ceil((x0 - y0) / STRIPE_GAP_M) * STRIPE_GAP_M + y0;
      for (let x = first; x + STRIPE_M + lean <= x1 + lean + 0.01; x += STRIPE_GAP_M) {
        const top = Math.min(x + lean, x1);
        quad(
          stripes,
          [x, y0, x + STRIPE_M, y0, Math.min(top + STRIPE_M, x1), y1, top, y1],
          ZONE_BRIGHT[old] ?? WHITE,
        );
      }
    }
    eachRing(preview.outlines, (ring) => outline(edges, ring, color));
    for (let i = 0; i < preview.roads.length; i += 4) {
      const [ax, ay, bx, by] = preview.roads.subarray(i, i + 4);
      edges.segment(ax, ay, bx, by, ROAD_HALF_M, ROAD);
    }
    roofs(buildings, preview.closing, CLOSING);
    roofs(buildings, preview.gone, GONE);
    ground.upload(this.ground);
    stripes.upload(this.stripes);
    edges.upload(this.edges);
    buildings.upload(this.buildings);
    for (const m of [this.ground, this.stripes, this.edges, this.buildings]) m.visible = true;
  }

  /** What undo or redo would do to zoned ground: each run in the colour it would get, red for
   * none, and the buildings that would then empty. */
  setHistory(zones: Float32Array = new Float32Array(), closing: Float32Array = new Float32Array()) {
    this.group.visible = zones.length > 0;
    if (!this.group.visible) return;
    const [ground, buildings] = [new Triangles(), new Triangles()];
    for (let i = 0; i < zones.length; i += 5) {
      const [x0, y0, x1, y1, zone] = zones.subarray(i, i + 5);
      quad(ground, [x0, y0, x1, y0, x1, y1, x0, y1], ZONE_BRIGHT[zone] ?? WHITE);
    }
    roofs(buildings, closing, CLOSING);
    ground.upload(this.ground);
    buildings.upload(this.buildings);
    this.stripes.visible = this.edges.visible = false;
    this.ground.visible = this.buildings.visible = true;
  }
}

/** Two triangles over `[x, y]` × 4. */
export function quad(out: Triangles, p: number[], color: THREE.Color) {
  for (const k of [0, 1, 2, 0, 2, 3]) {
    out.positions.push(p[2 * k], 0, p[2 * k + 1]);
    out.colors.push(color.r, color.g, color.b);
  }
}

/** A patch at roof height over each building, `[height, n, x0, y0, …]`. */
function roofs(out: Triangles, list: Float32Array, color: THREE.Color) {
  for (let i = 0; i < list.length; i += 2 + 2 * list[i + 1]) {
    const from = out.positions.length;
    out.ring(list, i + 2, list[i + 1], color);
    for (let k = from + 1; k < out.positions.length; k += 3) out.positions[k] = list[i];
  }
}

export function eachRing(list: Float32Array, use: (ring: Float32Array) => void) {
  for (let i = 0; i < list.length; ) {
    const end = i + 1 + 2 * list[i];
    use(list.subarray(i + 1, end));
    i = end;
  }
}

export function outline(out: Triangles, ring: Float32Array, color: THREE.Color) {
  const n = ring.length;
  for (let i = 0; i < n; i += 2) {
    const j = (i + 2) % n;
    out.segment(ring[i], ring[i + 1], ring[j], ring[j + 1], EDGE_M, color);
  }
}
