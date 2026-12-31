// The quarters a player can lay out (ADR 0108), one entry per kind in the sim's table.
import { QuarterKind } from '../protocol-quarter.ts';
import type { Category, Item } from './catalog';

const quarter = (
  group: string,
  id: string,
  label: string,
  kind: QuarterKind,
  tip: string,
): Item => ({
  id,
  group,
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
      'Homes',
      'cottage-lanes',
      'Cottage lanes',
      QuarterKind.CottageLanes,
      'Houses with big gardens along leafy lanes that bend as they please.\n+ Quiet, green streets\n− Few homes for the land, and no shops or jobs',
    ),
    quarter(
      'Homes',
      'winding-suburb',
      'Winding suburb',
      QuarterKind.WindingSuburb,
      'Houses only, on crescents and cul-de-sacs, with blocks left open for parks.\n+ Little traffic passes the door\n− Every shop and job is a drive away',
    ),
    quarter(
      'Homes',
      'neighborhood',
      'Neighborhood',
      QuarterKind.Neighborhood,
      'Houses along crescents and cul-de-sacs off one tree-lined street, with a few corner shops and a block left open for a park.\n+ Quiet, with little traffic passing through\n− Few jobs, so most people drive to work',
    ),
    quarter(
      'Homes',
      'townhouse-rows',
      'Townhouse rows',
      QuarterKind.TownhouseRows,
      'Rows of narrow houses on a straight grid, with shops at the middle corner.\n+ Many more homes than houses with gardens\n− Few jobs, and a lot of street to build',
    ),
    quarter(
      'Homes',
      'apartment-quarter',
      'Apartments',
      QuarterKind.ApartmentQuarter,
      'Apartment buildings in deep blocks along tree-lined streets, with flats over shops in the middle.\n+ The most homes for the land\n− Needs power, water and a way to work for a lot of people',
    ),
    quarter(
      'Shops and work',
      'strip-mall',
      'Strip mall',
      QuarterKind.StripMall,
      'Low shops in long blocks along one wide road.\n+ Cheap, with little street to build\n− Nobody lives here, so customers come from elsewhere',
    ),
    quarter(
      'Shops and work',
      'shopping-center',
      'Shopping center',
      QuarterKind.ShoppingCenter,
      'Stores along a pedestrian street, inside a wide road for those who drive there.\n+ Shoppers walk from store to store away from traffic\n− Needs a lot of customers from the rest of town',
    ),
    quarter(
      'Shops and work',
      'office-park',
      'Office park',
      QuarterKind.OfficePark,
      'Offices on long curves under trees, with open blocks between them.\n+ Many jobs without dirty air\n− Everyone comes and goes at the same hours',
    ),
    quarter(
      'Shops and work',
      'industrial-park',
      'Industrial park',
      QuarterKind.IndustrialPark,
      'Deep, straight blocks of light industry inside a wide road.\n+ Room for trucks, and many jobs in one place\n− Fouls the air: lay it out away from homes',
    ),
    quarter(
      'Mixed',
      'old-town',
      'Old town',
      QuarterKind.OldTown,
      'Small, crooked blocks round a square, with shops about it and rows of houses behind. The square is left open for a plaza or a park.\n+ Shops and jobs within a short walk\n− Takes the most street for the land, and has no room for many cars',
    ),
    quarter(
      'Mixed',
      'main-street',
      'Main street',
      QuarterKind.MainStreet,
      'Shops with flats over them along one street, and homes on the streets behind.\n+ Shops within a walk of every door\n− All its traffic meets on the main street',
    ),
    quarter(
      'Mixed',
      'workshop-quarter',
      'Workshops',
      QuarterKind.Workshop,
      'Small industry, shops and homes side by side in small blocks.\n+ People can live next door to their work\n− They live with its noise and dirty air too',
    ),
    quarter(
      'Mixed',
      'waterfront',
      'Waterfront',
      QuarterKind.Waterfront,
      'Flats over shops along a river or the sea, with lower homes on the streets that lead down to it. Outline land on a shore.\n+ Land by the water is worth more\n− Takes shore that a beach or a pump could use',
    ),
    quarter(
      'Mixed',
      'transit-village',
      'Transit village',
      QuarterKind.TransitVillage,
      'Stores and apartments at a bus stop, lower with every street away from it. Outline land with a stop in it, or put one in the middle later.\n+ Most people live near the bus\n− Without a bus line it is only a crowded place',
    ),
    quarter(
      'Mixed',
      'downtown',
      'Downtown',
      QuarterKind.Downtown,
      'A tight grid round a square: stores, then offices, then apartments, inside a wide road.\n+ The most homes and jobs together\n− Expensive, and busy all day',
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
