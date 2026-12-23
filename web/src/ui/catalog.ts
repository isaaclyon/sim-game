// The one list behind the build menu (M4.6): categories in build order, their items and the
// options of their tools. The menu is built from it, so a new tool is one entry here and one
// picture model in `pictures.ts`. Keys are shown in tooltips; main.ts handles them.

import { ZONE_OVERLAY } from '../palette';
import { Era, PlantKind, RoadClass, SchoolKind, Snap, WaterKind, Zone } from '../protocol';
import { isDesign, listedDesigns } from '../road-designs';
import { BUS_HINT } from './bus-buttons';
import type { IconName } from './icons';
import { PLANT_ITEMS } from './plant-items';

/** How the road tool works: draw a road of a shape, lay a grid of blocks, or click roads to
 * change their class. */
export type RoadMode = 'straight' | 'curve' | 'continuous' | 'grid' | 'upgrade';

/** What an item switches on. */
export type Tool =
  | { kind: 'road'; roadClass: RoadClass }
  | { kind: 'zone'; zone: Zone }
  | { kind: 'plant'; plant: PlantKind }
  | { kind: 'line' }
  | { kind: 'water'; water: WaterKind }
  | { kind: 'station' }
  | { kind: 'school'; school: SchoolKind }
  /** Draws a bus line stop by stop (ADR 0069). */
  | { kind: 'stop' }
  /** Opens the screen for composing a road (`road-designer.ts`). */
  | { kind: 'design' }
  | { kind: 'bulldoze' };

/** What an option changes on the tool in use. */
export type OptionAction =
  | { kind: 'roadMode'; mode: RoadMode }
  | { kind: 'snap'; flag: number }
  | { kind: 'gridCell'; cell: number };

/** A model drawn as an item's picture or a category's icon (`pictures.ts`). */
export type Picture =
  | { kind: 'road'; roadClass: RoadClass }
  | { kind: 'zone'; zone: Zone }
  | { kind: 'plant'; plant: PlantKind }
  | { kind: 'line' }
  | { kind: 'water'; water: WaterKind }
  | { kind: 'station' }
  | { kind: 'school'; school: SchoolKind }
  | { kind: 'stop' }
  | { kind: 'bus' }
  | {
      kind: 'icon';
      name: 'roads' | 'design' | 'zones' | 'power' | 'water' | 'bulldoze' | 'eraser';
    };

/** The era that unlocks a tool (ADR 0059): the town brings main roads, one-way
 * streets, bike and bus lanes, buses, townhouses and dense zones. The
 * sim refuses locked tools too; this only lets the menu and tools say so first. */
export function unlockEra(tool: Tool | null): Era {
  if (tool?.kind === 'stop' || tool?.kind === 'design') return Era.Town;
  if (tool?.kind === 'road' && isDesign(tool.roadClass)) return Era.Town;
  if (tool?.kind === 'plant' && tool.plant === PlantKind.Nuclear) return Era.Town;
  const big: RoadClass[] = [
    RoadClass.Main,
    RoadClass.OneWay,
    RoadClass.Pedestrian,
    RoadClass.BikeLanes,
    RoadClass.BusLanes,
  ];
  if (tool?.kind === 'road' && big.includes(tool.roadClass)) return Era.Town;
  const later: Zone[] = [
    Zone.ResidentialHigh,
    Zone.CommercialHigh,
    Zone.IndustrialHigh,
    Zone.Mixed,
    Zone.Office,
    Zone.Townhouse,
  ];
  if (tool?.kind === 'zone' && later.includes(tool.zone)) return Era.Town;
  return Era.Village;
}

/** A stable name for a picture model, so each is drawn once. */
export function pictureKey(p: Picture): string {
  return Object.values(p).join(':');
}

export interface Item {
  /** Unique across the list; also the button's element ID. */
  id: string;
  label: string;
  /** One line for the tooltip. */
  tip: string;
  /** The shortcut as shown, such as `Z` or `Z twice`. */
  key?: string;
  picture: Picture;
  tool: Tool;
  /** Items sharing a group stand together under its name on the board. */
  group: string;
  /** CSS colour of the strip under the card: the zone's overlay colour. */
  stripe?: string;
}

export interface Option {
  id: string;
  label: string;
  tip: string;
  key?: string;
  action: OptionAction;
  icon?: IconName;
  /** Options sharing a group sit behind one button that opens them, such as Snaps. */
  group?: string;
}

export interface Category {
  id: string;
  label: string;
  tip: string;
  icon: Picture;
  /** ID in index.html of the figure shown at the head of its board. */
  figure?: string;
  /** A category with no items is not shown. */
  items: Item[];
  options?: Option[];
}

const css = (hex: number) => `#${hex.toString(16).padStart(6, '0')}`;
const zone = (
  group: string,
  id: string,
  label: string,
  z: Zone,
  key: string,
  tip: string,
): Item => ({
  id,
  group,
  label,
  tip,
  key,
  picture: z === Zone.None ? { kind: 'icon', name: 'eraser' } : { kind: 'zone', zone: z },
  tool: { kind: 'zone', zone: z },
  stripe: css(ZONE_OVERLAY[z] ?? 0x9aa6b4),
});
/** The grid's block sizes in metres (ADR 0049): multiples of the 8 m zone cell. */
const GRID_CELLS = [48, 64, 80, 96, 112];
const gridCell = (cell: number): Option => ({
  id: `grid-${cell}`,
  label: `${cell} m`,
  tip: `Lay the grid in ${cell} m blocks.`,
  group: 'Block size',
  action: { kind: 'gridCell', cell },
});

const water = (group: string, id: string, label: string, kind: WaterKind, tip: string): Item => ({
  id,
  group,
  label,
  tip,
  picture: { kind: 'water', water: kind },
  tool: { kind: 'water', water: kind },
});

const school = (id: string, label: string, kind: SchoolKind, tip: string): Item => ({
  id,
  group: 'Learning',
  label,
  tip,
  picture: { kind: 'school', school: kind },
  tool: { kind: 'school', school: kind },
});

/** The group on the road board for the player's own designs (ADR 0084). */
export const OWN_ROADS = 'My roads';
const DESIGN_ROAD: Item = {
  id: 'design-road',
  group: OWN_ROADS,
  label: 'Design a road',
  tip: 'Put lanes, bus and bike lanes, trees and medians side by side as you like.',
  picture: { kind: 'icon', name: 'design' },
  tool: { kind: 'design' },
};
/** What that group holds: the city's designs, then the way to make one. */
export const ownRoads = (): Item[] => [
  ...listedDesigns().map(
    ([roadClass, { name }]): Item => ({
      id: `own-road-${roadClass}`,
      group: OWN_ROADS,
      label: name,
      tip: 'Your design. Change it with “Design a road”.',
      picture: { kind: 'road', roadClass },
      tool: { kind: 'road', roadClass },
    }),
  ),
  DESIGN_ROAD,
];

export const CATEGORIES: Category[] = [
  {
    id: 'roads',
    label: 'Roads',
    tip: 'Streets, some with bike lanes, one-way or for walkers only, and main roads, some with bus lanes',
    icon: { kind: 'icon', name: 'roads' },
    items: [
      {
        id: 'street',
        group: 'Local',
        label: 'Street',
        tip: 'Two lanes for homes and shops. R starts a straight road.',
        picture: { kind: 'road', roadClass: RoadClass.Street },
        tool: { kind: 'road', roadClass: RoadClass.Street },
      },
      {
        id: 'tree-lined-street',
        group: 'Local',
        label: 'Tree-lined street',
        tip: 'Two lanes under trees: half the traffic noise, and dearer land for the lots on it.',
        picture: { kind: 'road', roadClass: RoadClass.TreeLined },
        tool: { kind: 'road', roadClass: RoadClass.TreeLined },
      },
      {
        id: 'pedestrian-street',
        group: 'Local',
        label: 'Pedestrian street',
        tip: 'No cars: quiet, dearer land, and people walk half as far again to get there. Cars stop at its ends.',
        picture: { kind: 'road', roadClass: RoadClass.Pedestrian },
        tool: { kind: 'road', roadClass: RoadClass.Pedestrian },
      },
      {
        id: 'bike-lane-street',
        group: 'Local',
        label: 'Bike lane street',
        tip: 'Two lanes and a bike lane each side. More people leave the car at home, and they ride farther.',
        picture: { kind: 'road', roadClass: RoadClass.BikeLanes },
        tool: { kind: 'road', roadClass: RoadClass.BikeLanes },
      },
      {
        id: 'one-way-street',
        group: 'Traffic',
        label: 'One-way street',
        tip: 'Two lanes the way you draw it: a street’s width, twice the cars that way. Walkers go both ways.',
        picture: { kind: 'road', roadClass: RoadClass.OneWay },
        tool: { kind: 'road', roadClass: RoadClass.OneWay },
      },
      {
        id: 'main-road',
        group: 'Traffic',
        label: 'Main road',
        tip: 'Two lanes each way and faster; carries long trips.',
        key: 'M',
        picture: { kind: 'road', roadClass: RoadClass.Main },
        tool: { kind: 'road', roadClass: RoadClass.Main },
      },
      {
        id: 'bus-lane-road',
        group: 'Traffic',
        label: 'Bus lane road',
        tip: 'A main road whose kerb lanes are for buses, which pass the queues. Cars keep one lane each way.',
        picture: { kind: 'road', roadClass: RoadClass.BusLanes },
        tool: { kind: 'road', roadClass: RoadClass.BusLanes },
      },
      DESIGN_ROAD,
    ],
    options: [
      {
        id: 'straight',
        icon: 'straight',
        label: 'Straight',
        tip: 'Click the start, then the end.',
        key: 'R',
        action: { kind: 'roadMode', mode: 'straight' },
      },
      {
        id: 'curve',
        icon: 'curve',
        label: 'Curve',
        tip: 'Click the start, a bend point, then the end.',
        key: 'V',
        action: { kind: 'roadMode', mode: 'curve' },
      },
      {
        id: 'continuous-curve',
        icon: 'winding',
        label: 'Winding',
        tip: 'A chain of smoothly joined curves.',
        action: { kind: 'roadMode', mode: 'continuous' },
      },
      {
        id: 'grid-road',
        icon: 'grid',
        label: 'Grid',
        tip: 'Click the start and the end of the first edge, then click to fill whole blocks.',
        action: { kind: 'roadMode', mode: 'grid' },
      },
      {
        id: 'upgrade-road',
        icon: 'upgrade',
        label: 'Upgrade',
        tip: 'Click a road to give it the chosen type; alleys become streets.',
        action: { kind: 'roadMode', mode: 'upgrade' },
      },
      {
        id: 'snap-angle',
        label: 'Angle',
        tip: 'Snap to 15° steps from the road you start on.',
        group: 'Snaps',
        action: { kind: 'snap', flag: Snap.Angle },
      },
      {
        id: 'snap-guides',
        label: 'Guide lines',
        tip: 'Line up with nearby road ends.',
        group: 'Snaps',
        action: { kind: 'snap', flag: Snap.Guides },
      },
      {
        id: 'snap-length',
        label: 'Length',
        tip: 'Snap lengths to whole 8 m cells.',
        group: 'Snaps',
        action: { kind: 'snap', flag: Snap.Length },
      },
      ...GRID_CELLS.map(gridCell),
    ],
  },
  {
    id: 'zones',
    label: 'Zones',
    tip: 'Paint where homes, shops, offices and industry may grow',
    icon: { kind: 'icon', name: 'zones' },
    items: [
      zone(
        'Homes',
        'houses',
        'Houses',
        Zone.ResidentialLow,
        'Z',
        `One family in each, with a garden all round.\n+ Need no piped water, and grow on any clean land\n− Room for few people`,
      ),
      zone(
        'Homes',
        'townhouses',
        'Townhouses',
        Zone.Townhouse,
        'Z twice',
        `Narrow houses side by side along the street.\n+ A block has room for five times as many people as houses, with no piped water\n− Fill in last on land with no shops, schools or trees nearby`,
      ),
      zone(
        'Homes',
        'apartments',
        'Apartments',
        Zone.ResidentialHigh,
        'Z 3 times',
        `Flats on four to eight floors.\n+ A block has room for nine times as many people as townhouses\n− Need piped water and far more power`,
      ),
      zone(
        'Shops',
        'small-shops',
        'Small shops',
        Zone.CommercialLow,
        'X',
        `Shops make the land around them worth more.\n+ Need no piped water\n− Few jobs`,
      ),
      zone(
        'Shops',
        'stores',
        'Stores',
        Zone.CommercialHigh,
        'X twice',
        `Shops side by side on one or two floors.\n+ A block has about four times the jobs of small shops\n− Need piped water, and prefer staff who finished primary school`,
      ),
      zone(
        'Shops',
        'flats-over-shops',
        'Flats over shops',
        Zone.Mixed,
        'X 3 times',
        `Homes with shops on the ground floor.\n+ Shops within a short walk, on the same land\n− Need piped water, and house fewer than apartments`,
      ),
      zone(
        'Offices',
        'offices',
        'Offices',
        Zone.Office,
        'J',
        `Towers of clean work, busiest at rush hour.\n+ A block has seven times the jobs of stores\n− Sell nothing, need piped water, and prefer staff who finished high school`,
      ),
      zone(
        'Industry',
        'light-industry',
        'Light industry',
        Zone.IndustrialLow,
        'C',
        `Workshops. Keep homes away: they foul the air.\n+ Needs no piped water, and burns less often than heavy\n− A third of the jobs of heavy industry`,
      ),
      zone(
        'Industry',
        'heavy-industry',
        'Heavy industry',
        Zone.IndustrialHigh,
        'C twice',
        `Factories. Keep homes farther away.\n+ Three times the jobs of light, for half the dirt per job\n− Needs piped water, fouls the air more and burns most often`,
      ),
      zone(
        'Remove',
        'unzone',
        'Unzone',
        Zone.None,
        'U',
        `Nothing new grows here, and what stands closes bit by bit.`,
      ),
    ],
  },
  {
    id: 'power',
    label: 'Power',
    tip: 'Plants and power lines',
    icon: { kind: 'icon', name: 'power' },
    figure: 'power',
    items: [
      ...PLANT_ITEMS,
      {
        id: 'power-line',
        group: 'Storage and lines',
        label: 'Power line',
        tip: `Joins a plant to a road, or one road network to another.\n+ Cheaper than a street, which carries power too\n− Every metre costs money to build and to keep`,
        key: 'L',
        picture: { kind: 'line' },
        tool: { kind: 'line' },
      },
    ],
  },
  {
    id: 'water',
    label: 'Water',
    tip: 'Pumps and water towers; pipes follow roads',
    icon: { kind: 'icon', name: 'water' },
    figure: 'water',
    items: [
      water(
        'Supply',
        'water-pump',
        'Pump',
        WaterKind.Pump,
        'Water for apartments, stores, offices and factories.',
      ),
      water(
        'Storage',
        'water-tower',
        'Water tower',
        WaterKind.Tower,
        'Stores spare water for shortages.',
      ),
    ],
  },
  {
    id: 'services',
    label: 'Services',
    tip: 'Fire stations and schools; police and health later',
    icon: { kind: 'station' },
    figure: 'fire',
    items: [
      {
        id: 'fire-station',
        group: 'Safety',
        label: 'Fire station',
        tip: 'Sends trucks to fires along the roads; stands beside a road.',
        key: 'H',
        picture: { kind: 'station' },
        tool: { kind: 'station' },
      },
      school(
        'primary-school',
        'Primary school',
        SchoolKind.Primary,
        'Teaches children under 9 who live within walking reach; stands beside a road.',
      ),
      school(
        'high-school',
        'High school',
        SchoolKind.High,
        'Teaches children from 9 to 18 who live within walking reach; stands beside a road.',
      ),
    ],
  },
  {
    id: 'transit',
    label: 'Transit',
    tip: 'Bus lines; trains later',
    icon: { kind: 'bus' },
    items: [
      {
        id: 'bus-line',
        group: 'Buses',
        label: 'Bus line',
        tip: `Click beside a road to start a loop. ${BUS_HINT}`,
        picture: { kind: 'stop' },
        tool: { kind: 'stop' },
      },
    ],
  },
  {
    // A later milestone fills it; until then it is hidden.
    id: 'councilors',
    label: 'Councilors',
    tip: 'Helpers who build districts for you',
    icon: { kind: 'icon', name: 'zones' },
    items: [],
  },
];

/** Sits apart on the right of the category bar; it has no items of its own. */
export const BULLDOZE: Item = {
  id: 'bulldoze',
  group: 'Clear',
  label: 'Clear',
  tip: 'Remove a road, building, plant, power line, pump, water tower, fire station, school, bus stop or ruins.',
  key: 'B',
  picture: { kind: 'icon', name: 'bulldoze' },
  tool: { kind: 'bulldoze' },
};
