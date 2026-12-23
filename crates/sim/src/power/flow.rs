//! How one grid's use is met for one output step (ADR 0073): first by what plants give unasked,
//! then from batteries, then by burning gas. What plants give beyond the use charges batteries.
//!
//! A grid that uses more than its gas and steady plants give needs its batteries every night.
//! There batteries keep a night of the difference back, and gas not needed now fills them up to
//! that, so gas, sun and batteries add up instead of running out one after the other.

use super::PlantKind;

/// Output steps in a clock hour.
pub const STEPS_PER_HOUR: u32 = 6;
/// Hours a battery must last alone: a solar town's evening, night and early morning.
pub const NIGHT_HOURS: u32 = 14;
/// The clock hour from which the sun carries a solar town again.
pub const MORNING: u32 = 7;

/// What a grid has for one step, in units.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pool {
    /// What plants give unasked.
    pub run: u32,
    /// What its batteries hold.
    pub stored: u32,
    /// What its batteries can hold.
    pub capacity: u32,
    /// What its gas plants could make.
    pub gas: u32,
    /// The part of `run` its plants never fall below.
    pub least: u32,
}

/// Where the units a grid used came from, and what was left to charge batteries with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flow {
    pub from_batteries: u32,
    pub from_gas: u32,
    pub spare: u32,
}

impl Pool {
    pub fn total(self) -> u32 {
        self.run
            .saturating_add(self.stored)
            .saturating_add(self.gas)
    }

    /// Meets `used` units, at most `total`.
    pub fn meet(self, used: u32) -> Flow {
        let short = used.saturating_sub(self.run);
        let nightly = used.saturating_sub(self.least).saturating_sub(self.gas);
        let keep = nightly
            .saturating_mul(NIGHT_HOURS * STEPS_PER_HOUR)
            .min(self.capacity);
        let beyond_gas = short.saturating_sub(self.gas);
        let from_batteries = short
            .min(self.stored.saturating_sub(keep))
            .max(beyond_gas)
            .min(self.stored);
        let from_gas = (short - from_batteries).min(self.gas);
        let spare = self.run.saturating_sub(used);
        // Batteries give nothing while they are below what they keep, unless gas is all in use.
        let fill = keep
            .saturating_sub(self.stored)
            .saturating_sub(spare)
            .min(self.gas - from_gas);
        Flow {
            from_batteries,
            from_gas: from_gas + fill,
            spare: spare + fill,
        }
    }
}

/// What a grid can carry through day and night.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Steady {
    /// The use new buildings may fill.
    pub most: u32,
    /// The same with as many batteries as solar and wind could fill.
    pub with_batteries: u32,
}

impl Steady {
    /// Whether batteries, and no plant, are what a grid lacks to carry `drawn`, the use its
    /// buildings draw from it. Starter power is not the grid's and must be left out.
    pub fn batteries_short(self, drawn: u32) -> bool {
        self.most < self.with_batteries && drawn < self.with_batteries
    }
}

/// What a grid of `kinds` can carry through day and night. Batteries turn what solar and wind
/// can be counted on for into steady power, as far as they last a night.
pub fn steady_use(kinds: impl Iterator<Item = PlantKind>) -> Steady {
    let (mut least, mut stored, mut capacity) = (0, 0, 0);
    for k in kinds {
        least += k.least();
        stored += k.with_batteries() - k.least();
        capacity += k.capacity() / STEPS_PER_HOUR;
    }
    let carried = capacity / NIGHT_HOURS;
    Steady {
        most: least + stored.min(carried),
        with_batteries: least + stored,
    }
}

/// What batteries holding `stored` could give each step until morning, a night at most ahead,
/// at `second` of the day.
pub fn until_morning(stored: u32, second: u32) -> u32 {
    let (step, steps) = (second * STEPS_PER_HOUR / 3600, 24 * STEPS_PER_HOUR);
    let left = (MORNING * STEPS_PER_HOUR + steps - step - 1) % steps + 1;
    stored / left.min(NIGHT_HOURS * STEPS_PER_HOUR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn use_is_met_by_plants_then_batteries_then_gas() {
        let pool = Pool {
            run: 100,
            stored: 50,
            capacity: 50,
            gas: 200,
            least: 100,
        };
        let flow = |from_batteries, from_gas, spare| Flow {
            from_batteries,
            from_gas,
            spare,
        };
        assert_eq!(pool.total(), 350);
        assert_eq!(pool.meet(60), flow(0, 0, 40));
        assert_eq!(pool.meet(130), flow(30, 0, 0));
        assert_eq!(pool.meet(250), flow(50, 100, 0));
    }

    #[test]
    fn a_grid_beyond_its_gas_keeps_a_night_in_its_batteries_and_gas_fills_them() {
        let pool = |run, stored| Pool {
            run,
            stored,
            capacity: 20_000,
            gas: 1_000,
            least: 100,
        };
        // 1,200 is 100 more than gas and the steady plants give: a night of it is 8,400.
        let flow = |run, stored| {
            let f = pool(run, stored).meet(1_200);
            (f.from_batteries, f.from_gas, f.spare)
        };
        assert_eq!(
            flow(100, 20_000),
            (1_100, 0, 0),
            "full batteries spare the gas"
        );
        assert_eq!(flow(100, 8_500), (100, 1_000, 0), "they keep a night back");
        assert_eq!(
            flow(100, 5_000),
            (100, 1_000, 0),
            "and give it when gas is not enough"
        );
        assert_eq!(flow(900, 5_000), (0, 1_000, 700), "gas fills them by day");
        assert_eq!(flow(900, 8_300), (0, 400, 100), "no further than they keep");
        assert_eq!(flow(1_300, 5_000), (0, 1_000, 1_100));
        assert_eq!(flow(1_300, 9_000), (0, 0, 100), "the sun does the rest");
        let small = pool(100, 5_000).meet(1_000);
        assert_eq!(
            (small.from_batteries, small.from_gas),
            (900, 0),
            "gas alone would do"
        );
    }

    #[test]
    fn batteries_make_solar_steady_up_to_what_they_hold() {
        use PlantKind::{Battery, Coal, Gas, Solar, Wind};
        let steady = |kinds: &[PlantKind]| {
            let s = steady_use(kinds.iter().copied());
            (s.most, s.batteries_short(s.most))
        };
        assert_eq!(steady(&[]), (0, false), "no batteries without a plant");
        assert_eq!(steady(&[Coal, Battery]), (36_000, false));
        assert_eq!(steady(&[Solar]), (0, true), "nothing lasts the night");
        assert_eq!(steady(&[Solar, Gas]), (12_000, true), "gas does");
        assert_eq!(steady(&[Solar, Battery]), (2_285, true));
        assert_eq!(steady(&[Solar, Battery, Battery]), (2_560, false));
        assert_eq!(steady(&[Wind]), (800, true));
        assert_eq!(steady(&[Wind, Battery]), (2_000, false));
        let coal = steady_use([Coal, Solar].into_iter());
        assert!(coal.batteries_short(36_100));
        assert!(!coal.batteries_short(80_000), "a farm's worth is no help");
    }

    #[test]
    fn batteries_are_spread_over_what_is_left_of_the_night() {
        let at = |h: u32| until_morning(84_000, h * 3600);
        assert_eq!(at(17), 1_000, "a whole night");
        assert_eq!(at(12), 1_000, "never more than one");
        assert_eq!(at(0), 2_000);
        assert_eq!(at(5), 7_000);
        assert_eq!(at(7), 1_000, "by day the next night counts");
        assert_eq!(until_morning(84_000, 7 * 3600 - 1), 84_000);
    }

    /// Whether a grid at the most use `steady_use` allows is ever short in `days`, starting
    /// with empty batteries at dawn: the first day's shortage does not count.
    fn runs_dry(kinds: &[PlantKind], seed: u64, days: u64) -> bool {
        let used = steady_use(kinds.iter().copied()).most;
        let sum = |f: &dyn Fn(PlantKind) -> u32| kinds.iter().map(|&k| f(k)).sum::<u32>();
        let (capacity, mut stored) = (sum(&PlantKind::capacity), 0);
        (6 * 6..days * 24 * 6).any(|step| {
            let pool = Pool {
                run: sum(&|k| k.output(seed, step * crate::power::OUTPUT_STEP_S)),
                stored,
                capacity,
                gas: sum(&|k| if k == PlantKind::Gas { k.peak() } else { 0 }),
                least: sum(&|k| if k == PlantKind::Gas { 0 } else { k.least() }),
            };
            let flow = pool.meet(used.min(pool.total()));
            stored = (stored - flow.from_batteries + flow.spare).min(capacity);
            step > 48 * 6 && pool.total() < used
        })
    }

    /// Hourly wind is random, so batteries drift: at its mean of 2,400 a turbine they run empty
    /// in weeks, however many there are.
    #[test]
    fn what_new_buildings_may_fill_lasts_for_months_in_any_wind() {
        use PlantKind::{Battery, Coal, Gas, Solar, Wind};
        let mix = |n: &[(PlantKind, usize)]| -> Vec<PlantKind> {
            (n.iter().flat_map(|&(k, n)| std::iter::repeat_n(k, n))).collect()
        };
        for grid in [
            mix(&[(Wind, 1), (Battery, 1)]),
            mix(&[(Wind, 5), (Battery, 1)]),
            mix(&[(Wind, 5), (Battery, 6)]),
            mix(&[(Wind, 10), (Battery, 6)]),
            mix(&[(Solar, 5), (Battery, 7)]),
            mix(&[(Solar, 2), (Wind, 4), (Battery, 5)]),
            mix(&[(Solar, 1), (Wind, 1), (Battery, 2)]),
            mix(&[(Solar, 2), (Battery, 4), (Gas, 1)]),
            mix(&[(Solar, 6), (Battery, 9), (Gas, 1)]),
            mix(&[(Wind, 5), (Battery, 6), (Gas, 1)]),
            mix(&[(Wind, 8), (Battery, 2), (Gas, 2)]),
            mix(&[(Solar, 3), (Battery, 4), (Gas, 1), (Coal, 1)]),
        ] {
            let dry: Vec<u64> = (0..30).filter(|&s| runs_dry(&grid, s, 120)).collect();
            assert!(dry.is_empty(), "{grid:?} goes dark for seeds {dry:?}");
        }
    }
}
