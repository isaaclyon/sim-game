// How far a point is from the nearest bank (ADR 0080). Banks are the sim's outline, so this is
// exact, whatever shape the rivers and islands make.
import type { Pt } from '../building-kit/polygon.ts';

/** A river's edge as a line, the river on its left. */
export type Bank = Pt[];

/** Side of the squares banks are looked up by, metres. */
const CELL = 64;
/** How far a square's corner is from its middle. */
const HALF = (CELL * Math.SQRT2) / 2;

export class Banks {
  /** Per piece of bank: its ends, then the way out of the river there: along it, at its start
   * and at its end, halfway between it and its neighbour so the side is right at corners. */
  private readonly pieces: number[][] = [];
  private readonly edges: readonly number[];
  private readonly cols: number;
  private readonly rows: number;
  /** Squares with a bank in them: the square's middle and its pieces. */
  private readonly held: { x: number; y: number; pieces: number[] }[] = [];
  /** Per square, every piece that can be nearest to a point in it; found when first asked. */
  private readonly near: (number[] | undefined)[] = [];

  /** Banks inside `edges`, `[x0, y0, x1, y1]`; closed ones end where they start. */
  constructor(banks: Bank[], edges: readonly number[]) {
    this.edges = edges;
    this.cols = Math.max(1, Math.ceil((edges[2] - edges[0]) / CELL));
    this.rows = Math.max(1, Math.ceil((edges[3] - edges[1]) / CELL));
    const held = new Map<number, number[]>();
    for (const bank of banks) {
      const line = bank.filter(
        (p, i) => i === 0 || p[0] !== bank[i - 1][0] || p[1] !== bank[i - 1][1],
      );
      const n = line.length - 1;
      const closed = n > 1 && line[0][0] === line[n][0] && line[0][1] === line[n][1];
      const out = line.slice(1).map((b, i): Pt => {
        const [dx, dy] = [b[0] - line[i][0], b[1] - line[i][1]];
        const l = Math.hypot(dx, dy);
        return [dy / l, -dx / l];
      });
      for (let i = 0; i < n; i++) {
        const before = out[i > 0 ? i - 1 : closed ? n - 1 : 0];
        const after = out[i + 1 < n ? i + 1 : closed ? 0 : n - 1];
        const [a, b, o] = [line[i], line[i + 1], out[i]];
        this.pieces.push([
          ...a,
          ...b,
          ...o,
          o[0] + before[0],
          o[1] + before[1],
          o[0] + after[0],
          o[1] + after[1],
        ]);
        const steps = Math.ceil(Math.hypot(b[0] - a[0], b[1] - a[1]) / (CELL / 2)) + 1;
        for (let k = 0; k <= steps; k++) {
          const cell = this.cell(
            a[0] + ((b[0] - a[0]) * k) / steps,
            a[1] + ((b[1] - a[1]) * k) / steps,
          );
          const list = held.get(cell) ?? [];
          if (!list.length) held.set(cell, list);
          if (list.at(-1) !== this.pieces.length - 1) list.push(this.pieces.length - 1);
        }
      }
    }
    for (const [cell, pieces] of held) this.held.push({ ...this.middle(cell), pieces });
  }

  /** The square `(x, y)` is in, or the nearest one. */
  private cell(x: number, y: number): number {
    const at = (v: number, n: number) => Math.min(Math.max(Math.floor(v / CELL), 0), n - 1);
    return at(y - this.edges[1], this.rows) * this.cols + at(x - this.edges[0], this.cols);
  }

  private middle(cell: number) {
    return {
      x: this.edges[0] + ((cell % this.cols) + 0.5) * CELL,
      y: this.edges[1] + (Math.floor(cell / this.cols) + 0.5) * CELL,
    };
  }

  private nearest(cell: number): number[] {
    let found = this.near[cell];
    if (!found) {
      const { x, y } = this.middle(cell);
      const away = this.held.map((h) => Math.hypot(h.x - x, h.y - y));
      const reach = away.reduce((a, b) => Math.min(a, b), Infinity) + 4 * HALF;
      // A long straight piece is in several squares.
      found = [...new Set(this.held.flatMap((h, i) => (away[i] <= reach ? h.pieces : [])))];
      this.near[cell] = found;
    }
    return found;
  }

  /** Metres from the nearest bank, negative in the river; a little too much off the map. */
  distance(x: number, y: number): number {
    let best = Infinity;
    let side = 1;
    for (const i of this.nearest(this.cell(x, y))) {
      const p = this.pieces[i];
      const [dx, dy] = [p[2] - p[0], p[3] - p[1]];
      const along = ((x - p[0]) * dx + (y - p[1]) * dy) / (dx * dx + dy * dy);
      const t = Math.max(0, Math.min(along, 1));
      const [ox, oy] = [x - p[0] - dx * t, y - p[1] - dy * t];
      const d = ox * ox + oy * oy;
      if (d >= best) continue;
      best = d;
      const k = t === 0 ? 6 : t === 1 ? 8 : 4;
      side = ox * p[k] + oy * p[k + 1];
    }
    return side < 0 ? -Math.sqrt(best) : Math.sqrt(best);
  }
}
