// What the inspector card says about a car or truck of the road from outside (ADR 0104, 0106).
import type { Outsider, Place } from '../protocol';
import { type Card, capital, place, type TripPlate } from './cards';

/** What each `errand` of an `Outsider` is, on the way. */
const OUTSIDE = [
  'Moving in',
  'Moving out',
  'Passing through',
  'Having a look',
  'Driving to work',
  'Driving home',
];

/** What a truck is doing, by `leg` of its load. */
const HAULING = ['Fetching goods', 'Loading', 'Bringing goods', 'Unloading', 'Driving back'];

/** The card for a car whose people do not live in town (ADR 0104). */
export function outsiderCard(o: Outsider): Card {
  if (o.load) return truckCard(o, o.load);
  const bound = o.home ? capital(place(o.home)) : 'Town';
  const [title, sub, from, to] = {
    1: ['A new family', 'On their way to a home in town', 'Out of town', bound],
    2: ['Leaving town', 'Moving away for good', 'Town', 'Out of town'],
    3: [
      o.truck ? 'A passing truck' : 'A passing car',
      'On its way somewhere else',
      'Out of town',
      'Out of town',
    ],
    4: ['Visitors', 'Come to see the new town', 'Out of town', 'Out of town'],
    5: ['A commuter', 'Lives out of town, works here', 'Out of town', bound],
    6: ['A commuter', 'Lives out of town, works here', bound, 'Out of town'],
    7: ['A truck', 'Carrying goods', 'Out of town', 'Town'],
  }[o.errand];
  return drive(title, sub, {
    doing: OUTSIDE[o.errand - 1],
    left: o.trip ? `${o.trip.minutesLeft} min left` : 'Setting off',
    from,
    to,
    done: o.trip?.done ?? 0,
    icon: o.truck ? 'truck' : 'car',
  });
}

/** The card for a truck with goods for or from the town (ADR 0106). */
function truckCard(o: Outsider, { leg, maker, shop }: NonNullable<Outsider['load']>): Card {
  const name = (p: Place | null) => (p ? capital(place(p)) : 'Out of town');
  const at = leg < 2 ? maker : shop;
  const [from, to] =
    leg === 4
      ? [name(shop ?? maker), name(shop && maker)]
      : [leg < 2 ? 'Out of town' : name(maker), name(at)];
  const stands = leg === 1 || leg === 3;
  const goods = !maker
    ? 'Goods from out of town'
    : shop
      ? 'Goods made in town'
      : 'Goods to sell out of town';
  return drive('A goods truck', goods, {
    doing: HAULING[leg],
    left: stands ? 'At the door' : o.trip ? `${o.trip.minutesLeft} min left` : 'Setting off',
    from,
    to,
    done: stands ? 1 : (o.trip?.done ?? 0),
    icon: 'truck',
  });
}

function drive(title: string, sub: string, trip: TripPlate): Card {
  const none = { alert: null, people: [], more: 0, land: null, budget: null, facts: [] };
  return { title, sub, trip, ...none };
}
