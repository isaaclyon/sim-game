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
  [Strain.Water, 'Water is already short.'],
  [Strain.Seats, 'There are not enough primary school seats for its children.'],
  [Strain.Fire, 'No fire station reaches it.'],
];

/** `Winding suburb`. */
export const areaName = ({ kind }: Pick<GrowthArea, 'kind'>): string =>
  QUARTERS.items.find((i) => i.tool.kind === 'quarter' && i.tool.quarter === kind)?.label ?? '';

export const growthTitle = (a: GrowthArea) =>
  a.proposal ? TITLES[a.proposal.reason] : areaName(a);

/** `Neighborhood: 3 of 16 blocks built`, without the name where the title has it. */
export const areaText = (a: GrowthArea) =>
  `${a.proposal ? `${areaName(a)}: ` : ''}${fmt(a.done)} of ${fmt(a.blocks)} blocks built`;

export const waitText = (a: GrowthArea) => WAITS[a.wait];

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
