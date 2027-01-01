//! Day clock, derived from the tick count so it has no state of its own to drift or desync.

/// Clock seconds that pass per sim second: a day lasts 80 sim minutes, so 80 real minutes at 1x
/// and 8 minutes at 10x. Traffic still runs in sim seconds; only the displayed clock is faster.
pub const CLOCK_SECONDS_PER_SIM_SECOND: u64 = 18;
/// The clock reads Day 1, 06:00 at tick 0.
pub const START_SECOND_OF_DAY: u64 = 6 * 3600;
pub const SECONDS_PER_DAY: u64 = 24 * 3600;
/// Days each season lasts (ADR 0115): 160 real minutes at 1x, 16 at 10x.
pub const SEASON_DAYS: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockTime {
    /// 1-based day number.
    pub day: u32,
    /// Seconds since midnight, `0..SECONDS_PER_DAY`.
    pub second_of_day: u32,
}

/// A quarter of the year (ADR 0115). Day 1 is the first day of spring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

impl Season {
    /// The season of a 1-based `day`.
    pub fn of(day: u32) -> Self {
        match day.saturating_sub(1) / SEASON_DAYS % 4 {
            0 => Self::Spring,
            1 => Self::Summer,
            2 => Self::Autumn,
            _ => Self::Winter,
        }
    }
}

impl ClockTime {
    /// How far into the year it is, 0 to 4: the whole part is the `Season`. For display.
    pub fn year(self) -> f32 {
        let year = u64::from(SEASON_DAYS * 4) * SECONDS_PER_DAY;
        let days = u64::from(self.day.saturating_sub(1));
        let seconds = (days * SECONDS_PER_DAY + u64::from(self.second_of_day)) % year;
        seconds as f32 * 4.0 / year as f32
    }
}

/// The clock reading after `tick` ticks of `dt` sim seconds each.
///
/// `dt` is rounded to whole milliseconds once and the rest is integer math, so long runs don't
/// pick up float rounding drift.
pub fn clock_at(tick: u64, dt: f32) -> ClockTime {
    let clock_secs = clock_seconds(tick, dt);
    ClockTime {
        day: (clock_secs / SECONDS_PER_DAY + 1) as u32,
        second_of_day: (clock_secs % SECONDS_PER_DAY) as u32,
    }
}

/// Clock seconds from midnight of day 1 to the end of `tick` ticks of `dt`.
pub fn clock_seconds(tick: u64, dt: f32) -> u64 {
    let dt_ms = (f64::from(dt) * 1000.0).round() as u64;
    tick * dt_ms * CLOCK_SECONDS_PER_SIM_SECOND / 1000 + START_SECOND_OF_DAY
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ticks of `dt` that make up `clock_secs` of clock time.
    fn ticks_for(clock_secs: u64, dt: f32) -> u64 {
        let dt_ms = (f64::from(dt) * 1000.0).round() as u64;
        clock_secs * 1000 / CLOCK_SECONDS_PER_SIM_SECOND / dt_ms
    }

    #[test]
    fn starts_on_day_one_at_six() {
        assert_eq!(
            clock_at(0, 0.1),
            ClockTime {
                day: 1,
                second_of_day: 6 * 3600
            }
        );
    }

    #[test]
    fn seasons_take_turns_from_spring() {
        let at = |day, second_of_day| ClockTime { day, second_of_day };
        let seasons: Vec<u32> = (1..=9).map(|d| Season::of(d) as u32).collect();
        assert_eq!(seasons, [0, 0, 1, 1, 2, 2, 3, 3, 0]);
        for day in 1..=20 {
            for second in [0, 43_200, 86_399] {
                let year = at(day, second).year();
                assert_eq!(year as u32, Season::of(day) as u32, "day {day} {second}");
            }
        }
        assert_eq!(at(9, 0).year(), 0.0);
        assert_eq!(at(2, 0).year(), 0.5);
    }

    #[test]
    fn rolls_over_at_midnight() {
        let to_midnight = ticks_for(SECONDS_PER_DAY - START_SECOND_OF_DAY, 0.1);
        let before = clock_at(to_midnight - 1, 0.1);
        assert_eq!(before.day, 1);
        assert!(before.second_of_day >= (SECONDS_PER_DAY - 60) as u32);
        assert_eq!(
            clock_at(to_midnight, 0.1),
            ClockTime {
                day: 2,
                second_of_day: 0
            }
        );
    }

    #[test]
    fn a_day_lasts_eighty_sim_minutes() {
        assert_eq!(
            clock_at(80 * 60 * 10, 0.1),
            ClockTime {
                day: 2,
                second_of_day: 6 * 3600
            }
        );
    }

    #[test]
    fn long_runs_do_not_drift() {
        // A year of 0.1 s ticks lands exactly on 06:00 of day 366; summing f32 dt would not.
        let year = ticks_for(365 * SECONDS_PER_DAY, 0.1);
        assert_eq!(
            clock_at(year, 0.1),
            ClockTime {
                day: 366,
                second_of_day: 6 * 3600
            }
        );
    }

    #[test]
    fn follows_dt() {
        let hour = 3600 / CLOCK_SECONDS_PER_SIM_SECOND;
        assert_eq!(clock_at(hour * 4, 0.25), clock_at(hour * 10, 0.1));
        assert_eq!(clock_at(hour * 4, 0.25).second_of_day, 7 * 3600);
    }
}
