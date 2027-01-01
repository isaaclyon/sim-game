// What the inspector card says about a railway station, and words about people on trains.
import { BusLeg, BY_TRAIN, type Citizen, type Railway } from '../protocol.ts';
import { budget, type Card, minutes } from './cards';
import { fmt } from './figures';
import { lineName } from './hints';

/** The card for a railway station (ADR 0118), and the town's trains (ADR 0120). */
export function railwayCard(r: Railway): Card {
  return {
    title: 'Railway station',
    sub: r.state
      ? 'Here before the town, run by the state'
      : 'Built by the town on the state’s line',
    alert: r.joined ? null : 'Lead a street to its door to bring people in',
    trip: null,
    people: [],
    more: 0,
    land: null,
    budget: {
      ...budget(r.budget, 'train', 'trains'),
      words: r.budget.units
        ? `${r.budget.units} of the town’s for each of the state’s`
        : 'State trains only',
    },
    facts: [
      ['Next train', minutes(r.next)],
      ['Waiting', fmt(r.waiting)],
      ['Got on today', fmt(r.today)],
      ['Yesterday', fmt(r.yesterday)],
      ...(r.state ? [] : [['Upkeep', `$${fmt(r.upkeep)} an hour`] as [string, string]]),
      ['On foot, within', '600 m'],
    ],
  };
}

/** `On the bus`, `Waiting for the train`. */
export function ridingWords(c: Citizen): string {
  const leg =
    c.bus === BusLeg.Aboard ? 'On' : c.bus === BusLeg.Waiting ? 'Waiting for' : 'Walking to';
  return `${leg} the ${c.busLine === BY_TRAIN ? 'train' : 'bus'}`;
}

/** What they ride, as a fact on their card. */
export const rideFact = (c: Citizen): [string, string][] =>
  c.bus && c.busLine !== BY_TRAIN ? [['Bus', lineName(c.busLine)]] : [];
