// The one-line hint in the build menu's options row, shown while a tool is in use.
import { type PlantPrice, type Price, type Prices, RoadClass, Zone } from '../protocol';
import type { Tool } from './catalog';
import { dollars } from './figures';
import { plantWords } from './plant-words';

/** The sim's quote for the previewed road (ADR 0036), and how many existing roads it would
 * change to the drawn class (ADR 0048) and buildings it would cut off by car (ADR 0066). */
export type Quote = {
  cost: number | null;
  affordable: boolean;
  changes?: number;
  cutOff?: number;
} | null;

/** What each road class is called on signs. */
export const ROAD_NAMES: Record<RoadClass, string> = {
  [RoadClass.Street]: 'Street',
  [RoadClass.Main]: 'Main road',
  [RoadClass.Alley]: 'Alley',
  [RoadClass.TreeLined]: 'Tree-lined street',
  [RoadClass.OneWay]: 'One-way street',
  [RoadClass.OneWayBack]: 'One-way street',
  [RoadClass.Pedestrian]: 'Pedestrian street',
  [RoadClass.BikeLanes]: 'Street with bike lanes',
};

/** Names the roads a draft would change to its class; drawing a main road only upgrades. */
function changeText(quote: Quote, road: RoadClass) {
  const n = quote?.changes ?? 0;
  if (!n) return '';
  const roads = n === 1 ? '1 road' : `${n} roads`;
  const verb = road === RoadClass.Main ? 'Upgrades' : 'Changes';
  return `${verb} ${roads} to ${ROAD_NAMES[road].toLowerCase()}. `;
}

/** The price alone, for the sign by the cursor: `$1,280`, or that the city is short. */
export function quoteText(quote: Quote) {
  if (!quote || quote.cost === null) return '';
  return quote.affordable ? dollars(quote.cost) : `Not enough money: ${dollars(quote.cost)}`;
}

/** Warns that a one-way street would strand buildings; it can be built all the same. */
export function cutOffText(quote: Quote) {
  const n = quote?.cutOff ?? 0;
  if (!n) return '';
  return `${n === 1 ? '1 building' : `${n} buildings`} would have no way in or out by car`;
}

function costText(quote: Quote) {
  if (!quote || quote.cost === null) return '';
  return quote.affordable
    ? `Costs ${dollars(quote.cost)}. `
    : `Not enough money: costs ${dollars(quote.cost)}. `;
}

const STAGES = {
  start: 'Click the road start.',
  control: 'Click the bend control point, then the road end.',
  end: 'Click the road end.',
  gridStart: 'Click where the grid starts.',
  edge: 'Click the end of the first edge to set the angle.',
  area: 'Move to stretch the grid in whole blocks, then click to build.',
};

/** Help for the road and bulldoze tools; empty when neither is active. */
export function roadHelpText(
  tool: 'straight' | 'curve' | 'continuous' | 'grid' | 'upgrade' | 'bulldoze' | null,
  stage: keyof typeof STAGES,
  building: boolean,
  road: RoadClass,
  refused: boolean,
  quote: Quote,
) {
  if (tool === 'bulldoze')
    return 'Click a highlighted road, building or power piece to remove it. Esc or right-click cancels.';
  if (!tool) return '';
  const cutOff = cutOffText(quote);
  const warning = cutOff && `${cutOff}. `;
  if (tool === 'upgrade')
    return `${warning}${costText(quote)}Click a road to make it a ${ROAD_NAMES[road].toLowerCase()}${road === RoadClass.OneWay ? ', again to turn it round' : ''}. Esc or right-click cancels.`;
  if (building) return tool === 'grid' ? 'Building grid…' : 'Building road…';
  const problem = refused
    ? tool === 'continuous'
      ? 'Cannot build here. Move the end ahead, away from overlaps or short joins. '
      : tool === 'grid'
        ? 'Nothing to build here. Move the grid off the roads in its way. '
        : 'Cannot build here. Move the end away from overlaps or short joins. '
    : `${warning}${changeText(quote, road)}${costText(quote)}`;
  // The plain street goes without saying.
  const name = road === RoadClass.Street ? '' : `${ROAD_NAMES[road]}. `;
  return `${name}${problem}${STAGES[stage]} Hold Shift to place freely. Esc or right-click cancels.`;
}

/** Help for the zone brushes; empty when none is active. */
export function zoneHelpText(zone: Zone | null) {
  if (zone === null) return '';
  if (zone === Zone.None)
    return 'Click a block or drag a rectangle to remove zoning. Esc or right-click stops.';
  return 'Click a block to fill it, or drag a rectangle to paint. Press the zone key again for the next kind. Esc or right-click stops.';
}

/** What an item costs, for its tooltip: build cost and upkeep, or Free; null for roads and
 * zones, whose cost depends on what is drawn. */
export function priceText(price: Price | 'free' | null, tool?: Tool) {
  if (price === null) return null;
  if (price === 'free') return 'Free.';
  if (tool?.kind === 'stop')
    return `Costs ${dollars(price.cost)} a stop, and ${dollars(price.upkeep)} an hour for a new line’s two buses.`;
  const facts = 'capacity' in price ? ` ${plantWords(price as PlantPrice)}` : '';
  return `Costs ${dollars(price.cost)} to build and ${dollars(price.upkeep)} an hour to keep.${facts}`;
}

/** The price of what an item builds; see `priceText`. */
export function itemPrice(prices: Prices, tool: Tool): Price | 'free' | null {
  switch (tool.kind) {
    case 'plant':
      return prices.plants[tool.plant];
    case 'water':
      return prices.water[tool.water];
    case 'station':
      return prices.station;
    case 'school':
      return prices.schools[tool.school];
    case 'stop':
      return prices.stop;
    case 'line':
      return 'free';
    default:
      return null;
  }
}

/** The start of a placement tool's hint: its name and price, or that the city cannot pay. */
export function placeText(name: string, price: Price | undefined, affordable: boolean) {
  if (!price) return `${name}:`;
  if (!affordable) return `Not enough money: a ${name.toLowerCase()} costs ${dollars(price.cost)}.`;
  return `${name}: ${dollars(price.cost)}, then ${dollars(price.upkeep)} an hour.`;
}

/** What a bus line is called: the sim counts from 0. */
export const lineName = (line: number) => `Line ${line + 1}`;

/** Help for the bus line tool: `line` is the one being drawn, and `joins` one whose stop is
 * under the cursor. */
export function stopHelpText(
  line: string | null,
  joins: string | null,
  price: Price | undefined,
  affordable: boolean,
) {
  if (joins) return `Click to add stops to ${joins.toLowerCase()}. Esc stops.`;
  if (!affordable && price) return `Not enough money: a bus stop costs ${dollars(price.cost)}.`;
  const cost = price ? `${dollars(price.cost)} a stop. ` : '';
  if (line)
    return `${line}: ${cost}Click beside a road for its next stop. Right-click ends the line, Esc stops.`;
  return `New bus line: ${cost}Click beside a road for its first stop, or on a stop to add to its line. Esc stops.`;
}

/** Why a locked tool cannot be used yet (ADR 0059): it waits for the town. */
export function lockedText(needed: number): string {
  const more =
    needed === 1 ? '1 more resident' : `${needed.toLocaleString('en-US')} more residents`;
  return `Unlocks in the town era, ${more} needed.`;
}
