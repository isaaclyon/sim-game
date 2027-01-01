// The one list behind the build menu (M4.6): categories in build order, their items and the
// options of their tools. The menu is built from it, so a new tool is one entry here and one
// picture model in `pictures.ts`. Keys are shown in tooltips; main.ts handles them.

import type { DistrictMode } from '../district-tool';
import { ZONE_OVERLAY } from '../palette';
import type { PlantKind, ZonePick } from '../protocol';
import { type GarageKind, RoadClass, SchoolKind, WaterKind, Zone } from '../protocol';
import type { QuarterKind } from '../protocol-quarter';
import type { ParkKind } from '../protocol-services';
import { BUS_HINT } from './bus-buttons';
import { DISTRICTS } from './district-items';
import type { IconName } from './icons';
import { DESIGN_ROAD } from './own-roads';
import { PARK_ITEMS } from './park-items';
import { PARKING_ITEMS } from './parking-items';
import { PLANT_ITEMS } from './plant-items';
import { QUARTERS } from './quarter-items';
import { ROAD_OPTIONS, type RoadMode } from './road-options';
import { ZONE_PICKS } from './zone-words';

export type { RoadMode };

/** What an item switches on. */
export type Tool =
  | { kind: 'road'; roadClass: RoadClass }
  | { kind: 'zone'; zone: Zone }
  | { kind: 'plant'; plant: PlantKind }
  | { kind: 'line' }
  | { kind: 'water'; water: WaterKind }
  | { kind: 'crosswalk' }
  | { kind: 'park'; park: ParkKind }
  | { kind: 'station' }
  | { kind: 'school'; school: SchoolKind }
  | { kind: 'garage'; garage: GarageKind }
  /** Draws a bus line stop by stop (ADR 0069). */
  | { kind: 'stop' }
  /** Adds a station to the railway (ADR 0120). */
  | { kind: 'railStation' }
  /** Lays out the land inside an outline (ADR 0108). */
  | { kind: 'quarter'; quarter: QuarterKind }
  /** Draws a district block by block (ADR 0099). */
  | { kind: 'district'; mode: DistrictMode }
  /** Opens the screen for composing a road (`road-designer.ts`). */
  | { kind: 'design' }
  | { kind: 'bulldoze' };

/** What an option changes on the tool in use. */
export type OptionAction =
  | { kind: 'roadMode'; mode: RoadMode }
  | { kind: 'snap'; flag: number }
  | { kind: 'gridCell'; cell: number }
  | { kind: 'zonePick'; pick: ZonePick }
  | { kind: 'quarter'; act: 'another' | 'grow' | 'build' };

/** A model drawn as an item's picture or a category's icon (`pictures.ts`). */
export type Picture =
  | { kind: 'road'; roadClass: RoadClass }
  | { kind: 'zone'; zone: Zone }
  | { kind: 'quarter'; quarter: QuarterKind }
  | { kind: 'plant'; plant: PlantKind }
  | { kind: 'line' }
  | { kind: 'water'; water: WaterKind }
  | { kind: 'crosswalk' }
  | { kind: 'park'; park: ParkKind }
  | { kind: 'station' }
  | { kind: 'school'; school: SchoolKind }
  | { kind: 'stop' }
  | { kind: 'railStation' }
  | { kind: 'bus' }
  | {
      kind: 'icon';
      name:
        | 'roads'
        | 'design'
        | 'zones'
        | 'quarters'
        | 'power'
        | 'water'
        | 'bulldoze'
        | 'eraser'
        | 'district'
        | 'district-erase';
    };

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
  /** Items sharing a group stand together on the board; screen readers hear its name. */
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
  /** ID in index.html of the button whose board starts these tools, if not one of the menu's own:
   * such a category has no button on the bar, only a strip and its names in Find. */
  home?: string;
  /** Stands each group in two rows under its name, for a board with many of one thing. */
  named?: boolean;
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

export const CATEGORIES: Category[] = [
  {
    id: 'roads',
    label: 'Roads',
    tip: 'Streets, main roads, custom designs, and parking lots and garages',
    icon: { kind: 'icon', name: 'roads' },
    figure: 'parking',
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
      ...PARKING_ITEMS,
      // Last, as the player's own designs join it and may need a row of their own.
      DESIGN_ROAD,
    ],
    options: ROAD_OPTIONS,
  },
  {
    id: 'zones',
    label: 'Zones',
    tip: 'Paint where homes, shops, offices and industry may grow',
    options: ZONE_PICKS,
    icon: { kind: 'icon', name: 'zones' },
    items: [
      zone(
        'Homes',
        'houses',
        'Houses',
        Zone.ResidentialLow,
        'Z',
        `One family in each, with a garden all round, and it stays that way.\n+ Many families want nothing else. Needs no piped water\n− Room for few people`,
      ),
      zone(
        'Homes',
        'homes',
        'Homes of any size',
        Zone.Homes,
        'Z twice',
        `Houses first. Near jobs and shops they give way to townhouses and apartments as the town runs short of homes, and small shops open on the busiest corners.\n+ Houses far more people where they want to live\n− Families who want a house of their own look elsewhere, and apartments need piped water`,
      ),
      zone(
        'Shops',
        'small-shops',
        'Small shops',
        Zone.CommercialLow,
        'X',
        `Small shops, and it stays that way. They make the land around them worth more.\n+ Need no piped water\n− Few jobs`,
      ),
      zone(
        'Shops',
        'shops',
        'Shops of any size',
        Zone.Shops,
        'X twice',
        `Small shops first, on the busiest lots. Where many people pass or in the middle of town they give way to stores as it runs short of shops.\n+ A block of stores has about four times the jobs of small shops\n− Stores need piped water, and prefer staff who finished primary school`,
      ),
      zone(
        'Shops',
        'mixed-use',
        'Allow mixed use',
        Zone.HomesMixed,
        'X 3 times',
        `Goes over homes or shops of any size. Near the middle of town shops get flats above them, and some homes make way for shops with flats, one size at a time.\n+ Shops within a short walk, on the same land\n− Needs piped water. Zone the land as homes or shops again to take it back`,
      ),
      zone(
        'Offices and industry',
        'offices',
        'Offices',
        Zone.Office,
        'J',
        `Clean work, busiest at rush hour. Low at the edge of town and taller in the middle, where they grow with it.\n+ The most jobs on the least land\n− Sell nothing, need piped water, and prefer staff who finished high school`,
      ),
      zone(
        'Offices and industry',
        'light-industry',
        'Light industry',
        Zone.IndustrialLow,
        'C',
        `Workshops, and it stays that way. Keep homes away: they foul the air.\n+ Needs no piped water, and burns less often than factories\n− A third of the jobs of factories`,
      ),
      zone(
        'Offices and industry',
        'industry',
        'Industry of any size',
        Zone.Industry,
        'C twice',
        `Workshops first. Large lots away from the middle of town give way to factories as it runs short of work.\n+ Factories have three times the jobs, for half the dirt per job\n− They need piped water, foul the air more and burn most often`,
      ),
      zone(
        'Farming',
        'agriculture',
        'Agriculture',
        Zone.Agriculture,
        '',
        'Work whole fields for jobs and goods. Gold marks prepared fields, green marks farms and blue marks protected land.\n+ Farms supply shops without factory smoke\n− A new farm needs a road nearby',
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
  QUARTERS,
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
    tip: 'Crosswalks, fire stations, schools, parks and plazas',
    icon: { kind: 'station' },
    figure: 'fire',
    items: [
      {
        id: 'crosswalk',
        group: 'Safety',
        label: 'Crosswalk',
        tip: 'Push-button pedestrian signal between junctions.\n+ Lets people cross near their door\n− Stops traffic when someone calls',
        picture: { kind: 'crosswalk' },
        tool: { kind: 'crosswalk' },
      },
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
      ...PARK_ITEMS,
    ],
  },
  {
    id: 'transit',
    label: 'Transit',
    tip: 'Bus lines and railway stations',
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
      {
        id: 'rail-station',
        group: 'Railway',
        label: 'Station',
        tip: 'Another stop on the railway. Residents ride between stations, and trains of the town’s own can be added on its card.\n− Trains close the level crossings',
        picture: { kind: 'railStation' },
        tool: { kind: 'railStation' },
      },
    ],
  },
  DISTRICTS,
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
  tip: 'Remove a road, building, plant, power line, pump, water tower, fire station, school, park, crosswalk, bus stop or ruins.',
  key: 'B',
  picture: { kind: 'icon', name: 'bulldoze' },
  tool: { kind: 'bulldoze' },
};
