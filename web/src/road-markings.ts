// Lane paint by road class, display only. The paint says which class a road is:
// - main road (lane centres at ±1.5 and ±4.5 m, ADR 0064): double solid yellow centre line, a
//   dashed white line between the two lanes of each direction, solid white edge lines;
// - road with bus lanes: a main road with the kerb lanes red-brown behind solid white lines;
// - street, tree-lined or not: one dashed yellow centre line;
// - one-way street: a dashed white line between its two lanes, and arrows (`road-arrows.ts`);
// - pedestrian street: bands of pale stone across it and along its edges;
// - street with bike lanes: that, and a green lane with a white line along each side;
// - alley: no paint.
// Where three or more roads meet, each line stops where the kerb beside it opens, or at the stop
// line of a lit junction, and runs on past what it does not touch; `road-crossings.ts` paints the
// crossing itself. Where two meet at a bend, lines meet inside it and run round the outside.
import * as THREE from 'three';
import { MARKINGS } from './palette.ts';
import { eachArrow, isOneWay, PAINTED } from './road-arrows.ts';
import { endKey, MITRE_MAX, type RoadEnd, roadEnds, turn } from './road-bends.ts';
import { paintCrossings, trim } from './road-crossings.ts';
import { type Arm, type Junction, junctions, type Piece } from './road-junctions.ts';
import { isMain } from './road-widths.ts';

const LINE = 0.15;
const EDGE_LINE = 0.2;
const DOUBLE_GAP = 0.2;
/** Between the two lanes of one direction of a main road. */
const DIVIDER = 3;
/** Just inside a main road's asphalt, which ends 6 m out. */
const EDGE = 5.8;
const DASH = 3;
const DASH_PERIOD = 9;
/** A dash cut shorter than this at a junction is left out. */
const SHORTEST_DASH = 1.2;
/** Radians per piece of a line round a corner. */
const CORNER_STEP = Math.PI / 24;
// `RoadClass` values, inlined so this module loads in Node tests without a bundler.
const ALLEY = 2;
const PEDESTRIAN = 6;
const BIKE_LANES = 7;
const BUS_LANES = 8;
/** A bike lane's surface, metres from the centreline, and the line that parts it from cars. */
const BIKE_LANE = { centre: 3.4, width: 1.2 };
const BIKE_EDGE = 2.75;
/** The same for a bus lane: from the line between the lanes to the edge line. */
const BUS_LANE = { centre: 4.35, width: 2.7 };
/** Pale stone in a pedestrian street: a band across it every so often, and one along each side. */
const BAND = 0.35;
const BAND_PERIOD = 6;
const BAND_EDGE = 3.6;

const CENTRE = new THREE.Color(MARKINGS.centre);
const EDGE_PAINT = new THREE.Color(MARKINGS.edge);
const BIKE = new THREE.Color(MARKINGS.bike);
const BUS = new THREE.Color(MARKINGS.bus);
const PAVING = new THREE.Color(MARKINGS.paving);

/** Paint quads from `[ax, ay, bx, by, class]` per segment, with vertex colours. */
export function buildRoadMarkings(segments: Float32Array): THREE.BufferGeometry {
  const positions: number[] = [];
  const indices: number[] = [];
  const rgb: number[] = [];

  const quad = (corners: number[][], color: THREE.Color) => {
    // Counterclockwise from above, like the road ribbons: front faces point up.
    const j = positions.length / 3;
    for (const [x, z] of corners) positions.push(x, 0, z);
    indices.push(j, j + 1, j + 2, j + 2, j + 1, j + 3);
    for (let v = 0; v < 4; v++) rgb.push(color.r, color.g, color.b);
  };

  const ends = roadEnds(segments);
  /** The junctions near each segment, by index: toward its start and toward its end. */
  const near: ([Junction, Arm, Piece] | undefined)[][] = [[], []];
  // Two roads of different classes meeting are one road going on: its lines do not stop.
  for (const j of junctions(segments))
    if (j.arms.length > 2)
      for (const a of j.arms)
        for (const p of a.pieces) near[p.outward ? 0 : 1][p.segment] = [j, a, p];
  /** Where a line `o` metres to the left ends, past a point where the road turns by `angle`:
   * short of it inside the bend, so it meets the next road's line, and on to the meeting point
   * outside a gentle one. Outside a corner it stops level with the point and `corner` goes on. */
  const past = (angle: number, o: number) => {
    const by = -o * Math.tan(angle / 2);
    return by > 0 && Math.abs(angle) > MITRE_MAX ? 0 : by;
  };
  /** Carries a solid line round the outside of a corner, driving in along `(ux, uz)`. */
  const corner = (
    [x, z, ux, uz, angle]: number[],
    offset: number,
    width: number,
    color: THREE.Color,
  ) => {
    const steps = Math.ceil(Math.abs(angle) / CORNER_STEP);
    const at = (step: number, o: number) => {
      const a = (angle * step) / steps;
      const [c, s] = [Math.cos(a), Math.sin(a)];
      return [x - (uz * c + ux * s) * o, z + (ux * c - uz * s) * o];
    };
    const [lo, hi] = [offset - width / 2, offset + width / 2];
    for (let k = 0; k < steps; k++)
      quad([at(k, hi), at(k + 1, hi), at(k, lo), at(k + 1, lo)], color);
  };

  let chain = 0;
  let last: number[] = [];
  for (let i = 0; i < segments.length; i += 5) {
    const [ax, az, bx, bz, cls] = segments.subarray(i, i + 5);
    const length = Math.hypot(bx - ax, bz - az);
    // Curves arrive as consecutive samples; carry the dash rhythm across them.
    const continues = last[0] === ax && last[1] === az && last[2] === cls;
    const start = continues ? chain : 0;
    chain = start + length;
    last = [bx, bz, cls];
    if (length === 0 || cls === ALLEY) continue;
    const ux = (bx - ax) / length;
    const uz = (bz - az) / length;
    const atA = ends.get(endKey(ax, az)) ?? [];
    const atB = ends.get(endKey(bx, bz)) ?? [];
    const segment = i / 5;
    const [nearA, nearB] = [near[0][segment], near[1][segment]];
    /** Where lines stop for the junctions either way, before or past this segment included. */
    const opens = (o: number) => (nearA ? trim(nearA[0], nearA[1], o) - nearA[2].start : -Infinity);
    const shuts = (o: number) =>
      nearB ? length + nearB[2].start - trim(nearB[0], nearB[1], -o) : Infinity;
    const other = (at: RoadEnd[]) =>
      at.length === 2 ? at.find((e) => e.segment !== segment) : undefined;
    const [before, after] = [other(atA), other(atB)];
    // Turns as driven from a to b.
    const turnA = before ? turn(-before.x, -before.z, ux, uz) : 0;
    const turnB = after ? turn(ux, uz, after.x, after.z) : 0;
    const from = (o: number) => Math.max(opens(o), -past(turnA, o));
    const to = (o: number) => Math.min(shuts(o), length + past(turnB, o));

    /** A strip from `s0` to `s1` metres along the segment, centred `offset` metres to its left,
     * kept between the ends of its line. */
    const strip = (s0: number, s1: number, offset: number, width: number, color: THREE.Color) => {
      if (Math.min(s1, to(offset)) <= Math.max(s0, from(offset))) return;
      const at = (s: number, o: number) => {
        const t = Math.min(Math.max(s, from(o)), to(o));
        return [ax + ux * t - uz * o, az + uz * t + ux * o];
      };
      const [lo, hi] = [offset - width / 2, offset + width / 2];
      quad([at(s0, hi), at(s1, hi), at(s0, lo), at(s1, lo)], color);
    };
    const solid = (offset: number, width: number, color: THREE.Color) => {
      strip(-Infinity, Infinity, offset, width, color);
      // The first of the two segments paints the corner they share.
      const outside = (angle: number, o: number) => Math.abs(angle) > MITRE_MAX && angle * o < 0;
      if (after && after.segment > segment && after.cls === cls && outside(turnB, offset))
        corner([bx, bz, ux, uz, turnB], offset, width, color);
      if (before && before.segment > segment && before.cls === cls && outside(turnA, offset))
        corner([ax, az, -before.x, -before.z, turnA], offset, width, color);
    };

    if (cls === PEDESTRIAN) {
      for (const o of [-BAND_EDGE, BAND_EDGE]) solid(o, BAND, PAVING);
      // From the band the last piece of a curve may have left unfinished.
      for (let k = Math.ceil((start - BAND) / BAND_PERIOD); k * BAND_PERIOD < chain; k++) {
        const s0 = k * BAND_PERIOD - start;
        strip(s0, s0 + BAND, 0, 2 * BAND_EDGE, PAVING);
      }
      continue;
    }
    if (cls === BUS_LANES)
      for (const s of [-1, 1]) {
        solid(s * BUS_LANE.centre, BUS_LANE.width, BUS);
        solid(s * DIVIDER, LINE, EDGE_PAINT);
      }
    if (isMain(cls)) {
      for (const o of [-DOUBLE_GAP, DOUBLE_GAP]) solid(o, LINE, CENTRE);
      for (const o of [-EDGE, EDGE]) solid(o, EDGE_LINE, EDGE_PAINT);
    }
    if (cls === BIKE_LANES)
      for (const s of [-1, 1]) {
        solid(s * BIKE_LANE.centre, BIKE_LANE.width, BIKE);
        solid(s * BIKE_EDGE, LINE, EDGE_PAINT);
      }
    if (cls === BUS_LANES) continue;
    for (const o of isMain(cls) ? [-DIVIDER, DIVIDER] : [0]) {
      const color = isMain(cls) || isOneWay(cls) ? EDGE_PAINT : CENTRE;
      const [opened, shut] = [opens(o), shuts(o)];
      const first = Math.floor((start + from(o)) / DASH_PERIOD);
      for (let k = first; k * DASH_PERIOD < start + to(o); k++) {
        const s0 = k * DASH_PERIOD - start;
        if (Math.min(s0 + DASH, shut) - Math.max(s0, opened) < SHORTEST_DASH) continue;
        strip(s0, s0 + DASH, o, LINE, color);
      }
    }
  }

  paintCrossings(segments, quad);
  eachArrow(segments, PAINTED, (corners) => {
    const j = positions.length / 3;
    for (const [x, z] of corners) {
      positions.push(x, 0, z);
      rgb.push(EDGE_PAINT.r, EDGE_PAINT.g, EDGE_PAINT.b);
    }
    indices.push(j, j + 1, j + 2);
  });

  const geometry = new THREE.BufferGeometry();
  geometry.setIndex(indices);
  geometry.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  geometry.setAttribute('color', new THREE.Float32BufferAttribute(rgb, 3));
  return geometry;
}
