// Where a building site has room round its walls (ADR 0117): none where a neighbour stands or is being built.
import { along, edge, inside, type Pt } from './polygon.ts';

/** Metres along an edge, from and to. */
export type Span = [number, number];

/** Metres out from a wall that scaffolding and the fence need. */
const NEEDS = 1.7;
/** Metres between the places looked at, and the shortest stretch worth anything. */
const STEP = 0.75;
const SHORTEST = 1.5;
/** Metres across a cell of the index. */
const CELL = 64;

/** The stretches of each edge of `ring` with nothing of `others` in front of them. */
export function openSpans(ring: Pt[], others: Pt[][]): Span[][] {
  return ring.map((_, i) => {
    const e = edge(ring, i);
    const n = Math.max(1, Math.ceil(e.L / STEP));
    const taken = (k: number) =>
      [NEEDS, NEEDS / 2, 0.3].some((out) => {
        const at = along(e, ((k + 0.5) * e.L) / n, out);
        return others.some((o) => inside(at, o));
      });
    const spans: Span[] = [];
    let from = -1;
    for (let k = 0; k <= n; k++) {
      const open = k < n && !taken(k);
      if (open && from < 0) from = k;
      if (open || from < 0) continue;
      const span: Span = [(from * e.L) / n, k === n ? e.L : (k * e.L) / n];
      if (span[1] - span[0] >= Math.min(SHORTEST, e.L)) spans.push(span);
      from = -1;
    }
    return spans;
  });
}

/** Whether there is room round the corner where edge `i` ends. */
export function openCorner(ring: Pt[], open: Span[][], i: number): boolean {
  const next = open[(i + 1) % ring.length];
  return open[i].at(-1)?.[1] === edge(ring, i).L && next[0]?.[0] === 0;
}

/** Buildings by where they are, to ask which stand near one. */
export class Neighbours {
  private readonly cells = new Map<string, number[]>();
  private readonly rings = new Map<number, Pt[]>();

  /** Notes only what comes near one of `sites`, as there are far fewer of those. */
  constructor(data: Float32Array, ids: Uint32Array, sites: Iterable<[number, Pt[]]>) {
    const asked = new Set<string>();
    for (const [, ring] of sites) for (const key of cellsOf(ring)) asked.add(key);
    if (!asked.size) return;
    for (let o = 0, i = 0; o < data.length; o += 6 + 2 * data[o + 5], i++) {
      const ring: Pt[] = [];
      for (let k = 0; k < data[o + 5]; k++) ring.push([data[o + 6 + 2 * k], data[o + 7 + 2 * k]]);
      for (const key of cellsOf(ring)) {
        if (!asked.has(key)) continue;
        this.rings.set(ids[i], ring);
        const cell = this.cells.get(key);
        if (cell) cell.push(ids[i]);
        else this.cells.set(key, [ids[i]]);
      }
    }
  }

  of(id: number, ring: Pt[]): Pt[][] {
    const near = new Set(cellsOf(ring).flatMap((key) => this.cells.get(key) ?? []));
    near.delete(id);
    return [...near].map((n) => this.rings.get(n) as Pt[]);
  }
}

function cellsOf(ring: Pt[]): string[] {
  const range = (axis: 0 | 1) => {
    const all = ring.map((p) => p[axis]);
    return [
      Math.floor((Math.min(...all) - NEEDS) / CELL),
      Math.floor((Math.max(...all) + NEEDS) / CELL),
    ];
  };
  const [x0, x1] = range(0);
  const [y0, y1] = range(1);
  const keys: string[] = [];
  for (let x = x0; x <= x1; x++) for (let y = y0; y <= y1; y++) keys.push(`${x},${y}`);
  return keys;
}
