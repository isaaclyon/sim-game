// The power plants and the battery on the Power board (ADR 0073). What each is best for, and what
// it costs, follow `crates/sim/tests/power_balance`: change them together.
import { PlantKind } from '../protocol';
import type { Item } from './catalog';

const plant = (
  id: string,
  label: string,
  kind: PlantKind,
  key: string | undefined,
  tip: string,
): Item => ({
  id,
  group: kind === PlantKind.Battery ? 'Storage and lines' : 'Plants',
  label,
  tip,
  key,
  picture: { kind: 'plant', plant: kind },
  tool: { kind: 'plant', plant: kind },
});

export const PLANT_ITEMS: Item[] = [
  plant(
    'plant-coal',
    'Coal plant',
    PlantKind.Coal,
    'G',
    `Burns coal beside a road, day and night. Enough for about 24,000 people.\n+ Best for a big town with an empty edge: much power for little money\n− Very dirty: homes near it lose the most value`,
  ),
  plant(
    'plant-solar',
    'Solar farm',
    PlantKind.Solar,
    'G twice',
    `Panels in the sun. With two batteries, enough for about 1,700 people.\n+ Best with land to spare: with batteries, a small town’s cheapest power\n− Nothing at night, and takes the most land`,
  ),
  plant(
    'plant-wind',
    'Wind turbine',
    PlantKind.Wind,
    'G three times',
    `One turbine on a small plot. With a battery, enough for about 1,300 people.\n+ Best for the first few homes: little money, little land, clean\n− Falls to a fifth of its power in a lull, so a town needs many`,
  ),
  plant(
    'plant-gas',
    'Gas plant',
    PlantKind.Gas,
    undefined,
    `Burns gas when the rest falls short, or batteries need it for the night. Enough for about 8,000 people.\n+ Best for a lot of power now with little money\n− Fuel makes it dear over time, and it dirties the air a little`,
  ),
  plant(
    'plant-geothermal',
    'Geothermal plant',
    PlantKind.Geothermal,
    undefined,
    `Steady heat from deep wells. Enough for about 4,000 people.\n+ Best among the homes of a mid-size town: clean, quiet and never stops\n− Dear to build for what it gives`,
  ),
  plant(
    'plant-nuclear',
    'Nuclear plant',
    PlantKind.Nuclear,
    undefined,
    `One reactor for a whole city. Enough for about 53,000 people.\n+ Best for a city with homes all round: the most power, and clean\n− Costs the most by far, wasted on a small town`,
  ),
  plant(
    'battery',
    'Battery',
    PlantKind.Battery,
    undefined,
    `Keeps spare power for later. Makes none.\n+ Best with solar or wind: fills when they give too much, and carries the night\n− No help to plants that run all night. Your town grows only as far as they last until morning`,
  ),
];
