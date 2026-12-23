//! What a grid with batteries can carry through the coming nights, given what the batteries
//! hold now and what the sun and wind will bring (ADR 0073).
//!
//! `flow::steady_use` says what a grid carries once its batteries have settled. Batteries come
//! empty, so until then this holds growth back. Sun and wind follow from the seed and the
//! clock, so the forecast is exact and nothing about it is saved.

use super::flow::{Pool, STEPS_PER_HOUR};
use super::{OUTPUT_STEP_S, PlantKind};

/// Output steps looked ahead: two days, so the second night sees what the first leaves.
const AHEAD: u64 = 48 * STEPS_PER_HOUR as u64;

/// What one solar farm and one turbine give in each of the coming output steps.
#[derive(Default)]
pub struct Weather {
    step: Option<u64>,
    solar: Vec<u32>,
    wind: Vec<u32>,
}

impl Weather {
    /// Looks ahead from output step `step`, which counts whole.
    pub fn look(&mut self, seed: u64, step: u64) {
        if self.step == Some(step) {
            return;
        }
        let ahead = |kind: PlantKind| {
            (step..step + AHEAD)
                .map(|s| kind.output(seed, s * OUTPUT_STEP_S))
                .collect()
        };
        self.solar = ahead(PlantKind::Solar);
        self.wind = ahead(PlantKind::Wind);
        self.step = Some(step);
    }
}

/// A grid's plants and batteries, gathered for the forecast.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mix {
    solar: u32,
    wind: u32,
    /// What its other plants always give unasked.
    always: u32,
    gas: u32,
    stored: u32,
    pub capacity: u32,
}

impl Mix {
    /// Adds a plant, or a battery that holds `level`.
    pub fn add(&mut self, kind: PlantKind, level: u32) {
        match kind {
            PlantKind::Solar => self.solar += 1,
            PlantKind::Wind => self.wind += 1,
            PlantKind::Gas => self.gas += kind.peak(),
            _ => self.always += kind.peak(),
        }
        self.stored += level;
        self.capacity += kind.capacity();
    }

    /// Whether a steady use of `used` is met in every step ahead.
    pub fn lasts(self, weather: &Weather, used: u32) -> bool {
        let mut stored = self.stored;
        weather.solar.iter().zip(&weather.wind).all(|(sun, wind)| {
            let pool = Pool {
                run: self.always + self.solar * sun + self.wind * wind,
                stored,
                capacity: self.capacity,
                gas: self.gas,
                least: self.always + self.wind * PlantKind::Wind.least(),
            };
            let flow = pool.meet(used);
            stored = (stored - flow.from_batteries + flow.spare).min(self.capacity);
            used <= pool.total()
        })
    }

    /// The most use, up to `limit`, that lasts.
    pub fn most(self, weather: &Weather, limit: u32) -> u32 {
        // Without batteries the limit is what the plants never fall below.
        if self.capacity == 0 || self.lasts(weather, limit) {
            return limit;
        }
        let (mut lasts, mut fails) = (0, limit);
        while fails - lasts > 1 {
            let middle = lasts + (fails - lasts) / 2;
            if self.lasts(weather, middle) {
                lasts = middle;
            } else {
                fails = middle;
            }
        }
        lasts
    }
}

#[cfg(test)]
mod tests {
    use super::PlantKind::{Battery, Coal, Gas, Solar, Wind};
    use super::*;
    use crate::power::flow::steady_use;

    const FULL: u32 = 192_000;

    fn most(kinds: &[PlantKind], stored: u32, hour: u64) -> u32 {
        let mut mix = Mix {
            stored,
            ..Mix::default()
        };
        for &k in kinds {
            mix.add(k, 0);
        }
        let mut weather = Weather::default();
        weather.look(1, hour * 6);
        mix.most(&weather, 2_280)
    }

    #[test]
    fn an_empty_battery_carries_a_night_only_if_the_sun_can_still_fill_it() {
        let farm = |hour| most(&[Solar, Battery], 0, hour);
        assert_eq!(farm(7), 2_280, "a whole day to charge");
        assert_eq!(farm(9), 2_280);
        assert!((1..2_000).contains(&farm(14)), "{}", farm(14));
        assert!(farm(16) < farm(14));
        assert_eq!(farm(18), 0, "the sun is down");
        assert_eq!(most(&[Solar, Battery], FULL, 18), 2_280, "a full one does");
        let half = most(&[Solar, Battery], FULL / 2, 18);
        assert!((1_120..1_600).contains(&half), "{half}");
    }

    #[test]
    fn steady_plants_and_gas_need_no_forecast() {
        assert_eq!(most(&[Coal, Battery], 0, 18), 2_280);
        assert_eq!(most(&[Solar, Gas, Battery], 0, 18), 2_280);
        assert_eq!(most(&[Solar], 0, 18), 2_280, "no battery, no forecast");
    }

    #[test]
    fn wind_counts_for_what_will_blow() {
        let lull = most(&[Wind, Battery], 0, 18);
        assert!((800..2_280).contains(&lull), "{lull}");
    }

    /// Batteries placed empty at any hour, in many towns' winds: use grows at once as far as
    /// the forecast allows, up to what the settled grid carries.
    #[test]
    fn growth_the_forecast_allows_is_never_short() {
        for (kinds, seeds) in [
            (vec![Solar, Battery, Battery], 1),
            (vec![Wind, Battery], 12),
            (vec![Wind, Wind, Wind, Wind, Wind, Battery, Battery], 12),
            (vec![Solar, Wind, Battery, Battery], 12),
            (vec![Solar, Solar, Gas, Battery, Battery], 2),
        ] {
            let limit = steady_use(kinds.iter().copied()).most;
            for (seed, hour) in (0..seeds).flat_map(|s| [3, 9, 12, 15, 17, 21].map(|h| (s, h))) {
                let mut weather = Weather::default();
                let mut mix = Mix::default();
                kinds.iter().for_each(|&k| mix.add(k, 0));
                let mut used = 0;
                for step in hour * 6..(hour + 24 * 30) * 6 {
                    weather.look(seed, step);
                    if used < limit {
                        used = used.max(mix.most(&weather, limit));
                    }
                    let run = mix.solar * weather.solar[0] + mix.wind * weather.wind[0];
                    let stored = mix.stored;
                    assert!(
                        run + stored + mix.gas >= used,
                        "{kinds:?}, seed {seed}, from {hour}:00, step {step}"
                    );
                    let flow = Pool {
                        run,
                        stored,
                        capacity: mix.capacity,
                        gas: mix.gas,
                        least: mix.wind * Wind.least(),
                    }
                    .meet(used);
                    mix.stored = (stored - flow.from_batteries + flow.spare).min(mix.capacity);
                }
                assert_eq!(used, limit, "{kinds:?} grows in full");
            }
        }
    }
}
