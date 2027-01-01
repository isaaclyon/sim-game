// What a request and its news say (ADR 0116).
import { Ask, ParkKind, type RequestNews, type ResidentRequest } from '../protocol.ts';
import { fmt } from './figures.ts';
import type { IconName } from './icons';

const PARKS: Record<ParkKind, string> = {
  [ParkKind.Pocket]: 'pocket park',
  [ParkKind.Park]: 'park',
  [ParkKind.Plaza]: 'plaza',
  [ParkKind.Playground]: 'playground',
  [ParkKind.Beach]: 'beach',
};
const SCHOOLS: Partial<Record<Ask, string>> = {
  [Ask.PrimarySchool]: 'primary school',
  [Ask.HighSchool]: 'high school',
};

/** `playground`, `high school`. */
export const thing = (ask: Ask, park: ParkKind) => SCHOOLS[ask] ?? PARKS[park];
export const requestIcon = (ask: Ask): IconName => (ask === Ask.Park ? 'tree' : 'school');

const people = (n: number) => `${fmt(n)} ${n === 1 ? 'person' : 'people'}`;
const children = (n: number) => `${fmt(n)} ${n === 1 ? 'child' : 'children'}`;

export function requestTitle(r: Pick<ResidentRequest, 'ask' | 'park'>): string {
  return `A ${thing(r.ask, r.park)}, please`;
}

/** `530 people have no park in walking reach`. */
export function requestText(r: Pick<ResidentRequest, 'ask' | 'count'>): string {
  const have = r.count === 1 ? 'has' : 'have';
  return r.ask === Ask.Park
    ? `${people(r.count)} ${have} no park in walking reach`
    : `${children(r.count)} ${have} no seat in a ${thing(r.ask, ParkKind.Pocket)}`;
}

/** What a spot would do: `Helps 530 people`, `Seats 180 of the 240 children`. */
export function helpText(ask: Ask, helped: number, count: number): string {
  if (ask === Ask.Park) return `In walking reach of ${people(helped)} without a park`;
  return helped >= count
    ? `Seats all ${children(count)}`
    : `Seats ${fmt(helped)} of the ${children(count)}`;
}

export const newsTitle = (ask: Ask) =>
  ask === Ask.Park ? 'They got their park' : `They got their ${thing(ask, ParkKind.Pocket)}`;

/** `121 of the 530 who asked have been there`. */
export function newsText({ ask, asked, been }: Omit<RequestNews, 'building'>): string {
  const who = `${fmt(been)} of the ${fmt(asked)}`;
  return ask === Ask.Park
    ? `${who} who asked have been there`
    : `${who} children have had a seat there`;
}
