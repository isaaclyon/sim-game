// The quarters a player can lay out (ADR 0108), one entry per kind in the sim's table.
import { QuarterKind } from '../protocol-quarter.ts';
import type { Category, Item } from './catalog';

const quarter = (id: string, label: string, kind: QuarterKind, tip: string): Item => ({
  id,
  group: 'Quarters',
  label,
  tip,
  picture: { kind: 'quarter', quarter: kind },
  tool: { kind: 'quarter', quarter: kind },
});

export const QUARTERS: Category = {
  id: 'quarters',
  label: 'Quarters',
  tip: 'Outline some land and have its streets and zoning laid out in one go',
  icon: { kind: 'icon', name: 'quarters' },
  items: [
    quarter(
      'old-town',
      'Old town',
      QuarterKind.OldTown,
      'Small, crooked blocks round a square, with shops about it and rows of houses behind.\n+ Shops and jobs within a short walk\n− Takes the most street for the land, and has no room for many cars',
    ),
    quarter(
      'neighborhood',
      'Neighborhood',
      QuarterKind.Neighborhood,
      'Houses along crescents and cul-de-sacs off one tree-lined street, with a few corner shops and a block left open for a park.\n+ Quiet, with little traffic passing through\n− Few jobs, so most people drive to work',
    ),
    quarter(
      'industrial-park',
      'Industrial park',
      QuarterKind.IndustrialPark,
      'Deep, straight blocks of light industry inside a wide road.\n+ Room for trucks, and many jobs in one place\n− Fouls the air: lay it out away from homes',
    ),
  ],
  options: [
    {
      id: 'quarter-another',
      label: 'Another version',
      tip: 'The same land and kind of place, laid out differently.',
      key: 'K',
      icon: 'dice',
      action: { kind: 'quarter', act: 'another' },
    },
    {
      id: 'quarter-build',
      label: 'Build',
      tip: 'Builds the streets and zones the land. One undo takes it all back.',
      key: 'Enter',
      action: { kind: 'quarter', act: 'build' },
    },
  ],
};
