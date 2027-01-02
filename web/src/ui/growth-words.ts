// What developers say of a growth area (ADR 0119).
import {
  type GrowthArea,
  type GrowthProposal,
  GrowthReason,
  GrowthWait,
  Strain,
} from '../protocol.ts';
import { dollars, fmt } from './figures.ts';
import type { IconName } from './icons';
import { QUARTERS } from './quarter-items.ts';

export const REASON_ICONS: Record<GrowthReason, IconName> = {
  [GrowthReason.Homes]: 'home',
  [GrowthReason.Shops]: 'shop',
  [GrowthReason.Industry]: 'work',
  [GrowthReason.Offices]: 'work',
  [GrowthReason.Streets]: 'grid',
};

const TITLES: Record<GrowthReason, string> = {
  [GrowthReason.Homes]: 'Room for more homes?',
  [GrowthReason.Shops]: 'Room for more shops?',
  [GrowthReason.Industry]: 'Room for industry?',
  [GrowthReason.Offices]: 'Room for offices?',
  [GrowthReason.Streets]: 'Finish these streets?',
};

const WAITS: Record<GrowthWait, string> = {
  [GrowthWait.None]: 'Looking for the next block',
  [GrowthWait.Demand]: 'Nobody needs more buildings of this kind yet',
  [GrowthWait.Lots]: 'Filling the lots that are still empty',
  [GrowthWait.Pause]: 'Developers will be back with another proposal',
};

const STRAINS: [number, string][] = [
  [Strain.Power, 'The town has no power to spare for it.'],
  [Strain.Water, 'The town has no water to spare for it.'],
  [Strain.Seats, 'There are not enough primary school seats for its children.'],
  [Strain.Fire, 'No fire station reaches it.'],
];

/** `Winding suburb`. */
export const areaName = ({ kind }: Pick<GrowthArea, 'kind'>): string =>
  QUARTERS.items.find((i) => i.tool.kind === 'quarter' && i.tool.quarter === kind)?.label ?? '';

export const growthTitle = (a: GrowthArea) =>
  a.proposal ? TITLES[a.proposal.reason] : areaName(a);

/** `Neighborhood: 13 blocks to go`, without the name where the title has it. A plan made again leaves out
 * what is built, so those to come are all that can be counted. */
export function areaText(a: GrowthArea): string {
  const left = a.blocks - a.done;
  const text = left ? `${fmt(left)} ${left === 1 ? 'block' : 'blocks'} to go` : 'Nearly done';
  return a.proposal ? `${areaName(a)}: ${text}` : text;
}

export const waitText = (a: GrowthArea) =>
  a.steady && a.wait === GrowthWait.Pause
    ? 'Developers will start another block soon'
    : WAITS[a.wait];

/** Why developers ask. */
export function reasonText({ reason, wanted }: GrowthProposal): string {
  const n = fmt(wanted);
  if (reason === GrowthReason.Homes)
    return `${n} ${wanted === 1 ? 'person is' : 'people are'} looking for a home`;
  if (reason === GrowthReason.Streets) return 'The blocks are built; these streets join them up';
  const what = { 1: 'shops', 2: 'industry', 3: 'offices' }[reason];
  return `The town could use ${n} more ${wanted === 1 ? 'job' : 'jobs'} in ${what}`;
}

/** `210 m of street and land for about 9 houses`. */
export function planText({ length, lots }: GrowthProposal): string {
  const metres = Math.round(length / 10) * 10;
  const street = metres ? `${fmt(metres)} m of street` : 'No new street';
  return lots
    ? `${street}, and land for about ${fmt(lots)} ${lots === 1 ? 'house' : 'houses'}`
    : street;
}

export const costText = ({ cost, affordable }: GrowthProposal) =>
  cost === 0
    ? 'Costs the town nothing'
    : `${affordable ? '' : 'Not enough money: '}${dollars(cost)}`;

export const strainTexts = ({ strain }: GrowthProposal) =>
  STRAINS.filter(([bit]) => strain & bit).map(([, text]) => text);

/** What is against it; for a steady area, why it asks. */
export function againstTexts(a: GrowthArea, reserve: number): string[] {
  if (!a.proposal) return [];
  const keep = a.steady && a.proposal.affordable && !a.proposal.leavesReserve;
  return [
    ...(keep ? [`It would leave the town less than ${dollars(reserve)}.`] : []),
    ...strainTexts(a.proposal),
  ];
}

const STOPS: [number, string][] = [
  [Strain.Power, 'not enough power'],
  [Strain.Water, 'not enough water'],
  [Strain.Seats, 'not enough school seats'],
  [Strain.Fire, 'no fire station near'],
];

/** The sign of an area that asks: for a steady one, what stops it. */
export function askText(a: GrowthArea, p: GrowthProposal): string {
  const short = STOPS.find(([bit]) => p.strain & bit)?.[1];
  const stop = p.leavesReserve ? short : 'it would use money you keep';
  return `${areaName(a)}: ${(a.steady && stop) || reasonText(p)}`;
}

/** `Today: 4 blocks for $5,200`, or yesterday's while today has none. */
export function builtText({ steady }: GrowthArea): string {
  if (!steady) return '';
  const [day, { blocks, cost }] = steady.today.blocks
    ? ['Today', steady.today]
    : ['Yesterday', steady.yesterday];
  if (!blocks) return 'Nothing built by itself lately';
  return `${day}: ${fmt(blocks)} ${blocks === 1 ? 'block' : 'blocks'} for ${dollars(cost)}`;
}

/** What steady areas may be told to leave the town. */
const RESERVES = [0, 5_000, 10_000, 20_000, 50_000, 100_000, 200_000, 500_000, 1_000_000];

/** The next reserve down or up; the same at either end. */
export const nextReserve = (now: number, way: -1 | 1): number =>
  (way < 0 ? RESERVES.filter((r) => r < now).at(-1) : RESERVES.find((r) => r > now)) ?? now;
