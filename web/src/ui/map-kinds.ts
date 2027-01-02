// Map presets and SVG map preview (ADR 0080, 0102): classic shapes plus dynamic biome/terrain
// presets, and a live preview reflecting water, hills, cliffs, snow and forest coverage.
import { ROADS, WATER } from '../palette.ts';
import { type Climate, MapKind, type MapSettings, TEMPERATE } from '../protocol.ts';
import { OUTSIDE_ROAD } from '../protocol-designs.ts';
import { biomeOf } from '../scenery/biome.ts';

export interface MapPreset {
  name: string;
  tip: string;
  /** Classic generator to use if sliders are untouched; omit for custom-only presets. */
  classic?: MapKind;
  settings: MapSettings;
}

const base = (over: Partial<MapSettings>): MapSettings => ({
  water: 30,
  shoreline: 0,
  lakes: 0,
  relief: 0,
  cliffs: 0,
  agriculture: 35,
  forest: TEMPERATE.forest,
  warmth: TEMPERATE.warmth,
  lushness: TEMPERATE.lushness,
  ...over,
});

export const PRESETS: MapPreset[] = [
  {
    name: 'River',
    tip: 'River\nOne river runs past your first streets.\n+ One bridge opens the far bank\n− About $50,000 to cross',
    classic: MapKind.River,
    settings: base({ water: 28 }),
  },
  {
    name: 'Lakes',
    tip: 'Lakes\nFreshwater lakes scattered across rolling woods.\n+ Lakeside homes and full-output pumps\n− Winding corridors between basins',
    settings: base({ water: 25, lakes: 70, relief: 25, forest: 65, lushness: 75 }),
  },
  {
    name: 'Hills',
    tip: 'Hills\nA river valley with hills on both sides.\n+ Homes with a view pay more\n− Roads cost more and trips take longer uphill',
    classic: MapKind.Hills,
    settings: base({ water: 28, relief: 55 }),
  },
  {
    name: 'Highlands',
    tip: 'Highlands\nSteep cliffs, plateaus and highland lochs.\n+ Dramatic mesas with high-value views\n− Steep cliffs block roads and zones',
    settings: base({
      water: 30,
      lakes: 45,
      relief: 80,
      cliffs: 75,
      forest: 50,
      warmth: 35,
      lushness: 55,
    }),
  },
  {
    name: 'Desert',
    tip: 'Desert\nSun-baked mesas, cacti and scarce water.\n+ Warm climate and sweeping red-rock cliffs\n− Arid ground cuts inland pump output in half',
    settings: base({
      water: 22,
      lakes: 15,
      relief: 60,
      cliffs: 80,
      forest: 5,
      warmth: 92,
      lushness: 8,
    }),
  },
  {
    name: 'Alpine',
    tip: 'Alpine\nSnow-capped ridges, dense pines and cold lakes.\n+ Mountain views and thick timberlands\n− Cold climate and steep rock faces',
    settings: base({
      water: 35,
      lakes: 60,
      relief: 90,
      cliffs: 70,
      forest: 85,
      warmth: 12,
      lushness: 70,
    }),
  },
  {
    name: 'Coast',
    tip: 'Coast\nA long shore with the sea on one side.\n+ Seafront homes pay more\n− Sea water is salt: pumps draw less',
    classic: MapKind.Coast,
    settings: base({ water: 20, shoreline: 25 }),
  },
  {
    name: 'Bay',
    tip: 'Bay\nA bay where a river meets the sea, with an island.\n+ Seafront and riverside\n− Bridges to the far bank and island',
    classic: MapKind.Bay,
    settings: base({ water: 45, shoreline: 55 }),
  },
  {
    name: 'Hilly coast',
    tip: 'Hilly coast\nA bay with coastal hills behind it.\n+ Seafront below and views above\n− Climbing roads cost more',
    classic: MapKind.HillyCoast,
    settings: base({ water: 20, shoreline: 55, relief: 55 }),
  },
  {
    name: 'Peninsula',
    tip: 'Peninsula\nThe sea on three sides, with an island beside it.\n+ Seafront all round\n− Little room, one way out by land',
    classic: MapKind.Peninsula,
    settings: base({ water: 30, shoreline: 85 }),
  },
  {
    name: 'Delta',
    tip: 'Delta\nThe river splits around islands.\n+ Narrow channels and lots of riverside\n− Every way out is a bridge',
    classic: MapKind.Delta,
    settings: base({ water: 80 }),
  },
  {
    name: 'Flat',
    tip: 'Flat\nOpen land with nothing in the way.\n+ No bridges or slopes to pay for\n− No riverside or views',
    classic: MapKind.Flat,
    settings: base({ water: 0, shoreline: 0, lakes: 0, relief: 0, cliffs: 0 }),
  },
];

/** Each picture is drawn this wide and high, in whole squares of `hillShade`, with the town's site in the middle. */
const VIEW = [3760, 3760];
/** Metres to each of those: all of the map is in it, so that its ways in are. */
const METRES = 2.65;
/** Every so many of the outline's points are enough for a picture. */
const SKIP = 3;

const hex = (c: number) => `#${c.toString(16).padStart(6, '0')}`;

/** Potential wood clusters in the preview, shown progressively as `forest` increases. */
const WOODS: [number, number, number][] = [
  [0.09, 0.16, 115],
  [0.14, 0.24, 140],
  [0.9, 0.8, 130],
  [0.84, 0.88, 95],
  [0.3, 0.9, 95],
  [0.72, 0.1, 105],
  [0.06, 0.29, 90],
  [0.94, 0.9, 105],
  [0.78, 0.15, 85],
  [0.24, 0.18, 120],
  [0.62, 0.84, 130],
  [0.18, 0.72, 110],
  [0.82, 0.36, 125],
  [0.42, 0.16, 115],
  [0.54, 0.78, 110],
  [0.34, 0.62, 100],
];

/** A few cacti drawn far over life size where the woods would be, more of them with `forest`. */
function cactusPicture(forest: number): string {
  if (forest <= 0) return '';
  const [w, d] = VIEW;
  const path = WOODS.slice(0, Math.round(6 + (forest / 100) * (WOODS.length - 6)))
    .map(
      ([x, y]) =>
        `M${Math.round(x * w)} ${Math.round(y * d + 90)}v-190m-62 40v40q0 30 30 30h64q30 0 30-30v-60`,
    )
    .join('');
  return `<path class="cacti" d="${path}" fill="none" stroke="#4f7d48" stroke-width="34" stroke-linecap="round"/>`;
}

/** Slopes lit from the upper left, high ground paler, snow caps and steep cliffs. */
function hillShade(
  height: (x: number, y: number) => number,
  x0: number,
  y0: number,
  cliffHex: string,
  snowLine: number | null,
  snowHex: string,
): string {
  const [w, d] = VIEW;
  const size = 40;
  const reach = (size * METRES) / 2;
  /** How steeply the ground faces the light, away from it below 0. */
  const facing = (x: number, y: number) =>
    (height(x + reach, y - reach) - height(x - reach, y + reach)) / (4 * reach * Math.SQRT1_2);
  const wide = size * METRES;
  /** Over three squares, or a picture this coarse would show a cliff here and none beside it. */
  const slopeAt = (x: number, y: number) =>
    Math.hypot(
      height(x + wide, y) - height(x - wide, y),
      height(x, y + wide) - height(x, y - wide),
    ) /
    (2 * wide);
  const layers = [
    ...[30, 60, 90, 120].map((from) => ({
      on: (x: number, y: number) => height(x, y) > from,
      paint: 'fill="#fff" stroke="#fff" opacity="0.08"',
    })),
    ...(snowLine !== null
      ? [
          {
            on: (x: number, y: number) => height(x, y) > snowLine,
            paint: `fill="${snowHex}" stroke="${snowHex}" opacity="0.72"`,
          },
        ]
      : []),
    // Under the light and shade, so that rock reads as faces rather than dots.
    ...[0.2, 0.3].map((from) => ({
      on: (x: number, y: number) => slopeAt(x, y) >= from,
      paint: `fill="${cliffHex}" stroke="${cliffHex}" opacity="0.42"`,
    })),
    ...[0.03, 0.07, 0.13, 0.2].map((from) => ({
      on: (x: number, y: number) => facing(x, y) > from,
      paint: 'fill="#1d2b22" stroke="#1d2b22" opacity="0.13"',
    })),
    ...[0.03, 0.08, 0.15].map((from) => ({
      on: (x: number, y: number) => facing(x, y) < -from,
      paint: 'fill="#fff8d8" stroke="#fff8d8" opacity="0.12"',
    })),
  ];
  return layers
    .map(({ on, paint }) => {
      let path = '';
      for (let v = 0; v < d; v += size)
        for (let u = 0, from = -1; u <= w; u += size) {
          const inside =
            u < w && on(x0 + (u + size / 2) * METRES, y0 + (d - v - size / 2) * METRES);
          if (inside && from < 0) from = u;
          if (inside || from < 0) continue;
          path += `M${from} ${v}H${u}V${v + size}H${from}Z`;
          from = -1;
        }
      return path ? `<path d="${path}" stroke-width="6" ${paint}/>` : '';
    })
    .join('');
}

/** A picture of a map: `river` rings as in the `land` message, around `(cx, cy)`,
 * with `height` in metres and `climate` biome tinting, and the `[x, y]` points of the `road` from
 * outside and of the `rail`way, and the `old` lines there were before (ADR 0113, 0118). */
export function mapPicture(
  river: ArrayLike<number>,
  cx: number,
  cy: number,
  height?: (x: number, y: number) => number,
  climate: Climate = TEMPERATE,
  road: ArrayLike<number> = [],
  streams: ArrayLike<number> = [],
  old: ArrayLike<number> = [],
  rail: ArrayLike<number> = [],
): string {
  const [w, d] = VIEW;
  const [x0, y0] = [cx - (w / 2) * METRES, cy - (d / 2) * METRES];
  const biome = biomeOf(climate);
  const near = (v: number, size: number) => Math.round(Math.min(Math.max(v, -200), size + 200));
  let path = '';
  for (let i = 0; i < river.length; i += 1 + 2 * river[i]) {
    const points: string[] = [];
    for (let k = i + 1; k < i + 1 + 2 * river[i]; k += 2 * SKIP) {
      const point = `${near((river[k] - x0) / METRES, w)} ${near(d - (river[k + 1] - y0) / METRES, d)}`;
      if (point !== points.at(-1)) points.push(point);
    }
    if (points.length > 2) path += `M${points.join('L')}Z`;
  }
  const trace = (points: ArrayLike<number>, every: number) => {
    let out = '';
    for (let k = 0; k < points.length; k += 2 * every)
      out += `${out ? 'L' : 'M'}${near((points[k] - x0) / METRES, w)} ${near(d - (points[k + 1] - y0) / METRES, d)}`;
    return out;
  };
  const [way, track] = [trace(road, 1), trace(rail, 4)];
  let lanes = '';
  let farms = '';
  for (let i = 0; i < old.length; i += 2 + 2 * old[i + 1]) {
    let line = '';
    for (let k = i + 2; k < i + 2 + 2 * old[i + 1]; k += 2)
      line += `${line ? 'L' : 'M'}${near((old[k] - x0) / METRES, w)} ${near(d - (old[k + 1] - y0) / METRES, d)}`;
    if (old[i] === 1) farms += line;
    else lanes += line;
  }
  let brooks = '';
  for (let i = 0; i < streams.length; i += 1 + 3 * streams[i])
    for (let k = i + 1, on = false; k < i + 1 + 3 * streams[i]; k += 6) {
      const [u, v] = [(streams[k] - x0) / METRES, d - (streams[k + 1] - y0) / METRES];
      const inside = u > -20 && v > -20 && u < w + 20 && v < d + 20;
      if (inside) brooks += `${on ? 'L' : 'M'}${Math.round(u)} ${Math.round(v)}`;
      on = inside;
    }
  const line = 'fill="none" stroke-linecap="round" stroke-linejoin="round"';
  const treeCount = Math.round((climate.forest / 100) * WOODS.length);
  const scale = 0.75 + (climate.forest / 100) * 0.55;
  const treeColor = hex(biome.coniferShare > 0.55 ? biome.conifer : biome.canopy[0]);
  const woods = biome.desert
    ? cactusPicture(climate.forest)
    : WOODS.slice(0, treeCount)
        .map(
          ([x, y, r]) =>
            `<circle cx="${x * w}" cy="${y * d}" r="${Math.round(r * scale)}" fill="${treeColor}"/>`,
        )
        .join('');
  const shore = `stroke="${hex(WATER.shore)}" stroke-width="24" stroke-linejoin="round"`;
  return `<svg viewBox="0 0 ${w} ${d}" aria-hidden="true" preserveAspectRatio="xMidYMid slice">
    <rect width="${w}" height="${d}" fill="${hex(biome.ground.grass)}"/>${biome.desert ? '' : woods}
    ${height ? hillShade(height, x0, y0, hex(biome.ground.cliffDark), biome.snowLine, hex(biome.ground.snow)) : ''}${biome.desert ? woods : ''}
    ${brooks && `<path d="${brooks}" stroke="${hex(WATER.mid)}" stroke-width="9" ${line}/>`}
    <path d="${path}" fill="${hex(WATER.mid)}" fill-rule="evenodd" ${shore}/>
    ${farms && `<path d="${farms}" stroke="${hex(biome.ground.fieldPlough)}" stroke-width="5" ${line}/>`}
    ${lanes && `<path d="${lanes}" stroke="${hex(biome.ground.dirt)}" stroke-width="10" ${line}/>`}
    ${way && `<path d="${way}" stroke="#fff" stroke-width="88" ${line}/><path d="${way}" stroke="${hex(ROADS[OUTSIDE_ROAD])}" stroke-width="54" ${line}/>`}
    ${track && `<path d="${track}" stroke="#3b3f44" stroke-width="46" ${line}/><path d="${track}" stroke="#fff" stroke-width="24" stroke-dasharray="70 70" fill="none"/>`}</svg>`;
}
