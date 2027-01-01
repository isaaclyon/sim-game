// Where decorative scenery must give way: near roads, on zoned land and inside lots.
import { type Pt, rayCrosses } from '../building-kit/polygon.ts';
import { Zone } from '../protocol.ts';
import { roadHalfWidth, roadKerb } from '../road-widths.ts';

const BUCKET = 48;
/** Roads are indexed this far past their edges, the widest margin callers ask about. */
const REACH = 12;
/** Ground a culvert's wall keeps between it and the pavement, metres. */
const VERGE = 0.6;
/** One number per bucket; distinct while bucket coordinates stay within ±2^19 (25,000 km). */
const key = (x: number, y: number) => x * 0x100000 + y;

export class Clearance {
  private readonly roads = new Map<number, number[]>();
  // Both scenery layers read the same immutable snapshots and spatial index.
  private readonly parkRings: Pt[][] = [];
  private readonly parkBuckets = new Map<number, number[]>();
  private parks: Float32Array = new Float32Array();
  setParks(data: Float32Array) {
    this.parks = data;
    this.parkBuckets.clear();
    this.parkRings.length = 0;
    for (let i = 0; i < data.length; i += 6) {
      const cx = data[i + 1],
        cy = data[i + 2],
        r = Math.SQRT2 * (data[i + 3] + 1);
      const half = data[i + 3] + 0.1,
        fx = data[i + 4] * half,
        fy = data[i + 5] * half;
      this.parkRings.push(
        [
          [-1, -1],
          [1, -1],
          [1, 1],
          [-1, 1],
        ].map(([a, b]) => [cx + a * fx - b * fy, cy + a * fy + b * fx]),
      );
      for (let x = Math.floor((cx - r) / BUCKET); x <= Math.floor((cx + r) / BUCKET); x++)
        for (let y = Math.floor((cy - r) / BUCKET); y <= Math.floor((cy + r) / BUCKET); y++) {
          const k = key(x, y),
            bucket = this.parkBuckets.get(k);
          if (bucket) bucket.push(i);
          else this.parkBuckets.set(k, [i]);
        }
    }
    this.version++;
    this.obstaclesVersion++;
  }

  /** Nearby public spaces, padded slightly so a fence never touches their edging. */
  parksNear(lot: Pt[]): Pt[][] {
    const rings: Pt[][] = [];
    if (!this.parkRings.length) return rings;
    let x0 = Infinity,
      y0 = Infinity,
      x1 = -Infinity,
      y1 = -Infinity;
    for (const [x, y] of lot) {
      x0 = Math.min(x0, x);
      y0 = Math.min(y0, y);
      x1 = Math.max(x1, x);
      y1 = Math.max(y1, y);
    }
    for (let x = Math.floor(x0 / BUCKET); x <= Math.floor(x1 / BUCKET); x++)
      for (let y = Math.floor(y0 / BUCKET); y <= Math.floor(y1 / BUCKET); y++) {
        const group = this.parkBuckets.get(key(x, y));
        if (group)
          for (const i of group) {
            const ring = this.parkRings[i / 6];
            if (!rings.includes(ring)) rings.push(ring);
          }
      }
    return rings;
  }
  private obstaclesVersion = 0;
  private version = 0;
  private roadData: Float32Array = new Float32Array();
  private rail: Float32Array = new Float32Array();
  /** Roads and railway in one, as `roads` indexes them. */
  private paving: Float32Array = new Float32Array();
  private lotData: Float32Array = new Float32Array();
  private zones: Uint8Array | null = null;
  private layout: [number, number, number, number, number] = [0, 0, 1, 0, 0];
  private readonly lots = new Map<number, number[]>();

  get segments() {
    return this.roadData;
  }
  get rings() {
    return this.lotData;
  }
  get revision() {
    return this.version;
  }
  get obstacleRevision() {
    return this.obstaclesVersion;
  }

  /** `[ax, ay, bx, by, class]` per rendered road segment. */
  setRoads(segments: Float32Array) {
    this.roadData = segments;
    this.index();
  }

  /** What keeps scenery off as roads do without being any: the railway (ADR 0118). */
  setRail(segments: Float32Array) {
    this.rail = segments;
    this.index();
  }

  private index() {
    const segments = new Float32Array(this.roadData.length + this.rail.length);
    segments.set(this.roadData);
    segments.set(this.rail, this.roadData.length);
    this.paving = segments;
    this.obstaclesVersion++;
    this.version++;
    this.roads.clear();
    for (let i = 0; i < segments.length; i += 5) {
      const [ax, ay, bx, by] = segments.subarray(i, i + 4);
      const pad = roadHalfWidth(segments[i + 4]) + REACH;
      const [x0, x1] = [Math.min(ax, bx) - pad, Math.max(ax, bx) + pad];
      const [y0, y1] = [Math.min(ay, by) - pad, Math.max(ay, by) + pad];
      for (let x = Math.floor(x0 / BUCKET); x <= Math.floor(x1 / BUCKET); x++)
        for (let y = Math.floor(y0 / BUCKET); y <= Math.floor(y1 / BUCKET); y++) {
          const list = this.roads.get(key(x, y));
          if (list) list.push(i);
          else this.roads.set(key(x, y), [i]);
        }
    }
  }

  setZones(cells: Uint8Array, layout: [number, number, number, number, number]) {
    this.version++;
    this.zones = cells;
    this.layout = layout;
  }

  /** `[n, x0, y0, …]` per lot. */
  setLots(rings: Float32Array) {
    this.lotData = rings;
    this.version++;
    this.lots.clear();
    for (let i = 0; i < rings.length; i += 1 + 2 * rings[i]) {
      const end = i + 1 + 2 * rings[i];
      let x0 = Infinity,
        x1 = -Infinity,
        y0 = Infinity,
        y1 = -Infinity;
      for (let k = i + 1; k < end; k += 2) {
        const x = Math.floor(rings[k] / BUCKET);
        const y = Math.floor(rings[k + 1] / BUCKET);
        x0 = Math.min(x0, x);
        x1 = Math.max(x1, x);
        y0 = Math.min(y0, y);
        y1 = Math.max(y1, y);
      }
      for (let x = x0; x <= x1; x++)
        for (let y = y0; y <= y1; y++) {
          const list = this.lots.get(key(x, y));
          if (list) list.push(i);
          else this.lots.set(key(x, y), [i]);
        }
    }
  }

  /** Metres from `(x, y)` to the nearest asphalt edge, exact up to `REACH`; else Infinity. */
  roadGap(x: number, y: number): number {
    const list = this.roads.get(key(Math.floor(x / BUCKET), Math.floor(y / BUCKET)));
    let best = Infinity;
    for (const i of list ?? []) best = Math.min(best, this.gap(i, x, y));
    return best;
  }

  /**
   * Whether one road comes within `margin` of both `p` and `q`, and so of every point between
   * them: the ground that close to one straight segment is convex.
   */
  holds(p: Pt, q: Pt, margin: number): boolean {
    const list = this.roads.get(key(Math.floor(p[0] / BUCKET), Math.floor(p[1] / BUCKET)));
    return !!list?.some(
      (i) => this.gap(i, p[0], p[1]) < margin && this.gap(i, q[0], q[1]) < margin,
    );
  }

  /**
   * `roadGap` for many points in the box `[x0, y0, x1, y1]`, from the roads that come within
   * `margin` of it, found once. Equal to `roadGap` wherever either is below `margin`; null
   * when no road comes that close.
   */
  gapsNear(box: number[], margin: number): ((x: number, y: number) => number) | null {
    const s = this.paving;
    const near = new Set<number>();
    const add = (list: number[]) => {
      for (const i of list) {
        // A millimetre more than rounding could need.
        const pad = roadHalfWidth(s[i + 4]) + margin + 1e-3;
        if (
          Math.max(s[i], s[i + 2]) + pad >= box[0] &&
          Math.min(s[i], s[i + 2]) - pad <= box[2] &&
          Math.max(s[i + 1], s[i + 3]) + pad >= box[1] &&
          Math.min(s[i + 1], s[i + 3]) - pad <= box[3]
        )
          near.add(i);
      }
    };
    const [x0, y0, x1, y1] = box.map((v) => Math.floor(v / BUCKET));
    const [cols, rows] = [x1 - x0 + 1, y1 - y0 + 1];
    // A box over more buckets than there are, endless or NaN included, tries every road:
    // stepping through it could take forever. Counted steps end even where x + 1 === x.
    if (cols * rows <= this.roads.size) {
      for (let i = 0; i < cols; i++)
        for (let j = 0; j < rows; j++) add(this.roads.get(key(x0 + i, y0 + j)) ?? []);
    } else for (const list of this.roads.values()) add(list);
    if (near.size === 0) return null;
    const list = [...near];
    return (x, y) => {
      let best = Infinity;
      for (const i of list) best = Math.min(best, this.gap(i, x, y));
      return best;
    };
  }

  /** Metres from `(x, y)` to the asphalt of the segment at `i`. */
  private gap(i: number, x: number, y: number): number {
    const s = this.paving;
    const [ax, ay, bx, by] = [s[i], s[i + 1], s[i + 2], s[i + 3]];
    const [dx, dy] = [bx - ax, by - ay];
    const t = Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy || 1)));
    return Math.hypot(x - ax - dx * t, y - ay - dy * t) - roadHalfWidth(s[i + 4]);
  }

  /** Whether this is under a road or the pavement beside it. */
  paved(x: number, y: number): boolean {
    const list = this.roads.get(key(Math.floor(x / BUCKET), Math.floor(y / BUCKET)));
    const s = this.paving;
    return !!list?.some(
      (i) => this.gap(i, x, y) < roadKerb(s[i + 4]) - roadHalfWidth(s[i + 4]) + VERGE,
    );
  }

  private zoneAt(x: number, y: number): number {
    const [x0, y0, size, cols, rows] = this.layout;
    const [c, r] = [Math.floor((x - x0) / size), Math.floor((y - y0) / size)];
    if (!this.zones || c < 0 || r < 0 || c >= cols || r >= rows) return 0;
    return this.zones[r * cols + c];
  }

  zoned(x: number, y: number): boolean {
    return this.zoneAt(x, y) !== 0;
  }

  /** Anything zoned but industry. */
  residentialOrCommercial(x: number, y: number): boolean {
    const zone = this.zoneAt(x, y);
    return (zone >= 1 && zone <= 4) || (zone >= 9 && zone !== Zone.Industry);
  }

  /** Offset in `rings` of the lot containing this point, or -1. Test the packed
   * outlines in place: a whole district can hold hundreds of thousands of corners. */
  lotAt(x: number, y: number): number {
    const list = this.lots.get(key(Math.floor(x / BUCKET), Math.floor(y / BUCKET)));
    if (!list) return -1;
    const data = this.rings;
    const point: Pt = [x, y];
    const a: Pt = [0, 0],
      b: Pt = [0, 0];
    for (const i of list) {
      const end = i + 1 + 2 * data[i];
      a[0] = data[end - 2];
      a[1] = data[end - 1];
      let inside = false;
      for (let k = i + 1; k < end; k += 2) {
        b[0] = data[k];
        b[1] = data[k + 1];
        if (rayCrosses(point, a, b)) inside = !inside;
        a[0] = b[0];
        a[1] = b[1];
      }
      if (inside) return i;
    }
    return -1;
  }

  inLot(x: number, y: number): boolean {
    const p = this.parks;
    const nearby = this.parkBuckets.get(key(Math.floor(x / BUCKET), Math.floor(y / BUCKET)));
    if (nearby)
      for (const i of nearby) {
        const dx = x - p[i + 1],
          dy = y - p[i + 2],
          fx = p[i + 4],
          fy = p[i + 5];
        if (Math.max(Math.abs(dx * fx + dy * fy), Math.abs(dx * fy - dy * fx)) < p[i + 3] + 1)
          return true;
      }
    return this.lotAt(x, y) >= 0;
  }

  /** True where wild scenery (woods, fields, meadow trees) may not stand. */
  blocked(x: number, y: number, margin: number): boolean {
    return this.roadGap(x, y) < margin || this.zoned(x, y) || this.inLot(x, y);
  }
}
