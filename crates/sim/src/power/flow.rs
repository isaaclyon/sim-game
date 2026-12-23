//! How one grid's use is met for one output step (ADR 0073): first by what plants give unasked,
//! then from batteries, then by burning gas. What plants give beyond the use charges batteries.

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
    /// What its gas plants could make.
    pub gas: u32,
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
        let from_batteries = short.min(self.stored);
        Flow {
            from_batteries,
            from_gas: (short - from_batteries).min(self.gas),
            spare: self.run.saturating_sub(used),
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
            gas: 200,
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
    fn batteries_make_solar_steady_up_to_what_they_hold() {
        use PlantKind::{Battery, Coal, Gas, Solar, Wind};
        let steady = |kinds: &[PlantKind]| {
            let s = steady_use(kinds.iter().copied());
            (s.most, s.batteries_short(s.most))
        };
        assert_eq!(steady(&[]), (0, false), "no batteries without a plant");
        assert_eq!(steady(&[Coal, Battery]), (9_000, false));
        assert_eq!(steady(&[Solar]), (0, true), "nothing lasts the night");
        assert_eq!(steady(&[Solar, Gas]), (3_000, true), "gas does");
        assert_eq!(steady(&[Solar, Battery]), (571, true));
        assert_eq!(steady(&[Solar, Battery, Battery]), (640, false));
        assert_eq!(steady(&[Wind]), (200, true));
        assert_eq!(steady(&[Wind, Battery]), (500, false));
        let coal = steady_use([Coal, Solar].into_iter());
        assert!(coal.batteries_short(9_100));
        assert!(!coal.batteries_short(20_000), "a farm's worth is no help");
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
                gas: 0,
            };
            let flow = pool.meet(used.min(pool.total()));
            stored = (stored - flow.from_batteries + flow.spare).min(capacity);
            step > 48 * 6 && pool.total() < used
        })
    }

    /// Hourly wind is random, so batteries drift: at its mean of 600 a turbine they run empty
    /// in weeks, however many there are.
    #[test]
    fn what_new_buildings_may_fill_lasts_for_months_in_any_wind() {
        use PlantKind::{Battery, Solar, Wind};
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
        ] {
            let dry: Vec<u64> = (0..30).filter(|&s| runs_dry(&grid, s, 120)).collect();
            assert!(dry.is_empty(), "{grid:?} goes dark for seeds {dry:?}");
        }
    }
}
