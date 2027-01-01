// The card of a building still under construction (ADR 0117).
import type { Building } from '../protocol';
import { type Card, capital, land, place } from './cards';

const STAGES: [number, string][] = [
  [12, 'Digging'],
  [40, 'Frame going up'],
  [78, 'Walls going up'],
  [94, 'Painting'],
  [101, 'Finishing touches'],
];

function timeLeft(minutes: number): string {
  if (minutes < 60) return `Opens in ${Math.max(minutes, 1)} min`;
  const hours = Math.round(minutes / 60);
  return `Opens in ${hours} ${hours === 1 ? 'hour' : 'hours'}`;
}

export function worksCard(b: Building, works: NonNullable<Building['works']>): Card {
  const room: [string, string][] = [];
  const homes = b.land === null ? 0 : b.capacity;
  if (homes > 0) room.push(['Room for', homes === 1 ? '1 person' : `${homes} people`]);
  if (b.jobs > 0) room.push(['Jobs', `${b.jobs}`]);
  return {
    title: capital(place(b)),
    sub: 'Under construction',
    alert: b.closing ? 'Work has stopped' : null,
    trip: {
      doing: STAGES.find(([until]) => works.done < until)?.[1] ?? 'Building',
      left: timeLeft(works.minutesLeft),
      from: 'Started',
      to: 'Open',
      done: works.done / 100,
      icon: 'building',
    },
    people: [],
    more: 0,
    land: land(b),
    budget: null,
    facts: room,
  };
}
