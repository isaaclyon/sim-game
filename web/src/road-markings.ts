// Lane paint by road class, display only. The paint says which class a road is:
// - main road (lane centres at ±1.5 and ±4.5 m, ADR 0064): double solid yellow centre line, a
//   dashed white line between the two lanes of each direction, solid white edge lines;
// - road with bus lanes: a main road with the kerb lanes red-brown behind solid white lines;
// - street, tree-lined or not: one dashed yellow centre line;
// - one-way street: a dashed white line between its two lanes, and arrows (`road-arrows.ts`);
// - pedestrian street: bands of pale stone across it and along its edges;
// - street with bike lanes: that, and a green lane with a white line along each side;
// - a design of the player's: its strips and the lines between them (`road-designs.ts`);
// - alley: no paint.
// Where three or more roads meet, each line stops where the kerb beside it opens, or at the stop
// line of a lit junction, and runs on past what it does not touch; `road-crossings.ts` paints the
// crossing itself. Where two meet at a bend, lines meet inside it and run round the outside.
import * as THREE from 'three';
import { baysOf, standing } from './bay-places.ts';
import { MARKINGS } from './palette.ts';
import { StripKind } from './protocol-designs.ts';
import { eachArrow, isOneWay, PAINTED } from './road-arrows.ts';
import { paintArrows, paintBay } from './road-bays.ts';
import { paintCrossings } from './road-crossings.ts';
import { divides, lookOf, paintLines } from './road-designs.ts';
import { LINE, traceRoads } from './road-lines.ts';
import { paintTapers } from './road-tapers.ts';
import { isMain } from './road-widths.ts';

const EDGE_LINE = 0.2;
const DOUBLE_GAP = 0.2;
/** Between the two lanes of one direction of a main road. */
const DIVIDER = 3;
/** Just inside a main road's asphalt, which ends 6 m out. */
const EDGE = 5.8;
// `RoadClass` values, inlined so this module loads in Node tests without a bundler.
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

/** What the strips of a design are painted, by `StripKind`; lanes for cars stay bare. */
const FILLS: (THREE.Color | undefined)[] = [];
FILLS[StripKind.Bus] = BUS;
FILLS[StripKind.Bike] = BIKE;
FILLS[StripKind.Trees] = new THREE.Color(MARKINGS.bed);
FILLS[StripKind.Median] = FILLS[StripKind.Barrier] = new THREE.Color(MARKINGS.island);

/** Paint quads from `[ax, ay, bx, by, class]` per segment, with vertex colours. */
export function buildRoadMarkings(
  segments: Float32Array,
  sites?: Float32Array,
): THREE.BufferGeometry {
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

  traceRoads(
    segments,
    quad,
    (pen) => {
      const { cls, segment, start, chain, strip, solid, dashes } = pen;
      if (cls === PEDESTRIAN) {
        for (const o of [-BAND_EDGE, BAND_EDGE]) solid(o, BAND, PAVING);
        // From the band the last piece of a curve may have left unfinished.
        for (let k = Math.ceil((start - BAND) / BAND_PERIOD); k * BAND_PERIOD < chain; k++) {
          const s0 = k * BAND_PERIOD - start;
          strip(s0, s0 + BAND, 0, 2 * BAND_EDGE, PAVING);
        }
        return;
      }
      const design = lookOf(cls);
      if (design) {
        for (const s of design.strips) {
          const color = FILLS[s.kind];
          const slack = divides(s.kind) ? 0 : 0.1;
          const bays = baysOf(segments, segment, design, s);
          if (color)
            solid(
              (s.left + s.right) / 2,
              s.left - s.right - 2 * slack,
              color,
              slack === 0,
              standing(bays),
            );
          for (const b of bays) paintBay(pen, design, s, b, quad);
        }
        paintArrows(pen, design, quad);
        for (const { at, look, centre, beside, bay } of paintLines(design)) {
          const within = bay && standing(baysOf(segments, segment, design, bay));
          const color = centre ? CENTRE : EDGE_PAINT;
          if (look === 'dashed') dashes(at, color);
          else
            for (const o of look === 'double' ? [-DOUBLE_GAP, DOUBLE_GAP] : [0])
              solid(at + o, LINE, color, beside, within);
        }
        return;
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
      if (cls === BUS_LANES) return;
      for (const o of isMain(cls) ? [-DIVIDER, DIVIDER] : [0]) {
        const color = isMain(cls) || isOneWay(cls) ? EDGE_PAINT : CENTRE;
        dashes(o, color);
      }
    },
    sites,
  );

  paintCrossings(segments, quad);
  paintTapers(segments, quad);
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
