// Laying out a quarter (ADR 0108): the player outlines land and picks a kind of place; the sim plans
// its streets and zoning.

/** What kind of place, by the sim's `QuarterKind` codes. */
export const QuarterKind = {
  OldTown: 0,
  Neighborhood: 1,
  IndustrialPark: 2,
  CottageLanes: 3,
  WindingSuburb: 4,
  TownhouseRows: 5,
  ApartmentQuarter: 6,
  ShoppingCenter: 7,
  StripMall: 8,
  OfficePark: 9,
  MainStreet: 10,
  Downtown: 11,
  Waterfront: 12,
  TransitVillage: 13,
  Workshop: 14,
} as const;
export type QuarterKind = (typeof QuarterKind)[keyof typeof QuarterKind];

/** Why there is no plan, by the sim's `QuarterRefusal` codes. */
export const QuarterRefusal = {
  None: 0,
  Outline: 1,
  Small: 2,
  Large: 3,
  Era: 4,
  Room: 5,
  Shore: 6,
  /** For growth areas only (ADR 0119): no street leads there, or it meets another, or there are too many. */
  Apart: 7,
  Taken: 8,
} as const;
export type QuarterRefusal = (typeof QuarterRefusal)[keyof typeof QuarterRefusal];

/** `outline` is `[x0, y0, …]`, a point per corner; another `seed` is another version of the plan. */
type Asked = { kind: QuarterKind; outline: number[]; seed: number; revision: number };

export type QuarterCommand =
  /** Answered with `quarterPreview`; changes nothing. */
  | ({ type: 'previewQuarter' } & Asked)
  /** Builds that plan, all or nothing, if it still costs `cost`, what the page shows. Answered with
   * `quarterBuilt`, or, when nothing was built, with a fresh `quarterPreview`. */
  | ({ type: 'layOut'; cost: number } & Asked)
  /** Marks the land as a growth area instead, for developers to build that plan a block at a time (ADR
   * 0119). Answered as `layOut`. */
  | ({ type: 'growArea' } & Asked);

export interface QuarterPreview {
  type: 'quarterPreview';
  revision: number;
  refusal: QuarterRefusal;
  cost: number;
  affordable: boolean;
  /** Why it cannot be a growth area; 0 = it can. */
  growth: QuarterRefusal;
  /** Metres of new street. */
  length: number;
  /** `[class, n, x0, y0, …]` per new road. */
  roads: Float32Array;
  /** `[x0, y0, x1, y1, zone]` per run of cells that would be zoned. */
  zones: Float32Array;
  /** It answers a `layOut` or `growArea` that built nothing, as the town had changed under the plan. */
  retry: boolean;
}

export type QuarterMessage = QuarterPreview | { type: 'quarterBuilt'; revision: number };
