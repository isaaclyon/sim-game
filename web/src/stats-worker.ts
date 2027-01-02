// The sim's figures for the frame's `stats`: the worker converts names, nothing more.
import { readFireStats } from './fire-worker';
import { Sim } from './pkg/sim_wasm';
import {
  type EducationStats,
  type HappinessStats,
  ParkKind,
  PlantKind,
  type Price,
  type Prices,
  type Stats,
} from './protocol';

/** The sim's price list (`Sim.prices`): `[cost, upkeep]` for pump, tower, fire station,
 * primary school, high school, a bus stop with its line's first buses, a railway station, then every plant by
 * kind, whose `Sim.plant_facts` follow the same order. */
export function readPrices(s: Sim): Prices {
  const d = Sim.prices();
  const facts = Sim.plant_facts();
  const seats = Sim.school_seats();
  const parks = Sim.park_facts();
  const [inland, river, towerCapacity, nightHours] = Sim.utility_facts();
  const at = (i: number): Price => ({ cost: d[2 * i], upkeep: d[2 * i + 1] });
  const [cost, upkeep] = Sim.line_rates();
  const [price, rate] = s.crosswalk_price();
  return {
    line: { cost, upkeep, perMetre: true },
    crosswalk: { cost: price, upkeep: rate },
    parks: Object.values(ParkKind).map((k) => {
      const [cost, upkeep, open, close, visitors] = parks.subarray(k * 5);
      return { cost, upkeep, open, close, visitors };
    }),
    water: [
      { ...at(0), pump: { inland, river } },
      { ...at(1), towerCapacity },
    ],
    station: at(2),
    schools: [at(3), at(4)].map((price, i) => ({ ...price, seats: seats[i] })),
    stop: at(5),
    railStation: at(6),
    plants: Object.values(PlantKind).map((kind) => {
      const [most, night, least, capacity, air, noise, fuel] = facts.subarray(7 * kind);
      return { ...at(7 + kind), most, night, least, capacity, air, noise, fuel, nightHours };
    }),
  };
}

/** `Sim.happiness_stats`: the average, then one count per complaint code. */
function readHappiness(s: Sim): HappinessStats {
  const [average, ...complaints] = s.happiness_stats();
  return { average, complaints };
}

/** `Sim.education_stats`: adults by level (none, primary, high, university), then children
 * without a school seat. */
function readEducation(s: Sim): EducationStats {
  const d = s.education_stats();
  return { adults: Array.from(d.subarray(0, 4)), unschooled: d[4] };
}

/** The sim's figures now; see `Stats`. */
export function readStats(s: Sim): Stats {
  const st = s.stats();
  const out: Stats = {
    tick: st.tick,
    day: st.day,
    secondOfDay: st.second_of_day,
    year: st.year,
    warm: st.warm,
    agents: st.agents,
    population: st.population,
    children: st.children,
    commuters: st.commuters,
    unemployed: st.unemployed,
    unemploymentPercent: st.unemployment_percent,
    era: st.era as Stats['era'],
    townPopulation: st.town_population,
    demand: {
      residential: st.demand_residential,
      commercial: st.demand_commercial,
      industrial: st.demand_industrial,
      offices: st.demand_offices,
      houses: st.demand_houses,
    },
    power: {
      supply: st.power_supply,
      starter: st.power_starter,
      used: st.power_used,
      demand: st.power_demand,
      unpowered: st.power_unpowered,
      waiting: st.power_waiting,
      stored: st.power_stored,
      capacity: st.power_capacity,
      discharging: st.power_discharging,
      charging: st.power_charging,
      reserve: st.power_reserve,
      lasts: st.power_lasts,
      batteriesShort: st.power_batteries_short,
      batteriesCharging: st.power_batteries_charging,
      fuel: st.power_fuel,
    },
    water: {
      supply: st.water_supply,
      used: st.water_used,
      demand: st.water_demand,
      stored: st.water_stored,
      capacity: st.water_capacity,
      dry: st.water_dry,
      waiting: st.water_waiting,
    },
    parked: st.parked,
    awaitingPath: st.awaiting_path,
    entering: st.entering,
    driving: st.driving,
    walking: st.walking,
    cycling: st.cycling,
    tripsCompleted: st.trips_completed,
    walksCompleted: st.walks_completed,
    pathsFailed: st.paths_failed,
    despawnedStuck: st.despawned_stuck,
    despawnedByEdit: st.despawned_by_edit,
    balance: st.balance,
    taxes: st.taxes,
    homeTaxes: st.home_tax_cents / 100,
    jobTaxes: st.job_tax_cents / 100,
    fares: st.fares,
    grant: st.grant,
    upkeep: st.upkeep,
    running: st.running,
    utilities: st.utilities,
    fire: readFireStats(s),
    happiness: readHappiness(s),
    education: readEducation(s),
  };
  st.free();
  return out;
}
