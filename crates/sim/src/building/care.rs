//! A home's appearance and the reason it took that look (ADR 0087). No gameplay effect.
use super::{BuildingId, Buildings};
use serde::{Deserialize, Serialize};

/// Public codes also used by the inspector. All but the first two are run-down homes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Condition {
    #[default]
    Ordinary,
    WellKept,
    NoPower,
    NoWater,
    DirtyAir,
    Noise,
    Unhappy,
}

impl Condition {
    pub fn look(self) -> i8 {
        match self {
            Self::Ordinary => 0,
            Self::WellKept => 1,
            _ => -1,
        }
    }
}

// Land, air and noise use the pollution grid's byte scale. Mood is out of 100.
// The second number is the easier threshold for keeping an existing look.
const LAND: [u8; 2] = [224, 207];
const CONTENT: [u8; 2] = [46, 40];
const AIR: [u8; 2] = [143, 101];
const NOISE: [u8; 2] = [99, 75];
const UNHAPPY: [u8; 2] = [24, 31];

#[derive(Clone, Copy)]
pub(crate) struct Surroundings {
    pub powered: bool,
    pub watered: bool,
    pub air: u8,
    pub noise: u8,
    pub mood: Option<u8>,
    pub land: u8,
}

impl Surroundings {
    fn has_cause(&self, cause: Condition, worn: bool) -> bool {
        let i = usize::from(worn);
        match cause {
            Condition::NoPower => !self.powered,
            Condition::NoWater => !self.watered,
            Condition::DirtyAir => self.air >= AIR[i],
            Condition::Noise => self.noise >= NOISE[i],
            Condition::Unhappy => self.mood.is_some_and(|m| m <= UNHAPPY[i]),
            Condition::Ordinary | Condition::WellKept => false,
        }
    }

    fn target(&self, now: i8) -> Condition {
        use Condition::{DirtyAir, NoPower, NoWater, Noise, Unhappy};
        let kept = usize::from(now > 0);
        if let Some(cause) = [NoPower, NoWater, DirtyAir, Noise, Unhappy]
            .into_iter()
            .find(|&c| self.has_cause(c, now < 0))
        {
            cause
        } else if self.land >= LAND[kept] && self.mood.is_some_and(|m| m >= CONTENT[kept]) {
            Condition::WellKept
        } else {
            Condition::Ordinary
        }
    }
}

/// Two bytes per building. Signed clock hours of progress to the *next* look, never
/// skipping ordinary. A respite erases progress hour for hour rather than restarting a clock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Care {
    pub condition: Condition,
    hours: i8,
}

fn delay(id: BuildingId) -> i8 {
    48 + ((id.wrapping_mul(0x9e37_79b9) >> 27) as i8)
}

impl Care {
    pub fn advance(&mut self, id: BuildingId, site: Surroundings) -> bool {
        let now = self.condition.look();
        let target = site.target(now);
        // Keep a lasting cause over a passing one. If the old cause has gone, name what
        // still keeps the home run-down. With nothing wrong, keep the reason as it recovers.
        // The inspector reads this every frame; only a change of look needs new paint.
        if now < 0 && target.look() < 0 && !site.has_cause(self.condition, true) {
            self.condition = target;
        }
        // On the way out of ordinary, a marginal hour (e.g. rush hour) neither earns
        // progress nor erases it. Test the pending look against its easier stay thresholds.
        let pending = self.hours.signum();
        if now == 0
            && target == Condition::Ordinary
            && pending != 0
            && site.target(pending).look() == pending
        {
            return false;
        }
        let step = (target.look() - now).signum();
        if self.hours != 0 && self.hours.signum() != step {
            self.hours -= self.hours.signum();
        } else {
            self.hours += step;
        }
        if self.hours.abs() >= delay(id) {
            self.condition = if now == 0 {
                target
            } else {
                Condition::Ordinary
            };
            self.hours = 0;
            return true;
        }
        false
    }

    pub fn hash(self) -> u64 {
        (self.condition as u64) << 8 | self.hours as u8 as u64
    }
}

impl Buildings {
    /// Parallel to `active_buildings`, -1 worn, 0 ordinary or not a home, 1 well kept.
    pub fn home_looks(&self) -> Vec<i8> {
        self.active_buildings()
            .map(|b| self.care[b as usize].condition.look())
            .collect()
    }

    pub(crate) fn check_care(&self) -> crate::check::Check {
        crate::check::ensure(
            self.care.len() == self.active.len()
                && self.care.iter().enumerate().all(|(i, c)| {
                    let now = c.condition.look();
                    c.hours.unsigned_abs() < delay(i as BuildingId) as u8
                        && now * c.hours.signum() <= 0
                        && (self.zone[i].is_home() || *c == Care::default())
                }),
            "home condition",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain() -> Surroundings {
        Surroundings {
            powered: true,
            watered: true,
            air: 0,
            noise: 0,
            land: 0,
            mood: Some(60),
        }
    }

    #[test]
    fn a_home_needs_a_cause_not_just_low_value_and_can_recover() {
        let mut home = Care::default();
        let wait = delay(3);
        for _ in 0..100 {
            assert!(!home.advance(3, plain()));
        }
        for (cause, site) in [
            (
                Condition::NoPower,
                Surroundings {
                    powered: false,
                    ..plain()
                },
            ),
            (
                Condition::NoWater,
                Surroundings {
                    watered: false,
                    ..plain()
                },
            ),
            (
                Condition::Noise,
                Surroundings {
                    noise: 200,
                    ..plain()
                },
            ),
            (
                Condition::DirtyAir,
                Surroundings {
                    air: 230,
                    ..plain()
                },
            ),
            (
                Condition::Unhappy,
                Surroundings {
                    mood: Some(20),
                    ..plain()
                },
            ),
        ] {
            for i in 1..=wait {
                assert_eq!(home.advance(3, site), i == wait);
            }
            assert_eq!(home.condition, cause);
            for _ in 0..wait {
                home.advance(3, plain());
            }
            assert_eq!(home, Care::default());
        }
    }

    #[test]
    fn high_value_needs_content_residents_and_a_home_must_pass_through_ordinary() {
        let mut home = Care::default();
        let good = Surroundings {
            land: 250,
            mood: Some(75),
            ..plain()
        };
        for mood in [None, Some(CONTENT[0] - 1)] {
            for _ in 0..100 {
                home.advance(0, Surroundings { mood, ..good });
            }
            assert_eq!(home, Care::default());
        }
        for _ in 0..delay(0) {
            home.advance(0, good);
        }
        assert_eq!(home.condition, Condition::WellKept);
        for _ in 0..100 {
            home.advance(
                0,
                Surroundings {
                    land: LAND[0] - 1,
                    mood: Some(CONTENT[0] - 1),
                    ..plain()
                },
            );
        }
        assert_eq!(home.condition, Condition::WellKept);
        for state in [Condition::Ordinary, Condition::Noise] {
            for _ in 0..delay(0) {
                home.advance(0, Surroundings { noise: 200, ..good });
            }
            assert_eq!(home.condition, state);
        }
    }

    #[test]
    fn borderline_hours_pause_each_direction_but_crossing_the_exit_undoes_progress() {
        for (earn, marginal, clear, end) in [
            (
                Surroundings {
                    land: LAND[0],
                    mood: Some(CONTENT[0]),
                    ..plain()
                },
                Surroundings {
                    land: LAND[1],
                    mood: Some(CONTENT[1]),
                    ..plain()
                },
                Surroundings {
                    land: LAND[1] - 1,
                    ..plain()
                },
                Condition::WellKept,
            ),
            (
                Surroundings {
                    noise: NOISE[0],
                    ..plain()
                },
                Surroundings {
                    noise: NOISE[1],
                    ..plain()
                },
                Surroundings {
                    noise: NOISE[1] - 1,
                    ..plain()
                },
                Condition::Noise,
            ),
        ] {
            let mut home = Care::default();
            for _ in 1..delay(3) {
                assert!(!home.advance(3, earn));
            }
            for _ in 0..100 {
                assert!(!home.advance(3, marginal));
            }
            assert!(!home.advance(3, clear));
            assert!(!home.advance(3, earn));
            assert!(home.advance(3, earn));
            assert_eq!(home.condition, end);
        }
    }

    #[test]
    fn a_power_cut_on_the_last_noisy_hour_does_not_stick_on_the_card() {
        let noisy = Surroundings {
            noise: 200,
            ..plain()
        };
        let mut home = Care::default();
        for _ in 0..47 {
            assert!(!home.advance(0, noisy));
        }
        assert!(home.advance(
            0,
            Surroundings {
                powered: false,
                ..noisy
            }
        ));
        assert!(!home.advance(0, noisy));
        assert_eq!(home.condition, Condition::Noise);
    }

    #[test]
    fn a_lasting_cause_outlasts_the_daily_traffic_cycle() {
        let noisy = Surroundings {
            noise: 200,
            ..plain()
        };
        let mut home = Care::default();
        for _ in 0..48 {
            home.advance(0, noisy);
        }
        for hour in 0..96 {
            let day = hour % 24 < 16;
            assert!(!home.advance(
                0,
                Surroundings {
                    noise: if day { 200 } else { 0 },
                    air: 175,
                    ..plain()
                }
            ));
            let cause = if hour < 16 {
                Condition::Noise
            } else {
                Condition::DirtyAir
            };
            assert_eq!(home.condition, cause);
        }
    }

    #[test]
    fn noise_replaces_a_night_outage_in_the_morning() {
        let noisy = Surroundings {
            noise: 200,
            ..plain()
        };
        let mut home = Care::default();
        for _ in 0..48 {
            home.advance(0, noisy);
        }
        home.advance(
            0,
            Surroundings {
                powered: false,
                ..plain()
            },
        );
        for _ in 0..7 {
            home.advance(0, plain());
            assert_eq!(home.condition, Condition::NoPower);
        }
        assert!(!home.advance(0, noisy));
        assert_eq!(home.condition, Condition::Noise);
    }

    #[test]
    fn rush_hour_alone_is_not_enough_and_neighbours_change_apart() {
        let mut street = [Care::default(); 32];
        for hour in 0..240 {
            let noise = if hour % 24 < 6 { 255 } else { 0 };
            for (id, c) in street.iter_mut().enumerate() {
                assert!(!c.advance(id as u32, Surroundings { noise, ..plain() }));
            }
        }
        for hour in 1..=80 {
            for (id, c) in street.iter_mut().enumerate() {
                if c.advance(
                    id as u32,
                    Surroundings {
                        noise: 255,
                        ..plain()
                    },
                ) {
                    assert!((48..=79).contains(&hour));
                }
            }
            if hour == 60 {
                assert!(
                    (5..25).contains(
                        &street
                            .iter()
                            .filter(|c| c.condition == Condition::Noise)
                            .count()
                    )
                );
            }
        }
        for hour in 0..240 {
            let noise = if hour % 24 < 6 { 255 } else { NOISE[0] - 1 };
            for (id, c) in street.iter_mut().enumerate() {
                assert!(!c.advance(id as u32, Surroundings { noise, ..plain() }));
                assert_eq!(c.condition, Condition::Noise);
            }
        }
    }
}
