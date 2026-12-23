// The path of a zoning drag (ADR 0083). The preview and the release send this same path, so
// what is highlighted is what gets zoned.

/** Metres the cursor moves before the path gets another point. */
const STEP = 2;
/** A point is dropped when the path without it passes this close, in metres. */
const SLACK = 1;
/** Points dropped in a row at most, so each new point stays cheap to check. */
const MOST_DROPPED = 200;
/** Far past any real drag: at least 16 km of scribbling, and endless on a straight line. */
export const MOST_POINTS = 8000;

type Pt = readonly [number, number];

function away(p: Pt, a: Pt, b: Pt) {
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
  const t = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy || 1);
  const s = Math.max(0, Math.min(1, t));
  return Math.hypot(p[0] - a[0] - dx * s, p[1] - a[1] - dy * s);
}

export class ZonePath {
  /** No more points fit; the drag picks up nothing further. */
  full = false;
  private readonly points: Pt[];
  /** Points left out between the last two kept. */
  private dropped: Pt[] = [];

  constructor(x: number, y: number) {
    this.points = [[x, y]];
  }

  get length() {
    return this.points.length;
  }

  /** `[x, y, …]` */
  flat(): number[] {
    return this.points.flat();
  }

  /** Goes on to a point. `corner`: only the start and this one count, as for a rectangle. */
  extend(x: number, y: number, corner: boolean) {
    const { points } = this;
    const to: Pt = [x, y];
    const last = points[points.length - 1];
    if (corner) {
      points.length = 1;
      this.dropped = [];
      this.full = false;
      points.push(to);
      return;
    }
    if (this.full || Math.hypot(x - last[0], y - last[1]) < STEP) return;
    const from = points[points.length - 2];
    const between = [...this.dropped, last];
    if (
      from &&
      between.length <= MOST_DROPPED &&
      between.every((p) => away(p, from, to) <= SLACK)
    ) {
      this.dropped = between;
      points[points.length - 1] = to;
      return;
    }
    if (points.length >= MOST_POINTS) {
      this.full = true;
      return;
    }
    this.dropped = [];
    points.push(to);
  }
}
