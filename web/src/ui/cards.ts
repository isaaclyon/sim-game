// What the inspector card says about one citizen or building (ADR 0022, 0029, 0061), from the
// sim's answer. Counts describe residency or assigned jobs, never physical attendance.
import {
  type Budget,
  type Building,
  BusLeg,
  type BusLine,
  type Citizen,
  type Footfall,
  type Goods,
  type Place,
  Site,
  type Station,
  Zone,
} from '../protocol';
import { COMPLAINT_WORDS, cents, fmt, moodText } from './figures';
import { lineName } from './hints';
import type { IconName } from './icons';

export interface PersonRow {
  id: number;
  name: string;
  doing: string;
  icon: IconName;
  warn: boolean;
}
export interface TripPlate {
  doing: string;
  left: string;
  from: string;
  to: string;
  done: number;
  icon: IconName;
}
export interface Reach {
  name: string;
  /** Its name after "No". */
  none: string;
  icon: IconName;
  has: boolean;
}
export interface Card {
  title: string;
  sub: string;
  /** Something wrong, in yellow. */
  alert: string | null;
  trip: TripPlate | null;
  people: PersonRow[];
  /** How many more people than the rows show. */
  more: number;
  land: { words: string; value: string; reach: Reach[]; spoiled: string } | null;
  /** What the player gives it, with buttons for more and less. */
  budget: BudgetPlate | null;
  /** What a ride costs, on the card of a bus line. */
  fare?: FarePlate;
  facts: [string, string][];
}
export interface FarePlate {
  /** `$8 a ride`. */
  price: string;
  /** `$850 an hour from this line`. */
  income: string;
}
export interface BudgetPlate {
  /** `4 wings`. */
  words: string;
  /** What one is called, for the buttons. */
  unit: string;
  /** `$240 an hour`, and `$60 each`. */
  cost: string;
  each: string;
  units: number;
  min: number;
  max: number;
}

/** Words for a building by its original use, indexed by `Zone`. */
const PLACES = [
  'building',
  'house',
  'apartments',
  'corner shop',
  'store',
  'workshop',
  'factory',
  'primary school',
  'high school',
  'shop with flats above',
  'office',
  'townhouse',
  'public space',
  'building',
  'multi-family house',
  'small apartments',
];
export const place = (p: Place) => PLACES[p.zone] ?? 'building';
/** Where someone lives, as their card says it. */
const homeWords = (p: Place) =>
  p.zone === Zone.Mixed
    ? 'A flat over a shop'
    : `${p.zone === 2 || p.zone === Zone.WalkUp ? '' : 'A '}${place(p)}`;
export const capital = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);
const surname = (name: string) => name.split(' ').slice(1).join(' ');

/** What each `Activity` is travelling to do: home, work, shop, school, school run, a break. */
const GOING = ['home', 'to work', 'to the shops', 'to school', 'the children', 'out for a break'];

/** A park, plaza or playground: placed, so not among the zones people paint (ADR 0082). */
const PUBLIC_SPACE = 12;
const inPark = (p: Place | null) => p?.zone === PUBLIC_SPACE;
const going = (c: Citizen) =>
  c.activity === 2 && inPark(c.destination) ? 'to a public space' : GOING[c.activity];

/** `Driving home`, `At work`, `No school seat, home all day`. */
export function doing(c: Citizen): string {
  if (!c.resident) return 'Left town';
  if (c.riding) return `Riding ${GOING[c.activity]}, driven by family`;
  if (c.bus) {
    const leg =
      c.bus === BusLeg.Aboard ? 'On' : c.bus === BusLeg.Waiting ? 'Waiting for' : 'Walking to';
    return `${leg} the bus ${going(c)}`;
  }
  if (c.destination) {
    const how = c.onFoot
      ? 'Walking'
      : c.cycling
        ? 'Cycling'
        : c.driving
          ? 'Driving'
          : 'About to drive';
    return `${how} ${going(c)}`;
  }
  if (c.child && !c.school && c.activity === 0) return 'No school seat, home all day';
  const at = c.location ? place(c.location) : null;
  // Staying put, by `Activity`.
  return [
    'At home',
    at ? `At work, ${at}` : 'At work',
    inPark(c.location) ? 'Out in a public space' : 'Out shopping',
    'At school',
    'Waiting at the school door',
    'On a break from work',
  ][c.activity];
}

const SCHOOLING = [
  'never went to school',
  'finished primary school',
  'finished high school',
  'went to university',
];

function citizenSub(c: Citizen): string {
  if (!c.resident) return 'Left town';
  if (c.child) return `${c.age}, lives with family`;
  return [`${c.age}`, SCHOOLING[c.education], c.grewUp ? 'grew up here' : '']
    .filter(Boolean)
    .join(', ');
}

function trip(c: Citizen): TripPlate | null {
  // The bus goes round by other stops: how far along they are is not known.
  if (!c.resident || !c.destination || c.bus) return null;
  const minutes = c.trip?.minutesLeft ?? 0;
  const home = c.home?.building;
  const name = (p: Place | null) =>
    !p ? 'Nowhere' : p.building === home ? 'Home' : capital(place(p));
  return {
    doing: doing(c),
    left: !c.trip
      ? c.riding
        ? 'Other stops first'
        : 'Setting off'
      : minutes === 1
        ? '1 min left'
        : `${minutes} min left`,
    from: name(c.location),
    to: name(c.destination),
    done: c.trip?.done ?? 0,
    icon: c.onFoot ? 'walk' : c.cycling ? 'bike' : 'car',
  };
}

/** The way of going that `Citizen.quickerThan` names. */
const WAYS = ['', 'walking', 'cycling', 'driving'];

/** The card for a citizen: who they are, the trip they are on, then their life in town. */
export function citizenCard(c: Citizen): Card {
  const facts: [string, string][] = [];
  const under = trip(c);
  if (c.resident) {
    if (!under) facts.push(['Now', doing(c)]);
    if (c.bus) facts.push(['Bus', lineName(c.busLine)]);
    // What they expected when they set out: a jam can still prove them wrong.
    if (c.pricedOut) facts.push(['Why', 'Would have taken a free bus']);
    else if (c.quickerThan) facts.push(['Why', `Should be quicker than ${WAYS[c.quickerThan]}`]);
    facts.push(['Lives in', c.home ? homeWords(c.home) : 'none']);
    if (c.child) facts.push(['School', c.school ? capital(place(c.school)) : 'No seat']);
    else
      facts.push([
        'Works at',
        c.job ? `${c.job.zone === Zone.Office ? 'An' : 'A'} ${place(c.job)}` : 'No job',
      ]);
    if (c.commute > 0 && c.job) facts.push(['Usual commute', `${c.commute} min`]);
    facts.push(['Mood', moodText(c.mood)]);
    if (c.complaints.length)
      facts.push(['Bothered by', capital(c.complaints.map((k) => COMPLAINT_WORDS[k]).join(', '))]);
    if (c.wantsHome) facts.push(['Looking for', 'A home of their own']);
  }
  const alert = c.resident && c.child && !c.school ? 'No school has a seat in reach' : null;
  const nobody = { people: [], more: 0, land: null, budget: null };
  return { title: c.name, sub: citizenSub(c), alert, trip: under, ...nobody, facts };
}

/** `b`: the building whose card lists them, which needs no naming. */
const row = (c: Citizen, b: Building): PersonRow => ({
  id: c.id,
  name: `${c.name}, ${c.age}`,
  doing:
    !c.destination && c.location?.building === b.building
      ? doing({ ...c, location: null })
      : doing(c),
  icon: c.child ? 'school' : 'person',
  warn: c.child && !c.school,
});

const REACH: [number, Omit<Reach, 'has'>][] = [
  [Site.Shops, { name: 'Shops', none: 'shops', icon: 'shop' }],
  [Site.Fire, { name: 'Fire cover', none: 'fire cover', icon: 'flame' }],
  [Site.Primary, { name: 'Primary school', none: 'primary school', icon: 'school' }],
  [Site.High, { name: 'High school', none: 'high school', icon: 'school' }],
];
/** Shown only where it holds: a street without trees is nothing to fix. */
const TREES: Reach = { name: 'Street trees', none: 'street trees', icon: 'tree', has: true };
const ON_FOOT: Reach = { name: 'No cars', none: 'car-free street', icon: 'walk', has: true };
const PARK: Reach = { name: 'Public space', none: 'public space', icon: 'tree', has: true };
const RIVER: Reach = { name: 'By the river', none: 'river', icon: 'river', has: true };
const SEA: Reach = { name: 'By the sea', none: 'sea', icon: 'river', has: true };
const VIEW: Reach = { name: 'A view', none: 'view', icon: 'hill', has: true };
const SPOILERS: [number, string][] = [
  [Site.Air, 'dirty air'],
  [Site.Noise, 'noise'],
  [Site.Ground, 'dirty ground'],
];

function land(b: Building): Card['land'] {
  if (b.land === null) return null;
  const value = Math.round((b.land / 255) * 100);
  const words =
    value >= 80
      ? 'A sought-after spot'
      : value >= 60
        ? 'A good spot'
        : value >= 40
          ? 'A plain spot'
          : 'A poor spot';
  const harm = SPOILERS.filter(([bit]) => b.site & bit).map(([, word]) => word);
  return {
    words,
    value: `${value} of 100`,
    reach: [
      ...REACH.map(([bit, r]) => ({ ...r, has: (b.site & bit) !== 0 })),
      ...(b.site & Site.Trees ? [TREES] : []),
      ...(b.site & Site.OnFoot ? [ON_FOOT] : []),
      ...(b.site & Site.Park ? [PARK] : []),
      ...(b.site & Site.River ? [RIVER] : []),
      ...(b.site & Site.Sea ? [SEA] : []),
      ...(b.site & Site.View ? [VIEW] : []),
    ],
    spoiled: harm.length ? `Spoiled by ${harm.join(' and ')}` : '',
  };
}

const isHome = (zone: number) =>
  ([1, 2, Zone.Townhouse, Zone.Mixed, Zone.Plex, Zone.WalkUp] as number[]).includes(zone);

/** What a building may give way to (ADR 0109, 0110), by `Zone`. */
const NEXT: Record<number, string> = {
  0: 'something denser',
  [Zone.ResidentialLow]: 'a house',
  [Zone.CommercialLow]: 'a small shop',
  [Zone.ResidentialHigh]: 'apartments',
  [Zone.Townhouse]: 'townhouses',
  [Zone.Plex]: 'two to four homes',
  [Zone.WalkUp]: 'small apartments',
  [Zone.CommercialHigh]: 'a store',
  [Zone.IndustrialHigh]: 'a factory',
  [Zone.Office]: 'taller offices',
  [Zone.Mixed]: 'a shop with flats above',
};
/** Why a place, the town's demand or the zoning holds that back, for homes, shops, offices and industry. */
const HOLDS_BY_USE = {
  home: ['homes', 'Too far from jobs and shops for now', 'houses'],
  [Zone.CommercialHigh]: ['shops', 'Not busy or central enough for now', 'small shops'],
  [Zone.Office]: ['offices', 'Too far from the middle of town for now', 'offices'],
  [Zone.IndustrialHigh]: ['industry', 'Too close to the middle of town', 'light industry'],
};
/** What `next` waits for, by the sim's `Hold`. */
function hold(next: number, why: number): string {
  const use = next as keyof typeof HOLDS_BY_USE;
  const [kind, place, zoned] = HOLDS_BY_USE[use] ?? HOLDS_BY_USE.home;
  const words = [
    'Soon',
    '',
    `Zoned for ${zoned} only`,
    place,
    `The town has ${kind} enough for now`,
    'Too new to replace',
    'The people here have nowhere to go',
    'Once this is a town',
    'Needs more piped water',
    'The lot is too small',
    'Needs more power',
    'Builders are busy elsewhere',
  ];
  return words[why] ?? '';
}

/** What is wrong with a building, the worst first. */
function trouble(b: Building): string | null {
  if (b.closing && b.hold === 1) return `Making way for ${NEXT[b.next ?? 0]}`;
  if (b.closing) return 'Closing: takes nobody new';
  if (!b.watered) return 'No water: people leave after a day';
  if (!b.powered) return 'No power: nobody new moves in';
  if (b.goods?.short)
    return `${b.goods.sells ? 'Sold out' : 'Goods pile up'}: no tax until a truck gets here`;
  if (b.seats !== null && b.pupils !== null && b.pupils >= b.seats) {
    const room = b.budget && b.budget.units < b.budget.max;
    return `Full: more children need another ${room ? 'wing' : 'school'}`;
  }
  return null;
}

/** `The Marsh family`, or both families of a townhouse split into two homes. */
function townhouseTitle(b: Building): string {
  if (!b.occupied) return 'Empty townhouse';
  const names = [...new Set(b.people.map((c) => surname(c.name)))];
  if (b.people.length < b.occupied || names.length > 2) return 'Townhouse';
  return names.length === 1 ? `The ${names[0]} family` : `The ${names[0]} and ${names[1]} families`;
}

/** `The Moreno house` when everyone in it shares a name. */
function homeTitle(b: Building): string {
  if (b.zone === Zone.Mixed) return 'Flats over shops';
  if (b.zone === Zone.Townhouse) return townhouseTitle(b);
  if (b.zone === Zone.Plex) return 'Multi-family house';
  if (b.zone !== 1) return b.zone === Zone.WalkUp ? 'Small apartments' : 'Apartments';
  const names = new Set(b.people.map((c) => surname(c.name)));
  if (!b.occupied) return 'Empty house';
  return names.size === 1 && b.people.length === b.occupied
    ? `The ${[...names][0]} house`
    : 'House';
}

// The last cause can still show during recovery (ADR 0087).
const CONDITION = [
  'Ordinary: no lasting change',
  'Well kept: high land value',
  'Run-down: power cuts',
  'Run-down: water shortages',
  'Run-down: dirty air',
  'Run-down: noisy street',
  'Run-down: unhappy residents',
];

/** How a shop is supplied, or where industry's goods go (ADR 0106). */
function goodsFact(g: Goods): [string, string] {
  if (g.coming) return ['Goods', 'A truck is on its way'];
  if (g.sells)
    return ['Goods', ['Stocked to open', 'From industry in town', 'From out of town'][g.partner]];
  return [
    'Goods',
    ['First load in the making', 'To a shop in town', 'Sold out of town'][g.partner],
  ];
}

/** Who passes a shop, and whether it is on a corner or by a bus stop (ADR 0112). */
function passersFacts(f: Footfall): [string, string][] {
  const spot = [f.corner ? 'on a corner' : '', f.stop ? 'by a bus stop' : ''].filter(Boolean);
  return [
    ['Pass in a day', `${fmt(f.onFoot)} on foot, ${fmt(f.driving)} driving`],
    ...(spot.length ? [['Spot', capital(spot.join(', '))] as [string, string]] : []),
  ];
}

/** The card for a building: who is there, then what its spot and its people bring in. */
export function buildingCard(b: Building): Card {
  const home = isHome(b.zone);
  const free = b.capacity - b.occupied;
  const facts: [string, string][] = [];
  let sub: string;
  if (home) {
    const people = b.occupied === 1 ? '1 person' : `${fmt(b.occupied)} people`;
    sub = `${people}, ${free > 0 ? `room for ${fmt(free)} more` : 'full'}\n${CONDITION[b.condition ?? 0]}`;
  } else if (b.seats !== null && b.pupils !== null) {
    sub = `${fmt(b.pupils)} of ${fmt(b.seats)} seats taken`;
    facts.push(['Teachers', `${fmt(b.occupied)} of ${fmt(b.capacity)}`]);
  } else {
    const outside = b.commuters ? `\n${fmt(b.commuters)} by people from outside` : '';
    sub = `${fmt(b.occupied + b.commuters)} of ${fmt(b.capacity)} jobs filled${outside}`;
  }
  const mixed = b.zone === Zone.Mixed;
  if (mixed) facts.push(['Shop jobs filled', `${fmt(b.workers + b.commuters)} of ${fmt(b.jobs)}`]);
  if (b.next !== null)
    facts.push([
      'Could become',
      `${capital(b.next === b.zone && mixed ? 'more flats above' : NEXT[b.next])}. ${hold(b.next, b.hold ?? 0)}`.trimEnd(),
    ]);
  if (b.footfall) facts.push(...passersFacts(b.footfall));
  if (b.goods) facts.push(goodsFact(b.goods));
  facts.push(['Pays in tax', b.payers ? `${cents(b.taxCents)} an hour` : 'Nothing']);
  if (b.payers > 1) {
    const each = mixed ? 'Per adult or job' : home ? 'Per adult' : 'Per job';
    facts.push([each, cents(b.taxCents / b.payers)]);
  }
  return {
    title: home ? homeTitle(b) : capital(place(b)),
    sub,
    alert: trouble(b),
    trip: null,
    people: b.people.map((c) => row(c, b)),
    more: Math.max(0, b.occupied - b.people.length),
    land: land(b),
    budget: b.budget ? budget(b.budget, 'wing', 'wings') : null,
    facts,
  };
}

function budget(b: Budget, unit: string, units: string): BudgetPlate {
  return {
    words: `${b.units} ${b.units === 1 ? unit : units}`,
    unit,
    cost: `$${fmt(b.upkeep)} an hour`,
    each: `$${fmt(b.unitUpkeep)} each`,
    units: b.units,
    min: b.min,
    max: b.max,
  };
}

/** The card for a fire station: where its trucks are, and how many it is given. */
export function stationCard(s: Station): Card {
  const over = s.home + s.out - s.budget.units;
  const where = s.out ? `${fmt(s.home)} in, ${fmt(s.out)} out on a call` : 'All trucks in';
  return {
    title: 'Fire station',
    sub: where,
    alert: null,
    trip: null,
    people: [],
    more: 0,
    land: null,
    budget: budget(s.budget, 'truck', 'trucks'),
    facts: [
      ['Nearest station for', s.nearest === 1 ? '1 building' : `${fmt(s.nearest)} buildings`],
      ...(over > 0
        ? [
            ['Leaving', `${over} after ${over === 1 ? 'its call' : 'their calls'}`] as [
              string,
              string,
            ],
          ]
        : []),
    ],
  };
}

/** The card for the railway station (ADR 0118); `joined` once a street leads to its door. */
export function railwayCard(joined: boolean): Card {
  return {
    title: 'Railway station',
    sub: 'Here before the town, run by the state',
    alert: joined ? null : 'Lead a street to its door to bring people in',
    trip: null,
    people: [],
    more: 0,
    land: null,
    budget: null,
    facts: [
      ['Brings', 'New residents and commuters'],
      ['On foot, within', '600 m'],
    ],
  };
}

const minutes = (n: number) => `${fmt(Math.max(1, Math.round(n)))} min`;

/** The card for a bus line: who is using it, and how many buses it is given (ADR 0069). */
export function lineCard(l: BusLine): Card {
  const alert = l.runs
    ? null
    : l.stops < 2
      ? 'Needs a second stop before buses run'
      : 'No way for buses between its stops and back';
  const facts: [string, string][] = [
    ['Stops', fmt(l.stops)],
    ['Route', l.looping ? 'One-way loop' : 'Out and back'],
  ];
  if (l.runs) facts.push(['Once round', minutes(l.round)], ['A bus every', minutes(l.every)]);
  facts.push(['Got on today', fmt(l.today)], ['Yesterday', fmt(l.yesterday)]);
  return {
    title: `Bus ${lineName(l.line).toLowerCase()}`,
    sub: `${fmt(l.aboard)} aboard, ${fmt(l.waiting)} waiting`,
    alert,
    trip: null,
    people: [],
    more: 0,
    land: null,
    budget: budget(l.budget, 'bus', 'buses'),
    fare: {
      price: l.fares[l.fare] ? `$${l.fares[l.fare]} a ride` : 'Free to ride',
      income: l.fare
        ? `About $${fmt(l.fareIncome)} an hour from this line`
        : 'The city pays for it all',
    },
    facts,
  };
}
