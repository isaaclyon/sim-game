// Where exactly two road segments meet at an angle, display only: how far they turn, so asphalt
// and paint can follow the corner. Curves arrive as many segments with small turns.

/** The sharpest turn whose lines can simply meet at a point: sharper corners are rounded, or a
 * main road's edge line would leave the asphalt. */
export const MITRE_MAX = Math.PI / 9;

export interface RoadEnd {
  /** The segment's index, and the unit direction it leaves the shared point in. */
  segment: number;
  cls: number;
  x: number;
  z: number;
}

export const endKey = (x: number, z: number) => `${x},${z}`;

/** Every segment end by the point it touches, from `[ax, ay, bx, by, class]` per segment. */
export function roadEnds(segments: Float32Array): Map<string, RoadEnd[]> {
  const ends = new Map<string, RoadEnd[]>();
  const add = (key: string, end: RoadEnd) => {
    const list = ends.get(key);
    if (list) list.push(end);
    else ends.set(key, [end]);
  };
  for (let i = 0; i < segments.length; i += 5) {
    const [ax, az, bx, bz, cls] = segments.subarray(i, i + 5);
    const length = Math.hypot(bx - ax, bz - az);
    if (length === 0) continue;
    const [x, z] = [(bx - ax) / length, (bz - az) / length];
    add(endKey(ax, az), { segment: i / 5, cls, x, z });
    add(endKey(bx, bz), { segment: i / 5, cls, x: -x, z: -z });
  }
  return ends;
}

/** Signed angle turned when driving in direction `(ux, uz)` and leaving in `(vx, vz)`; positive
 * is toward `(-uz, ux)`, the side positive paint offsets are on. */
export const turn = (ux: number, uz: number, vx: number, vz: number) =>
  Math.atan2(ux * vz - uz * vx, ux * vx + uz * vz);

/** Whether these ends are two roads meeting at a corner too sharp for a point. */
export const isCorner = ([a, b, more]: RoadEnd[]) =>
  !!b && !more && Math.abs(turn(-a.x, -a.z, b.x, b.z)) > MITRE_MAX;
