// Data overlays (ADR 0057, 0055): the traffic, services and schools views' worker messages. Re-exported from
// `protocol.ts`.

/** Floats per rendered segment in `traffic.segments`. */
export const TRAFFIC_STRIDE = 7;
/** Floats per rendered segment in `sidewalks.segments`. */
export const SIDEWALK_STRIDE = 8;

/** Bits of a building's `gaps` in `services.lots`. */
export const Gap = {
  /** No power (ADR 0041). */
  Power: 1,
  /** A dense building with no water (ADR 0052). */
  Water: 2,
  /** No fire station reaches it, while fires can start (ADR 0053). */
  Fire: 4,
} as const;

/** Floats per school in `schoolView.schools`. */
export const SCHOOL_VIEW_STRIDE = 9;
/** Floats per segment in `schoolView.roads`. */
export const SCHOOL_ROAD_STRIDE = 5;
/** Bits of `areas` in `schoolView`: which kinds of school reach the place. */
export const SchoolArea = { Primary: 1, High: 2 } as const;

/** Worker messages for the data overlays, part of `FromWorker`. */
export type OverlayMessage =
  /**
   * `segments` is `[ax, ay, bx, by, class, road, jam]` per rendered segment of each road with
   * a car on it (`TRAFFIC_STRIDE`): class a `RoadClass`, road its stable ID, jam 0 (flowing at
   * the limit) to 1 (lanes full of stopped cars). Empty roads are absent. Sent at most once a
   * real second while running; start, edits and pause send at once.
   */
  | { type: 'traffic'; segments: Float32Array }
  /**
   * Busy sidewalks (ADR 0096): `segments` is `[ax, ay, bx, by, class, road, left, right]` per
   * rendered segment of each road with people on its sidewalks (`SIDEWALK_STRIDE`): how much
   * slower they walk for the crowd on its left and its right, 0 = not at all, 1 = the slowest,
   * -1 = nobody there. Sent with `traffic`.
   */
  | { type: 'sidewalks'; segments: Float32Array }
  /**
   * `lots` is `[gaps, n, x0, y0, …]` per standing building: its `Gap` bits, then its lot's
   * outline point count and points. Sent whole when power, water, fire, lots, buildings or
   * whether fire cover counts change; growth is coalesced like `buildings`.
   */
  | { type: 'services'; lots: Float32Array }
  /**
   * The tax map (ADR 0060). `lots` is `[level, n, x0, y0, …]` per standing building: how much
   * each adult living there, or each filled job, pays between the least (0) and the most (1)
   * a home or job can, -1 = nobody pays; then its lot's outline. Sent whole when it changes,
   * at most once a real second while running; start, edits and pause send at once.
   */
  | { type: 'taxes'; lots: Float32Array }
  /**
   * What homes each place carries (ADR 0109). `lots` is `[level, n, x0, y0, …]` per lot zoned
   * `Homes`: 0 = houses, 1 = two to four homes in one, 2 = townhouses and walk-ups, 3 =
   * apartments; then its outline. Sent like `taxes`.
   */
  | { type: 'density'; lots: Float32Array }
  /**
   * How busy each place is (ADR 0112). `lots` is `[level, n, x0, y0, …]` per zoned lot, 0 = quiet to 1;
   * then its outline. Empty while no land is zoned for shops or homes of any size. Sent like `taxes`.
   */
  | { type: 'bustle'; lots: Float32Array }
  /**
   * The schools view (ADR 0055). `schools` is `[x, y, half_size, front_x, front_y, kind,
   * seats, pupils, building]` per school (`SCHOOL_VIEW_STRIDE`), building its stable building
   * ID for `inspectBuilding`. `roads` is `[ax, ay, bx, by, areas]` per rendered segment of a
   * road with an end inside a school's area (`SCHOOL_ROAD_STRIDE`). `homes` is
   * `[areas, n, x0, y0, …]` per standing home: `SchoolArea` bits, then its lot's outline.
   * Sent whole when roads, schools, lots, buildings or seats taken change; growth is
   * coalesced like `buildings`.
   */
  | { type: 'schoolView'; schools: Float32Array; roads: Float32Array; homes: Float32Array };
