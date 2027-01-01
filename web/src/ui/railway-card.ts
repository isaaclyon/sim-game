// What the inspector card says about the railway station.
import type { Card } from './cards';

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
