//! How one grid's use is met for one output step (ADR 0073): first by what plants give unasked,
//! then from batteries, then by burning gas. What plants give beyond the use charges batteries.

use super::PlantKind;

/// Output steps in a clock hour.
pub const STEPS_PER_HOUR: u32 = 6;
/// Hours a battery must last alone: a solar town's evening, night and early morning.
const NIGHT_HOURS: u32 = 14;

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

/// The use a grid of `kinds` can carry through day and night, which new buildings may fill.
/// Batteries turn solar's and wind's average into steady power, as far as they last a night.
/// `None` without a battery: then what plants give at the moment decides, as ADR 0041 has it.
pub fn steady_use(kinds: impl Iterator<Item = PlantKind>) -> Option<u32> {
    let (mut least, mut average, mut capacity) = (0, 0, 0);
    for k in kinds {
        least += k.least();
        average += k.average();
        capacity += k.capacity() / STEPS_PER_HOUR;
    }
    (capacity > 0).then(|| least + (average - least).min(capacity / NIGHT_HOURS))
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
        use PlantKind::{Battery, Coal, Solar};
        let steady = |kinds: &[PlantKind]| steady_use(kinds.iter().copied());
        assert_eq!(steady(&[Solar]), None);
        assert_eq!(steady(&[Coal, Battery]), Some(9_000));
        assert_eq!(
            steady(&[Solar, Battery]),
            Some(571),
            "the battery is the limit"
        );
        assert_eq!(steady(&[Solar, Battery, Battery]), Some(666), "the sun is");
    }
}
