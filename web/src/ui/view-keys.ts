// The key to each view: its colours in words, one line on how to read it, and which of the
// town's needs it explains (ADR 0037, 0057, 0058, 0060). Colours come from the palette the map
// itself uses.
import { BUSTLE, DENSITY, POLLUTION, SCHOOL_VIEW, SERVICES, TAXES, TRAFFIC } from '../palette';
import { Need } from '../protocol';
import type { IconName } from './icons';

export type ViewId =
  | 'air'
  | 'ground'
  | 'noise'
  | 'land'
  | 'happiness'
  | 'traffic'
  | 'sidewalks'
  | 'parking'
  | 'buses'
  | 'services'
  | 'schools'
  | 'taxes'
  | 'density'
  | 'bustle'
  | 'power'
  | 'water'
  | 'fields'
  | 'fire';

export interface ViewKey {
  label: string;
  title: string;
  icon: IconName;
  group: 'Land' | 'People' | 'Supplies';
  /** A ramp of colours with the words under it, or separate swatches. */
  scale?: { colors: number[]; words: string[] };
  swatches?: [string, string][];
  about: string;
  needs: Need[];
  key?: string;
}

const css = (hex: number) => `#${hex.toString(16).padStart(6, '0')}`;
const mix = (a: number, b: number, t: number) => {
  const at = (hex: number, shift: number) => (hex >> shift) & 255;
  return [16, 8, 0].reduce(
    (out, s) => out | (Math.round(at(a, s) + (at(b, s) - at(a, s)) * t) << s),
    0,
  );
};
/** Five steps from `a` through `mid` to `b`. */
const ramp = (a: number, mid: number, b: number) => [a, mix(a, mid, 0.5), mid, mix(mid, b, 0.5), b];
const PALE = 0xdfe6d2;
const fade = (c: number) => ramp(PALE, mix(PALE, c, 0.5), c);
const RED = '#d6333a';
/** Buildings without power, whatever would light them. */
const DARK = [Need.Power, Need.Batteries, Need.Charging];

export const VIEW_KEYS: Record<ViewId, ViewKey> = {
  land: {
    label: 'Land value',
    title: 'Land value',
    icon: 'money',
    group: 'Land',
    scale: {
      colors: ramp(POLLUTION.landLow, POLLUTION.landMid, POLLUTION.landHigh),
      words: ['Avoided', 'Plain', 'Sought after'],
    },
    about:
      'Parks, shops, the river, a view from high ground, fire cover and schools raise it; pollution and noise lower it. People pay more tax where it is high.',
    needs: [Need.Shops, Need.FireStation, Need.PrimarySchool, Need.HighSchool],
  },
  air: {
    label: 'Air',
    title: 'Air pollution',
    icon: 'air',
    group: 'Land',
    scale: { colors: fade(POLLUTION.air), words: ['Clean', 'Hazy', 'Foul'] },
    about: 'Industry, coal plants and busy roads foul the air for a few blocks around them.',
    needs: [],
  },
  noise: {
    label: 'Noise',
    title: 'Noise',
    icon: 'noise',
    group: 'Land',
    scale: { colors: fade(POLLUTION.noise), words: ['Quiet', 'Busy', 'Loud'] },
    about: 'Traffic and industry are loud close by. Homes one street back hear far less.',
    needs: [],
  },
  ground: {
    label: 'Ground',
    title: 'Ground pollution',
    icon: 'ground',
    group: 'Land',
    scale: { colors: fade(POLLUTION.ground), words: ['Clean', 'Tainted', 'Foul'] },
    about: 'Builds up under industry and coal plants, and lingers for days after they go.',
    needs: [],
  },
  happiness: {
    label: 'Happiness',
    title: 'Happiness',
    icon: 'mood',
    group: 'People',
    scale: {
      colors: [0, 0.25, 0.5, 0.75, 1].map((t) => mix(POLLUTION.moodLow, POLLUTION.moodHigh, t)),
      words: ['Miserable', 'Getting by', 'Happy'],
    },
    about:
      'Power, water, parks, quiet, clean air, a job and a short commute. People who stay miserable leave.',
    needs: [...DARK, Need.Water, Need.FireStation, Need.Jobs],
  },
  schools: {
    label: 'Schools',
    title: 'Schools in reach',
    icon: 'school',
    group: 'People',
    swatches: [
      [css(SERVICES.served), 'A primary and a high school'],
      [css(SERVICES.short), 'Only one of them'],
      [css(SERVICES.without), 'Neither'],
      [css(SCHOOL_VIEW.road), 'Roads a school reaches'],
    ],
    about: 'A school itself turns amber, then red, as its seats fill.',
    needs: [Need.PrimarySchool, Need.HighSchool],
  },
  parking: {
    label: 'Parking',
    title: 'Parking occupancy',
    icon: 'car',
    group: 'People',
    swatches: [
      ['#2e9e5b', 'Spare stalls'],
      ['#e59a1f', 'Busy (60–90% full)'],
      ['#d93829', 'Full or cars cruising'],
    ],
    about: 'Curbs and off-street lots colour by how full they are. Red means drivers are cruising.',
    needs: [],
  },
  taxes: {
    label: 'Taxes',
    title: 'Taxes',
    icon: 'money',
    group: 'People',
    scale: {
      colors: ramp(TAXES.low, TAXES.mid, TAXES.high),
      words: ['Pays least', '', 'Pays most'],
    },
    about:
      'Per adult or job. Homes pay by land value, jobs by how well schooled their workers are. Grey lots pay nothing.',
    needs: [Need.Shops, Need.PrimarySchool, Need.HighSchool],
  },
  density: {
    label: 'Density',
    title: 'Room to grow denser',
    icon: 'building',
    group: 'People',
    swatches: [
      [css(DENSITY[0]), 'Houses'],
      [css(DENSITY[1]), 'Two to four homes in one'],
      [css(DENSITY[2]), 'Townhouses and small flats'],
      [css(DENSITY[3]), 'Apartments'],
    ],
    about:
      'What each place zoned for homes of any size could carry. Jobs and shops close by, land value and bus stops push it up. It is built once the town is short of homes.',
    needs: [],
  },
  bustle: {
    label: 'Busy places',
    title: 'Busy places',
    icon: 'shop',
    group: 'People',
    scale: {
      colors: ramp(BUSTLE.quiet, BUSTLE.some, BUSTLE.busy),
      words: ['Quiet', 'Some pass by', 'Busy'],
    },
    about:
      'Where shops want to be. People passing on foot count most, then homes close by, corners, bus stops and cars. It shifts as people change their way through town.',
    needs: [Need.Shops],
  },
  traffic: {
    label: 'Traffic',
    title: 'Traffic',
    icon: 'car',
    group: 'People',
    scale: {
      colors: ramp(TRAFFIC.free, TRAFFIC.slow, TRAFFIC.stuck),
      words: ['Flowing', 'Slow', 'Jammed'],
    },
    about: 'Cars and the roads they are on, by how fast they move for the limit.',
    needs: [],
    key: 'T',
  },
  sidewalks: {
    label: 'Sidewalks',
    title: 'Sidewalks',
    icon: 'walk',
    group: 'People',
    scale: {
      colors: ramp(TRAFFIC.free, TRAFFIC.slow, TRAFFIC.stuck),
      words: ['Room to walk', 'Busy', 'Packed'],
    },
    about:
      'How much a crowd slows people down. On a wider sidewalk they walk faster: design a road with one.',
    needs: [Need.Sidewalk],
  },
  buses: {
    label: 'Buses',
    title: 'Bus lines',
    icon: 'bus',
    group: 'People',
    about:
      'Each colour is a line. Buses stop at circles and pass through diamonds. People walk about 350 m to a stop. Click a stop or a bus to change its line.',
    needs: [],
  },
  power: {
    label: 'Power',
    title: 'Power grids',
    icon: 'bolt',
    group: 'Supplies',
    swatches: [[RED, 'No power']],
    about:
      'Every other colour is one grid. Buildings of the same colour share their plants. The green strip on a battery shows how full it is.',
    needs: [...DARK, Need.PowerToGrow, Need.BatteriesToGrow, Need.ChargingToGrow],
    key: 'O',
  },
  water: {
    label: 'Water',
    title: 'Water networks',
    icon: 'drop',
    group: 'Supplies',
    swatches: [[RED, 'Dry']],
    about: 'Every other colour is one network. Only dense buildings need water.',
    needs: [Need.Water, Need.WaterToGrow],
  },
  fire: {
    label: 'Fire cover',
    title: 'Fire cover',
    icon: 'flame',
    group: 'Supplies',
    swatches: [['#3f8fe0', 'A truck gets there in time']],
    about: 'Buildings past the blue roads burn down before a truck arrives.',
    needs: [Need.FireStation],
  },
  services: {
    label: 'All services',
    title: 'All services',
    icon: 'checks',
    group: 'Supplies',
    swatches: [
      [css(SERVICES.served), 'Power, water and fire cover'],
      [css(SERVICES.short), 'One is missing'],
      [css(SERVICES.without), 'More are missing'],
    ],
    about: 'Fire cover counts once the town is big enough for fires.',
    needs: [...DARK, Need.Water, Need.FireStation],
  },
  fields: {
    label: 'Farmland',
    title: 'Farmland',
    icon: 'tree',
    group: 'Land',
    about:
      'Fertile fields yield more goods. Use Agriculture under Zones to work, prepare or protect fields.',
    swatches: [
      ['#ffcf45', 'Prepared'],
      ['#59d579', 'Working'],
      ['#b68155', 'Preparing'],
      ['#55bcf2', 'Protected'],
    ],
    needs: [],
  },
};

/** What a cell's byte means in a view, for the tag at the cursor: words and a number to 100. */
export function cellText(view: ViewId, cell: ArrayLike<number>, mood: number): string | null {
  const score = (v: number) => Math.round((v / 255) * 100);
  const words = VIEW_KEYS[view].scale?.words;
  if (!words) return null;
  if (view === 'happiness') {
    if (!mood) return null;
    const v = Math.round(((mood - 1) / 254) * 100);
    return `${words[v < 35 ? 0 : v < 65 ? 1 : 2]}, ${v}`;
  }
  const at = { air: 0, ground: 1, noise: 2, land: 3 }[view as string];
  if (at === undefined) return null;
  const v = score(cell[at]);
  return `${words[v < 35 ? 0 : v < 65 ? 1 : 2]}, ${v}`;
}
