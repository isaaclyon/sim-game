//! Stateless per-citizen traits and deterministic decision variance.
//!
//! Every citizen's temperament is derived purely from `(seed, CitizenId)` via `rng::mix` — no
//! extra SoA columns, no save-format overhead, and no perturbation of the mutable `Rng` stream.
//!
//! Three layers work together:
//! 1. **Shared latent axes** (`patience`, `thrift`, `active`, `reach`) in `[0, 1)` with a
//!    bell-shaped (triangular) distribution so most citizens sit near average with realistic tails,
//!    giving coherent preferences across modes, parking, cycling, jobs and outings.
//! 2. **Deterministic noisy utility (Gumbel-max)** so discrete choices (jobs, outings, parking
//!    spots) split smoothly without order-dependent mutable RNG draws or sharp cliffs.
//! 3. **Two timescales**: fixed-for-life identity draws vs. per-day / per-trip moment draws.

use crate::citizen::{CitizenId, Education};
use crate::rng::mix;

// Axis salts (fixed-for-life identity).
const PATIENCE_SALT: u64 = 0x7061_7469_656e_6365;
const THRIFT_SALT: u64 = 0x7468_7269_6674_0001;
const ACTIVE_SALT: u64 = 0x6163_7469_7665_0002;
const REACH_SALT: u64 = 0x7265_6163_6800_0003;

// Residual / domain salts.
const BUS_RESIDUAL_SALT: u64 = 0x6275_7365;
const RIDER_SALT: u64 = 0x6269_6b65;
const PARK_WALK_SALT: u64 = 0x7061_726b;
const ROUTE_TASTE_SALT: u64 = 0x726f_7574;

// Publicly-used moment / choice salts.
pub(crate) const OUTING_SALT: u64 = 0x6f75_7469;
pub(crate) const CRUISE_SALT: u64 = 0x6372_7569;
pub(crate) const SCHOOL_OUT_SALT: u64 = 0x6265_6c6c;
pub(crate) const JOB_CHOICE_SALT: u64 = 0x6a6f_6273_0001;
pub(crate) const OUTING_CHOICE_SALT: u64 = 0x6f75_7463_0002;
pub(crate) const PARK_CHOICE_SALT: u64 = 0x7061_7263_0003;

/// The slowest bus any car owner takes, against the drive: this many drives longer, or this many
/// seconds if that is more (ADR 0072). In a busy town a bus to work takes some 80% longer than
/// the drive, so people have to differ by more than that for a fare, a parking fee or a bus lane to
/// tip many of them (docs/POLICY-SPEC.md). Counted in drives, a short hop on empty streets stays one by car.
const MOST_BUS_TASTE: f32 = 1.75;
const LEAST_BUS_TASTE_S: f32 = 90.0;
/// Stands in for a drive that cannot be made at all, seconds.
const FAR_S: f32 = 1e6;
/// How much longer a dollar makes a trip feel to someone who finished primary school, seconds, from
/// the least thrifty to the most. It holds for every price: fares and parking alike.
const DOLLAR_S: (f32, f32) = (10.0, 30.0);
/// Felt-metre riding ranges for car owners and people without a car (ADR 0070).
const OWNER_RIDE_M: (f32, f32) = (500.0, 3_000.0);
const CARLESS_RIDE_M: (f32, f32) = (1_500.0, 7_500.0);
/// Score cutoff on `0.65 * active + 0.35 * residual` that yields ~60% adult cyclists.
const RIDER_CUTOFF: f32 = 0.453;

/// Stateless, deterministic temperament of a single citizen.
#[derive(Clone, Copy, Debug)]
pub struct Traits {
    /// 0 = impatient (hates jams, waits and cruising), 1 = patient.
    pub patience: f32,
    /// 0 = price-insensitive, 1 = thrifty (avoids parking fees, favours transit).
    pub thrift: f32,
    /// 0 = sedentary, 1 = active (rides bikes, walks farther from parking).
    pub active: f32,
    /// 0 = homebody (prefers nearby jobs and venues), 1 = explorer (willing to travel farther).
    pub reach: f32,
    seed: u64,
    citizen: CitizenId,
}

impl Traits {
    /// Derives `c`'s fixed-for-life traits from the city `seed` and `c`.
    pub fn of(seed: u64, c: CitizenId) -> Self {
        Self {
            patience: bell(seed, c, PATIENCE_SALT),
            thrift: bell(seed, c, THRIFT_SALT),
            active: bell(seed, c, ACTIVE_SALT),
            reach: bell(seed, c, REACH_SALT),
            seed,
            citizen: c,
        }
    }

    /// Extra seconds a car owner is willing to spend on a bus over a drive of `drive_s` (ADR 0072).
    /// Patient, thrifty citizens accept a slower bus more readily.
    pub fn bus_taste_s(&self, drive_s: f32) -> f32 {
        let res = unit(identity_draw(self.seed, self.citizen, BUS_RESIDUAL_SALT));
        let score = 0.45 * self.patience + 0.35 * self.thrift + 0.20 * res;
        score * (drive_s.min(FAR_S) * MOST_BUS_TASTE).max(LEAST_BUS_TASTE_S)
    }

    /// Multiplier on congestion/rush delay when weighing a drive against other modes (`0.95..=1.25`).
    /// Impatient citizens weight traffic jams more heavily and switch off driving sooner.
    pub fn traffic_aversion(&self) -> f32 {
        1.25 - 0.30 * self.patience
    }

    /// Maximum bike ride in felt metres (ADR 0070); `0.0` if this citizen does not cycle.
    /// Correlated with `active` so active citizens are both more likely to ride and ride farther,
    /// while casual cyclists still span the lower end of the range.
    pub fn ride_limit(&self, owns_car: bool) -> f32 {
        let draw = identity_draw(self.seed, self.citizen, RIDER_SALT);
        let res_will = unit(draw);
        let will = 0.65 * self.active + 0.35 * res_will;
        if will < RIDER_CUTOFF {
            return 0.0;
        }
        let (lo, hi) = if owns_car {
            OWNER_RIDE_M
        } else {
            CARLESS_RIDE_M
        };
        let res_dist = unit(mix(draw, 1));
        let t = res_dist.powf(1.57 - self.active);
        lo + (hi - lo) * t
    }

    /// Straight-line walking tolerance from a parking spot to a destination (`100..=350` m).
    /// Active citizens tolerate a longer walk from parking.
    pub fn parking_walk_m(&self) -> f32 {
        let res = unit(identity_draw(self.seed, self.citizen, PARK_WALK_SALT));
        let t = 0.70 * self.active + 0.30 * res;
        100.0 + 250.0 * t
    }

    /// How many seconds longer a dollar makes a trip feel (`4.0..=60.0`, 20 for the middle of those
    /// who finished primary school). It weighs more on the thrifty, and on those whose schooling
    /// earns them less, in step with what their jobs pay in tax (ADR 0060).
    pub fn dollar_s(&self, schooling: Education) -> f32 {
        let dearness = match schooling {
            Education::None => 2.0,
            Education::Primary => 1.0,
            Education::HighSchool => 0.67,
            Education::University => 0.4,
        };
        let (least, most) = DOLLAR_S;
        (least + (most - least) * self.thrift) * dearness
    }

    /// Distance tolerance multiplier (`0.55..=1.65`, centred near `1.0`) for job choice.
    /// Homebodies strongly favour nearby jobs; explorers accept longer commutes.
    pub fn commute_scale(&self) -> f32 {
        0.55 + 1.10 * self.reach
    }

    /// Distance tolerance multiplier (`0.60..=1.50`, centred near `1.0`) for shops and parks.
    pub fn outing_scale(&self) -> f32 {
        0.60 + 0.90 * self.reach
    }

    /// Gentle signed percentage-point adjustment (`-12..=+12`) to daily outing likelihood.
    pub fn outing_chance_delta(&self) -> i32 {
        let centered = 0.5 * (self.reach + self.active) - 0.5;
        (centered * 24.0).round() as i32
    }

    /// Fixed-for-life hash for `self` under a domain `salt`.
    pub fn identity_draw(&self, salt: u64) -> u64 {
        identity_draw(self.seed, self.citizen, salt)
    }

    /// Per-day or per-trip hash for `self` under `salt` and `epoch`.
    pub fn moment(&self, salt: u64, epoch: u64) -> u64 {
        moment_draw(self.seed, self.citizen, salt, epoch)
    }

    /// Deterministic Gumbel(0, 1) noise for soft utility (`argmax(score + T * gumbel)` = softmax).
    /// Order-independent when `option` is a stable entity ID.
    pub fn gumbel(&self, salt: u64, option: u64, epoch: u64) -> f32 {
        gumbel(self.seed, self.citizen, salt, option, epoch)
    }
}

/// Fixed-for-life hash for citizen `c` under `salt`.
pub(crate) fn identity_draw(seed: u64, c: CitizenId, salt: u64) -> u64 {
    mix(seed ^ salt, u64::from(c))
}

/// Per-day or per-trip hash for citizen `c` under `salt` and `epoch`.
pub(crate) fn moment_draw(seed: u64, c: CitizenId, salt: u64, epoch: u64) -> u64 {
    mix(seed ^ salt ^ mix(epoch, salt), u64::from(c))
}

/// Deterministic Gumbel(0, 1) variate keyed by `(seed, citizen, salt, option, epoch)`.
/// Strictly finite because the uniform input is centred away from 0 and 1.
pub(crate) fn gumbel(seed: u64, c: CitizenId, salt: u64, option: u64, epoch: u64) -> f32 {
    let h = mix(
        seed ^ salt ^ mix(epoch, option),
        (u64::from(c) << 32) ^ option,
    );
    // Midpoint in (0, 1) over 2^24 buckets: never 0.0 or 1.0, so `-ln(-ln(u))` is always finite.
    let u = ((h >> 40) as f32 + 0.5) / (1u64 << 24) as f32;
    -(-u.ln()).ln()
}

/// Stable route-taste seed for a driver: derived from the citizen's identity when a citizen is
/// driving, or from the vehicle's `agent` ID for non-citizen vehicles (e.g. fire trucks).
pub(crate) fn driver_seed(seed: u64, citizen: Option<CitizenId>, agent: u32) -> u64 {
    match citizen {
        Some(c) => identity_draw(seed, c, ROUTE_TASTE_SALT),
        None => mix(seed ^ ROUTE_TASTE_SALT, u64::from(agent)),
    }
}

/// Uniform float in `[0, 1)` from the top 24 bits of a mixed `u64`.
fn unit(h: u64) -> f32 {
    (h >> 40) as f32 / (1u64 << 24) as f32
}

/// Symmetric triangular (Irwin-Hall 2) value in `[0, 1)` centred at `0.5`.
fn bell(seed: u64, c: CitizenId, salt: u64) -> f32 {
    let h = identity_draw(seed, c, salt);
    let a = unit(h);
    let b = unit(mix(h, salt));
    0.5 * (a + b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traits_are_deterministic_and_bounded() {
        let seed = 42;
        for c in 0..1_000 {
            let a = Traits::of(seed, c);
            let b = Traits::of(seed, c);
            assert_eq!(a.patience, b.patience);
            assert_eq!(a.thrift, b.thrift);
            assert_eq!(a.active, b.active);
            assert_eq!(a.reach, b.reach);
            assert!((0.0..1.0).contains(&a.patience));
            assert!((0.0..1.0).contains(&a.thrift));
            assert!((0.0..1.0).contains(&a.active));
            assert!((0.0..1.0).contains(&a.reach));
            assert!((0.0..=175.0).contains(&a.bus_taste_s(100.0)));
            assert!((0.95..=1.25).contains(&a.traffic_aversion()));
            assert!((100.0..=350.0).contains(&a.parking_walk_m()));
            assert!((10.0..=30.0).contains(&a.dollar_s(Education::Primary)));
            assert!(a.bus_taste_s(20.0) <= a.bus_taste_s(300.0));
            assert!(a.bus_taste_s(f32::INFINITY).is_finite());
            assert!(a.dollar_s(Education::None) > a.dollar_s(Education::University));
            assert!((0.55..=1.65).contains(&a.commute_scale()));
            assert!((0.60..=1.50).contains(&a.outing_scale()));
        }
    }

    #[test]
    fn rider_share_stays_near_sixty_percent_and_correlates_with_active() {
        let n = 10_000u32;
        let mut riders = 0u32;
        let (mut active_riders, mut active_non) = (0.0f64, 0.0f64);
        for c in 0..n {
            let t = Traits::of(7, c);
            if t.ride_limit(true) > 0.0 {
                riders += 1;
                active_riders += f64::from(t.active);
            } else {
                active_non += f64::from(t.active);
            }
        }
        let share = riders as f64 / n as f64;
        assert!(
            (0.57..=0.63).contains(&share),
            "expected ~60% riders, got {share:.4}"
        );
        let mean_riders = active_riders / riders as f64;
        let mean_non = active_non / (n - riders) as f64;
        assert!(
            mean_riders > mean_non + 0.12,
            "riders should be meaningfully more active: {mean_riders:.3} vs {mean_non:.3}"
        );
    }

    #[test]
    fn gumbel_is_finite_and_has_expected_mean() {
        let n = 10_000u32;
        let mut sum = 0.0f64;
        for c in 0..n {
            let g = gumbel(123, c, JOB_CHOICE_SALT, u64::from(c % 17), 3);
            assert!(g.is_finite());
            sum += f64::from(g);
        }
        // Euler-Mascheroni constant gamma ≈ 0.5772
        let mean = sum / n as f64;
        assert!((0.50..=0.66).contains(&mean), "mean {mean:.4}");
    }

    #[test]
    fn traits_produce_coherent_preferences_across_decisions() {
        let (mut active_walk, mut sedentary_walk) = (0.0f64, 0.0f64);
        let (mut thrifty_fee, mut spend_fee) = (0.0f64, 0.0f64);
        let (mut thrifty_bus, mut spend_bus) = (0.0f64, 0.0f64);
        let (mut patient_jam, mut impatient_jam) = (0.0f64, 0.0f64);
        let (mut n_act, mut n_sed, mut n_thr, mut n_spd, mut n_pat, mut n_imp) =
            (0u32, 0u32, 0u32, 0u32, 0u32, 0u32);
        let mut casual_riders = 0u32;
        for c in 0..5_000 {
            let t = Traits::of(99, c);
            let ride = t.ride_limit(true);
            if (500.0..=1_400.0).contains(&ride) {
                casual_riders += 1;
            }
            if t.active > 0.7 {
                active_walk += f64::from(t.parking_walk_m());
                n_act += 1;
            } else if t.active < 0.3 {
                sedentary_walk += f64::from(t.parking_walk_m());
                n_sed += 1;
            }
            if t.thrift > 0.7 {
                thrifty_fee += f64::from(t.dollar_s(Education::Primary));
                thrifty_bus += f64::from(t.bus_taste_s(300.0));
                n_thr += 1;
            } else if t.thrift < 0.3 {
                spend_fee += f64::from(t.dollar_s(Education::Primary));
                spend_bus += f64::from(t.bus_taste_s(300.0));
                n_spd += 1;
            }
            if t.patience > 0.7 {
                patient_jam += f64::from(t.traffic_aversion());
                n_pat += 1;
            } else if t.patience < 0.3 {
                impatient_jam += f64::from(t.traffic_aversion());
                n_imp += 1;
            }
        }
        assert!(casual_riders > 400, "casual riders {casual_riders}");
        assert!(active_walk / n_act as f64 > sedentary_walk / n_sed as f64 + 60.0);
        assert!(thrifty_fee / n_thr as f64 > spend_fee / n_spd as f64 + 8.0);
        assert!(thrifty_bus / n_thr as f64 > spend_bus / n_spd as f64 + 10.0);
        assert!(impatient_jam / n_imp as f64 > patient_jam / n_pat as f64 + 0.12);
    }

    #[test]
    fn moment_varies_across_epochs_and_gumbel_splits_close_options() {
        let t = Traits::of(11, 7);
        let d0 = t.moment(OUTING_SALT, 0);
        let d1 = t.moment(OUTING_SALT, 1);
        assert_ne!(d0, d1);
        assert_eq!(d0, t.moment(OUTING_SALT, 0));

        // Softmax check: option A (score 0.4) vs option B (score 0.0) at T = 0.5
        // should split roughly 69% / 31%, not 100% / 0%.
        let mut a_wins = 0u32;
        for epoch in 0..2_000u64 {
            let a = 0.4 + 0.5 * t.gumbel(JOB_CHOICE_SALT, 10, epoch);
            let b = 0.0 + 0.5 * t.gumbel(JOB_CHOICE_SALT, 20, epoch);
            if a > b {
                a_wins += 1;
            }
        }
        let share = a_wins as f64 / 2_000.0;
        assert!((0.63..=0.75).contains(&share), "A win share {share:.3}");
    }
}
