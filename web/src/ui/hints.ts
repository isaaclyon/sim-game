// What the build strip's line of words says while a tool is in use (`hint-line.ts`).
import {
  LandRefusal,
  type PlantPrice,
  type Preset,
  type Price,
  type Prices,
  RoadClass,
} from '../protocol';
import { designOf, isDesign, lookOf } from '../road-designs';
import { BUS_HINT } from './bus-buttons';
import type { Tool } from './catalog';
import { cents, dollars, fmt } from './figures';
import { plantFacts, plantWords } from './plant-words';

/** The sim's quote for the previewed road (ADR 0036), and how many existing roads it would
 * change to the drawn class (ADR 0048) and buildings it would cut off by car (ADR 0066). */
export type Quote = {
  cost: number | null;
  affordable: boolean;
  changes?: number;
  cutOff?: number;
  clearance?: number;
  crosswalksLost?: number;
  /** What a grid leaves roads out for (ADR 0085). */
  around?: string;
  /** Dollars of `cost` that go into bridges (ADR 0074). */
  bridge?: number;
  /** Dollars taken off it for old lanes, field edges and crossings (ADR 0113). */
  saved?: number;
} | null;

/** Why the land refuses a road, for the sign by the cursor. */
export const LAND_REFUSALS: Record<LandRefusal, string> = {
  [LandRefusal.None]: '',
  [LandRefusal.End]: 'A road cannot end over the water',
  [LandRefusal.Bend]: 'A bridge must be straight',
  [LandRefusal.Junction]: 'No junctions on a bridge',
  [LandRefusal.OffMap]: 'Off the edge of the map',
  [LandRefusal.Cliff]: 'Too steep — cannot build on a cliff',
  [LandRefusal.Railway]: 'Roads may only cross the railway straight, away from junctions',
};

/** What each road class is called on signs. */
const ROAD_NAMES: Record<Preset, string> = {
  [RoadClass.Street]: 'Street',
  [RoadClass.Main]: 'Main road',
  [RoadClass.Alley]: 'Alley',
  [RoadClass.TreeLined]: 'Tree-lined street',
  [RoadClass.OneWay]: 'One-way street',
  [RoadClass.OneWayBack]: 'One-way street',
  [RoadClass.Pedestrian]: 'Pedestrian street',
  [RoadClass.BikeLanes]: 'Street with bike lanes',
  [RoadClass.BusLanes]: 'Bus lane road',
};
export const roadName = (road: RoadClass): string =>
  designOf(road)?.name ?? ROAD_NAMES[road as Preset] ?? 'Road';
/** The same inside a sentence; the player's own names keep their capitals. */
const roadInText = (road: RoadClass) =>
  isDesign(road) ? `“${roadName(road)}”` : roadName(road).toLowerCase();
/** Giving a road this class again turns it round, as its two directions differ. */
const turns = (road: RoadClass) => road === RoadClass.OneWay || !!lookOf(road)?.uneven;

/** Names the roads a draft would change to its class; drawing a main road only upgrades. */
function changeText(quote: Quote, road: RoadClass) {
  const n = quote?.changes ?? 0;
  if (!n) return '';
  const roads = n === 1 ? '1 road' : `${n} roads`;
  const verb = road === RoadClass.Main ? 'Upgrades' : 'Changes';
  return `${verb} ${roads} to ${roadInText(road)}.`;
}

/** The price alone, for the sign by the cursor: `$1,280`, or that the city is short. */
export function quoteText(quote: Quote) {
  if (!quote || quote.cost === null) return '';
  return quote.affordable ? dollars(quote.cost) : `Not enough money: ${dollars(quote.cost)}`;
}

/** What of the price is the bridge's. */
export const bridgeText = (quote: Quote) =>
  quote?.bridge ? `${dollars(quote.bridge)} of it for the bridge` : '';

/** What following the old lanes and field edges saves. */
export const savedText = (quote: Quote) =>
  quote?.saved ? `Saves ${dollars(quote.saved)} along old lanes` : '';

/** The refusal code of roads left too short for the junctions at their ends (ADR 0091). */
const SHORT = -6;

/** Why a road is refused, if a placed piece is in its way: they stay put (ADR 0079, 0085). */
export function blocked(quote: { clearance?: number } | null) {
  if (quote?.clearance === SHORT) return 'Too little room between junctions for a road this wide';
  const piece = [
    '',
    'power plant or battery',
    'pump or tower',
    'fire station',
    'school',
    'public space',
    '', // SHORT, above.
    'parking lot or garage',
    'railway station',
  ][-(quote?.clearance ?? 0)];
  return piece ? `A ${piece} is in the way` : '';
}

/** What a grid leaves roads out for: the pieces' packed `clearance`, one or several. */
export function aroundText(clearance: Float32Array) {
  if (clearance[0] === SHORT) return `${blocked({ clearance: SHORT })}. Make the blocks longer.`;
  const n = roadCount(clearance.subarray(1));
  const one = blocked({ clearance: clearance[0] });
  const why = n === 1 ? one[0].toLowerCase() + one.slice(1) : `${n} placed sites are in the way`;
  return `Leaves out roads: ${why}.`;
}

/** How many shapes `[n, x0, y0, …]` per shape lists. */
export function roadCount(shapes: Float32Array) {
  let count = 0;
  for (let i = 0; i < shapes.length; i += 1 + 2 * shapes[i]) count++;
  return count;
}

/** A crossing is the only one-point footprint in a demolition list (ADR 0088). */
export function losses(list?: Float32Array | null) {
  if (!list?.length) return {};
  let crossings = 0;
  for (let i = 1; i < list.length; i += 1 + 2 * list[i]) if (list[i] === 1) crossings++;
  return { clearance: list[0] - crossings, crosswalksLost: crossings };
}
export const demolitionText = (gone: number) =>
  gone > 0 ? `Demolishes ${gone} building${gone === 1 ? '' : 's'}` : '';

/** Changes worth a warning diamond even when the road can be built. */
export function roadWarning(quote: Quote) {
  const gone = quote?.clearance ?? 0;
  const n = quote?.cutOff ?? 0;
  return [
    demolitionText(gone),
    quote?.crosswalksLost
      ? `Removes ${quote.crosswalksLost} crosswalk${quote.crosswalksLost === 1 ? '' : 's'}`
      : '',
    n ? `${n === 1 ? '1 building' : `${n} buildings`} would have no way in or out by car` : '',
  ]
    .filter(Boolean)
    .join('. ');
}

const STAGES = {
  start: 'Click the road start.',
  control: 'Click the bend control point, then the road end.',
  end: 'Click the road end.',
  parallel: 'Move beside an existing road to choose the side, then click to build.',
  culdesacStart: 'Click where the cul-de-sac leaves a road.',
  culdesacEnd: 'Move out for the turning circle, then click to build.',
  crescentStart: 'Click on a road where the crescent sits.',
  crescentEnd: 'Pull out to set the arch depth and side, then click to build.',
  gridStart: 'Click where the grid starts.',
  edge: 'Click the end of the first edge to set the angle.',
  area: 'Move to stretch the grid in whole blocks, then click to build.',
};

/** A hint: what the player should know now, and how to use the tool, for those new to it. */
export type Hint = [news: string, how: string];

/** Help for the road and bulldoze tools. Prices and warnings are on the sign by the cursor. */
export function roadHelp(
  tool:
    | 'straight'
    | 'curve'
    | 'continuous'
    | 'parallel'
    | 'culdesac'
    | 'crescent'
    | 'grid'
    | 'upgrade'
    | 'bulldoze',
  stage: keyof typeof STAGES,
  road: RoadClass,
  refused: 'shape' | 'money' | null,
  quote: Quote,
  land: LandRefusal = LandRefusal.None,
): Hint {
  if (tool === 'bulldoze') return ['', 'Click a highlighted road, building or power piece.'];
  if (tool === 'upgrade') {
    const again = turns(road) ? ', again to turn it round' : '';
    return [
      '',
      `Click a road to make it ${isDesign(road) ? '' : 'a '}${roadInText(road)}${again}.`,
    ];
  }
  // The sign by the cursor already says what the river refuses.
  const problem = land
    ? ''
    : tool === 'continuous'
      ? 'Cannot build here. Move the end ahead, away from overlaps or short joins.'
      : tool === 'parallel'
        ? 'No road in reach, or the offset road does not fit here.'
        : tool === 'culdesac'
          ? 'Pull farther out for room to fit the turning circle.'
          : tool === 'crescent'
            ? 'Pull farther out from the road for the crescent to fit.'
            : tool === 'grid'
              ? 'Nothing to build here. Move the grid off the roads in its way.'
              : 'Cannot build here. Move the end away from overlaps or short joins.';
  const reason = blocked(quote);
  const news = { shape: reason ? `${reason}.` : problem, money: `${quoteText(quote)}.` };
  return [
    refused ? news[refused] : (quote?.around ?? changeText(quote, road)),
    `${STAGES[stage]} Shift places freely.`,
  ];
}

/** Dollars with cents only where there are any: `$4`, `$0.04`. */
const rate = (n: number) => (Number.isInteger(n) ? dollars(n) : cents(100 * n));

/** What an item costs, for its card on the board: `$4,000`, or `$4 a metre`. */
export const tagText = (price: Price) =>
  price.perMetre ? `${rate(price.cost)} a metre` : dollars(price.cost);

/** What an item costs, for its tooltip: build cost and upkeep; null for roads and
 * zones, whose cost depends on what is drawn. */
export function priceText(price: Price | null, tool?: Tool) {
  if (price === null) return null;
  if (tool?.kind === 'stop')
    return `Costs ${dollars(price.cost)} a stop, and ${dollars(price.upkeep)} an hour for a new line’s two buses.`;
  if (price.perMetre)
    return `Costs ${rate(price.cost)} a metre to build and ${rate(price.upkeep)} a metre an hour to keep.`;
  const facts = supplyText(price);
  return `Costs ${dollars(price.cost)} to build and ${dollars(price.upkeep)} an hour to keep.${facts}`;
}

function supplyText(price: Price) {
  if (price.pump)
    return ` Gives ${fmt(price.pump.inland)} on clean ground, ${fmt(price.pump.river)} by the river.`;
  if (price.towerCapacity) return ` Holds up to ${fmt(price.towerCapacity)} units of water.`;
  return 'capacity' in price ? ` ${plantWords(price as PlantPrice)}` : '';
}

/** The price of what an item builds; see `priceText`. */
export function itemPrice(prices: Prices, tool: Tool): Price | null {
  switch (tool.kind) {
    case 'plant':
      return prices.plants[tool.plant];
    case 'water':
      return prices.water[tool.water];
    case 'station':
      return prices.station;
    case 'crosswalk':
      return prices.crosswalk;
    case 'park':
      return prices.parks?.[tool.park] ?? null;
    case 'school':
      return prices.schools[tool.school];
    case 'stop':
      return prices.stop;
    case 'railStation':
      return prices.railStation;
    case 'line':
      return prices.line;
    default:
      return null;
  }
}

/** `510 seats`. */
export const seatsText = (seats: number) => `${fmt(seats)} seats`;

/** What an item gives for its price: a school's seats, a plant's power; empty for the rest. */
export function givesText(price: Price) {
  if (price.seats) return seatsText(price.seats);
  return 'capacity' in price ? plantFacts(price as PlantPrice) : '';
}

/** What to know about an item before placing it, for the strip: `$4,000, then $180 an hour`. */
export function factsText(price: Price | null, tool: Tool | null) {
  if (price === null) return '';
  if (tool?.kind === 'stop')
    return `${dollars(price.cost)} a stop, ${dollars(price.upkeep)} an hour a line`;
  if (price.perMetre)
    return `${rate(price.cost)} a metre, then ${rate(price.upkeep)} a metre an hour`;
  const cost = `${dollars(price.cost)}, then ${dollars(price.upkeep)} an hour`;
  const gives = givesText(price);
  return gives ? `${gives}. ${cost}` : cost;
}

/** Says so when the city cannot pay for a placement; its price is beside its name. */
export function shortText(name: string, price: Price | undefined, affordable: boolean) {
  if (affordable || !price) return '';
  return `Not enough money: a ${name.toLowerCase()} costs ${dollars(price.cost)}.`;
}

/** What makes a pump's spot better or worse than most; nothing to say about the rest. */
export function pumpText(output: number, inland: number | undefined): string {
  if (!output || !inland || output === inland) return '';
  const gives = `gives ${fmt(output)} water`;
  return output > inland
    ? `By the river: ${gives}, not ${fmt(inland)}.`
    : `Dirty ground: ${gives}.`;
}

/** What a bus line is called: the sim counts from 0. */
export const lineName = (line: number) => `Line ${line + 1}`;

/** Help for the bus line tool: `line` is the one being drawn, and `joins` one whose stop is
 * under the cursor. */
export function stopHelp(
  line: string | null,
  joins: string | null,
  price: Price | undefined,
  affordable: boolean,
): Hint {
  if (joins) return [`Adds stops to ${joins.toLowerCase()}.`, 'Click its stop.'];
  const short = shortText('Bus stop', price, affordable);
  if (line) return [short || `${line}.`, BUS_HINT];
  return [short, 'Click beside a road to start a loop, or on a stop to extend its line.'];
}

/** Why a locked tool cannot be used yet (ADR 0059): it waits for the town. */
export function lockedText(needed: number): string {
  const more =
    needed === 1 ? '1 more resident' : `${needed.toLocaleString('en-US')} more residents`;
  return `Unlocks in the town era, ${more} needed.`;
}
