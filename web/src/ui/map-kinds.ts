// The maps a new town can start on (ADR 0080): their names, what each asks of the player, and a
// picture of one.
import { GROUND, TREES, WATER } from '../palette';
import { MapKind } from '../protocol';

export interface MapChoice {
  map: MapKind;
  name: string;
  /** What it is, then what it is good for and what it costs, as the board's tips say it. */
  tip: string;
}

export const MAPS: MapChoice[] = [
  {
    map: MapKind.River,
    name: 'River',
    tip: 'River\nOne river runs past your first streets.\n+ One bridge opens the far bank\n− About $50,000 to cross',
  },
  {
    map: MapKind.WideRiver,
    name: 'Wide river',
    tip: 'Wide river\nA river twice as wide.\n+ Room to grow before you need to cross\n− About $100,000 to cross',
  },
  {
    map: MapKind.Delta,
    name: 'Delta',
    tip: 'Delta\nThe river splits, and you start on an island.\n+ Narrow channels and a lot of riverside\n− Every way out is a bridge',
  },
  {
    map: MapKind.Confluence,
    name: 'Two rivers',
    tip: 'Two rivers\nYou start on the point where two rivers meet.\n+ Riverside on two sides\n− Two rivers to cross',
  },
  {
    map: MapKind.RiverBend,
    name: 'River bend',
    tip: 'River bend\nThe river runs round three sides of your town, past an island or two.\n+ Riverside all round\n− One way out without a bridge',
  },
  {
    map: MapKind.Hills,
    name: 'Hills',
    tip: 'Hills\nA river valley with hills on both sides.\n+ Homes with a view pay more\n− Roads cost more and trips take longer uphill',
  },
  {
    map: MapKind.Coast,
    name: 'Coast',
    tip: 'Coast\nA long shore with the sea on one side.\n+ Seafront homes pay more, and there is room behind them\n− Sea water is salt: pumps draw less than by a river',
  },
  {
    map: MapKind.Bay,
    name: 'Bay',
    tip: 'Bay\nYou start on a bay where a river comes out, with an island in it.\n+ Seafront and riverside\n− Bridges to the far bank and the island',
  },
  {
    map: MapKind.HillyCoast,
    name: 'Hilly coast',
    tip: 'Hilly coast\nA bay with hills behind it.\n+ Seafront below and homes with a view above\n− Roads cost more and trips take longer uphill',
  },
  {
    map: MapKind.Peninsula,
    name: 'Peninsula',
    tip: 'Peninsula\nThe sea is on three sides, with an island beside it.\n+ Seafront all round\n− Little room, and one way out by land',
  },
  {
    map: MapKind.Flat,
    name: 'Flat',
    tip: 'Flat\nOpen land with nothing in the way.\n+ No bridges to pay for\n− No riverside',
  },
];

/** Each picture is this many metres across, the town's site in the middle. */
const VIEW = [3600, 2400];
/** Every so many of the outline's points are enough for a picture. */
const SKIP = 3;

const hex = (c: number) => `#${c.toString(16).padStart(6, '0')}`;
/** Woods in every picture, as shares of the view: x, y and size. */
const WOODS = [
  [0.09, 0.16, 105],
  [0.14, 0.24, 135],
  [0.06, 0.29, 82],
  [0.9, 0.8, 127],
  [0.84, 0.88, 90],
  [0.94, 0.9, 97],
  [0.3, 0.9, 90],
  [0.72, 0.1, 97],
  [0.78, 0.15, 75],
];

/** Bands of ever higher ground, each a little lighter, with their south-east sides in shade. */
function hillShade(height: (x: number, y: number) => number, x0: number, y0: number): string {
  const [w, d] = VIEW;
  const size = 50;
  const layers = [
    ...[12, 24, 36, 48, 60].map((from) => ({
      on: (x: number, y: number) => height(x, y) > from,
      paint: 'fill="#fff" stroke="#fff" opacity="0.13"',
    })),
    {
      on: (x: number, y: number) => height(x - size, y + size) - height(x + size, y - size) > 4,
      paint: 'fill="#23402a" stroke="#23402a" opacity="0.16"',
    },
  ];
  return layers
    .map(({ on, paint }) => {
      let path = '';
      for (let v = 0; v < d; v += size)
        for (let u = 0, from = -1; u <= w; u += size) {
          const inside = u < w && on(x0 + u + size / 2, y0 + d - v - size / 2);
          if (inside && from < 0) from = u;
          if (inside || from < 0) continue;
          path += `M${from} ${v}H${u}V${v + size}H${from}Z`;
          from = -1;
        }
      return `<path d="${path}" stroke-width="8" ${paint}/>`;
    })
    .join('');
}

/** A picture of a map: `river` rings as in the `land` message, around the middle `(cx, cy)`,
 * with `height` in metres by place where there are hills. */
export function mapPicture(
  river: ArrayLike<number>,
  cx: number,
  cy: number,
  height?: (x: number, y: number) => number,
): string {
  const [w, d] = VIEW;
  const [x0, y0] = [cx - w / 2, cy - d / 2];
  // Points far outside are moved to a frame round the view, which changes nothing in it.
  const near = (v: number, size: number) => Math.round(Math.min(Math.max(v, -200), size + 200));
  let path = '';
  for (let i = 0; i < river.length; i += 1 + 2 * river[i]) {
    const points: string[] = [];
    for (let k = i + 1; k < i + 1 + 2 * river[i]; k += 2 * SKIP) {
      const point = `${near(river[k] - x0, w)} ${near(d - (river[k + 1] - y0), d)}`;
      if (point !== points.at(-1)) points.push(point);
    }
    if (points.length > 2) path += `M${points.join('L')}Z`;
  }
  const woods = WOODS.map(
    ([x, y, r]) => `<circle cx="${x * w}" cy="${y * d}" r="${r}" fill="${hex(TREES.canopy[0])}"/>`,
  ).join('');
  const shore = `stroke="${hex(WATER.shore)}" stroke-width="36" stroke-linejoin="round"`;
  return `<svg viewBox="0 0 ${w} ${d}" aria-hidden="true" preserveAspectRatio="xMidYMid slice">
    <rect width="${w}" height="${d}" fill="${hex(GROUND.grass)}"/>${woods}
    ${height ? hillShade(height, x0, y0) : ''}
    <path d="${path}" fill="${hex(WATER.mid)}" fill-rule="evenodd" ${shore}/></svg>`;
}
