// What each kind of quarter looks like in small, for the build menu (ADR 0108). Sketches, not what the
// sim would lay out: `quarter-pictures.ts` draws them.
import { Zone } from '../protocol.ts';
import { QuarterKind } from '../protocol-quarter.ts';

export type Line = [number, number][];
export interface QuarterPlan {
  /** What most of the ground is for, then patches of another use, as outlines. */
  ground: Zone;
  patches: [Zone, Line][];
  streets: Line[];
  half: number;
  /** Its main street, wider or for people on foot. */
  main?: { line: Line; half: number; walk?: boolean };
  /** A shore along the bottom. */
  water?: Line;
}

/** Points as `x y`, parted by commas, within 22 either side and 15 up and down. */
const at = (points: string): Line =>
  points.split(',').map((p) => {
    const [x, y] = p.trim().split(' ').map(Number);
    return [x, y];
  });

/** A rectangle from one corner to the other. */
const box = (x0: number, y0: number, x1: number, y1: number): Line => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];

/** Part of a circle, from one angle to another in quarter turns. */
const arc = (x: number, y: number, r: number, from: number, to: number): Line =>
  Array.from({ length: 17 }, (_, i) => {
    const turn = ((from + ((to - from) * i) / 16) * Math.PI) / 2;
    return [x + r * Math.cos(turn), y + r * Math.sin(turn)];
  });

export const PLANS: Record<QuarterKind, QuarterPlan> = {
  [QuarterKind.OldTown]: {
    ground: Zone.Townhouse,
    patches: [
      [Zone.Mixed, at('-10 -9, 9 -8, 11 9, -9 8')],
      [Zone.None, at('-4 -4, 5 -3, 4 4, -5 3')],
    ],
    streets: [
      at('-22 -5, -4 -4, 5 -3, 22 -6'),
      at('-22 6, -5 3, 4 4, 22 3'),
      at('-6 15, -5 3, -4 -4, -7 -15'),
      at('7 15, 4 4, 5 -3, 6 -15'),
      at('-14 -5, -13 5, -15 15'),
      at('14 -5, 15 -15'),
      at('13 4, 15 15'),
      at('-5 -10, -22 -11'),
    ],
    half: 0.8,
  },
  [QuarterKind.Neighborhood]: {
    ground: Zone.ResidentialLow,
    patches: [[Zone.CommercialLow, box(-3, -6, 5, 1)]],
    streets: [
      at('-22 -7, -12 -4, 0 -2.5, 12 -4, 22 -7'),
      arc(-8, -3, 9, 0, 2),
      [[14, 6], ...arc(14, 3, 3, 1, 5)],
      at('14 6, 14 15'),
      at('4 -2.5, 6 -9, 3 -15'),
      [[-12, -4], ...arc(-13, -10, 2.6, 1, 5)],
      at('-8 6, -9 15'),
    ],
    half: 0.8,
  },
  [QuarterKind.IndustrialPark]: {
    ground: Zone.IndustrialLow,
    patches: [],
    streets: [at('-22 0, 22 0'), at('-6 -15, -6 15'), at('11 0, 11 15')],
    half: 1.1,
  },
  [QuarterKind.CottageLanes]: {
    ground: Zone.ResidentialLow,
    patches: [],
    streets: [
      at('-22 4, -14 1, -5 2, 4 -2, 13 -1, 22 -5'),
      at('-7 2, -9 8, -6 15'),
      at('6 -2, 4 -8, 8 -15'),
    ],
    half: 0.7,
  },
  [QuarterKind.WindingSuburb]: {
    ground: Zone.ResidentialLow,
    patches: [],
    streets: [
      at('-22 -2, -15 1, -8 1, 0 -2, 8 -3, 15 0, 22 1'),
      arc(0, -2, 10, 0.1, 1.85),
      [[-14, 1], ...arc(-15, 8.5, 2.7, 3, 7)],
      [[14, 0], ...arc(15.5, 8, 2.7, 3, 7)],
      [[-9, 1], ...arc(-10, -8.5, 2.7, 1, 5)],
      [[0, -2], ...arc(1, -9.5, 2.7, 1, 5)],
      [[12, -1.5], ...arc(12.5, -9, 2.7, 1, 5)],
    ],
    half: 0.75,
  },
  [QuarterKind.TownhouseRows]: {
    ground: Zone.Townhouse,
    patches: [[Zone.CommercialLow, box(-3.6, -3.5, 3.6, 3.5)]],
    streets: [
      at('-22 0, 22 0'),
      at('-22 -7.5, 22 -7.5'),
      at('-22 7.5, 22 7.5'),
      at('-11 -15, -11 15'),
      at('0 -15, 0 15'),
      at('11 -15, 11 15'),
    ],
    half: 0.7,
  },
  [QuarterKind.ApartmentQuarter]: {
    ground: Zone.ResidentialHigh,
    patches: [
      [Zone.Mixed, box(-7, -6, 7, 6)],
      [Zone.None, box(8, 1, 22, 15)],
    ],
    streets: [at('-22 0, 22 0'), at('-8 -15, -8 15'), at('8 -15, 8 15')],
    half: 0.9,
  },
  [QuarterKind.ShoppingCenter]: {
    ground: Zone.CommercialLow,
    patches: [[Zone.CommercialHigh, box(-22, -7, 22, 7)]],
    streets: [at('-11 -15, -11 15'), at('0 -15, 0 15'), at('11 -15, 11 15')],
    main: { line: at('-22 0, 22 0'), half: 1.5, walk: true },
    half: 0.8,
  },
  [QuarterKind.StripMall]: {
    ground: Zone.CommercialLow,
    patches: [],
    streets: [at('-22 9, 22 9'), at('-22 -9, 22 -9'), at('6 -9, 6 9')],
    main: { line: at('-22 0, 22 0'), half: 1.9 },
    half: 0.7,
  },
  [QuarterKind.OfficePark]: {
    ground: Zone.Office,
    patches: [[Zone.None, [...arc(2, 0, 9, 2, 4)]]],
    streets: [arc(2, 0, 9, 2, 4), at('-14 15, -11 7, -13 1'), at('14 15, 12 8, 14 1')],
    main: { line: at('-22 3, -14 1, -5 0, 5 0, 14 1, 22 4'), half: 1.4 },
    half: 0.8,
  },
  [QuarterKind.MainStreet]: {
    ground: Zone.ResidentialLow,
    patches: [
      [Zone.Townhouse, box(-22, -8.5, 22, 8.5)],
      [Zone.Mixed, box(-22, -5, 22, 5)],
    ],
    streets: [
      at('-22 8.5, 22 8.5'),
      at('-22 -8.5, 22 -8.5'),
      at('-9 -15, -9 15'),
      at('7 -15, 7 15'),
    ],
    main: { line: at('-22 0, 22 0'), half: 1.7 },
    half: 0.7,
  },
  [QuarterKind.Downtown]: {
    ground: Zone.ResidentialHigh,
    patches: [
      [Zone.Office, box(-14, -10, 14, 10)],
      [Zone.CommercialHigh, box(-8, -5, 8, 5)],
      [Zone.None, box(-4, -4, 4, 4)],
    ],
    streets: [
      at('-13 -15, -13 15'),
      at('-4 -15, -4 15'),
      at('4 -15, 4 15'),
      at('13 -15, 13 15'),
      at('-22 -10, 22 -10'),
      at('-22 -4, 22 -4'),
      at('-22 4, 22 4'),
      at('-22 10, 22 10'),
    ],
    half: 0.75,
  },
  [QuarterKind.Waterfront]: {
    ground: Zone.Townhouse,
    patches: [[Zone.Mixed, at('-22 -8, -10 -6, 4 -7, 22 -4, 22 3, 4 0, -10 1, -22 -1')]],
    streets: [
      at('-22 -8, -10 -6, 4 -7, 22 -4'),
      at('-22 5, -8 6, 6 5, 22 8'),
      at('-11 -6, -12 15'),
      at('1 -7, 1 15'),
      at('12 -5.5, 12 15'),
    ],
    water: at('-22 -15, 22 -15, 22 -4, 4 -7, -10 -6, -22 -8'),
    half: 0.8,
  },
  [QuarterKind.TransitVillage]: {
    ground: Zone.ResidentialLow,
    patches: [
      [Zone.Townhouse, arc(0, 0, 14.4, 0, 4)],
      [Zone.ResidentialHigh, arc(0, 0, 9.5, 0, 4)],
      [Zone.CommercialHigh, arc(0, 0, 4.8, 0, 4)],
    ],
    streets: [
      at('-22 8, -8 7, 8 8, 22 6'),
      at('-22 -8, -8 -7, 8 -8, 22 -6'),
      at('-10 15, -9 0, -10 -15'),
      at('9 15, 10 0, 9 -15'),
    ],
    main: { line: at('-22 1, -8 0, 8 0, 22 -1'), half: 1.5 },
    half: 0.7,
  },
  [QuarterKind.Workshop]: {
    ground: Zone.Townhouse,
    patches: [
      [Zone.IndustrialLow, box(-22, 1, -10, 15)],
      [Zone.IndustrialLow, box(-1, -15, 11, -7)],
      [Zone.IndustrialLow, box(2, 2, 13, 8)],
      [Zone.Mixed, box(-10, -7, 0, 1)],
      [Zone.Mixed, box(13, 8, 22, 15)],
      [Zone.IndustrialLow, box(13, -7, 22, 1)],
    ],
    streets: [
      at('-22 1, 22 1'),
      at('-22 -7, 22 -7'),
      at('-10 1, 22 8'),
      at('-10 -15, -10 15'),
      at('0 -7, 2 15'),
      at('12 -15, 13 15'),
    ],
    half: 0.7,
  },
};
