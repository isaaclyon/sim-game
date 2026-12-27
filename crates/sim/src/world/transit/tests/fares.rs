//! What fares do to who rides and to the city's money.
use super::*;
use crate::citizen::Education;
use crate::world::MAX_UNITS;

/// `town` with its line and four buses after two days at `fare`.
fn at(fare: Fare) -> World {
    let mut w = town();
    crosstown(&mut w);
    assert!(w.apply(Command::SetUnits {
        x: 60.0,
        y: 115.0,
        units: MAX_UNITS,
    }));
    assert_eq!(w.apply(Command::SetFare { fare }), fare != Fare::Free);
    w
}

fn riders_in_two_days(fare: Fare) -> u32 {
    let mut w = at(fare);
    let mut riders = 0;
    let mut before = 0;
    for _ in 0..96_000 {
        w.tick();
        let today = w.transit.boarded[0][0];
        riders += today.saturating_sub(before);
        before = today;
    }
    riders
}

#[test]
fn the_dearer_the_ride_the_fewer_take_it() {
    let [free, standard, high] = Fare::ALL.map(riders_in_two_days);
    assert!(
        free > standard && standard > high,
        "{free} {standard} {high}"
    );
    assert!(high > 0);
}

#[test]
fn everyone_who_gets_on_pays_once() {
    let mut w = at(Fare::High);
    run(&mut w, 1_000);
    let before = w.treasury.balance;
    w.collect_fares(3);
    assert_eq!(w.treasury.balance - before, 48);

    // The same town on the same tick, but for who pays: only boardings part the two balances.
    let mut paid = 0;
    let mut rode = 0;
    for _ in 0..30_000 {
        let (balance, boarded) = (w.treasury.balance, w.transit.boarded[0][0]);
        w.tick();
        let on = w.transit.boarded[0][0].saturating_sub(boarded);
        if on > 0 {
            rode += on;
            paid += w.treasury.balance - balance;
        }
    }
    // Taxes and upkeep settle on some of those ticks too, a few dollars at a time.
    let due = i64::from(rode) * Fare::High.dollars();
    assert!(rode > 10, "{rode}");
    assert!((paid - due).abs() < due / 2, "{paid} for {due}");
}

#[test]
fn a_fare_weighs_most_on_those_who_earn_least() {
    let mut w = at(Fare::Standard);
    run(&mut w, 1_500);
    let feels = [
        Education::None,
        Education::Primary,
        Education::HighSchool,
        Education::University,
    ]
    .map(|e| {
        w.citizens.education[0] = e;
        w.fare_feels_s(0)
    });
    assert!(feels.is_sorted_by(|a, b| a > b), "{feels:?}");
    assert!(w.apply(Command::SetFare { fare: Fare::Free }));
    assert_eq!(w.fare_feels_s(0), 0.0);
}

#[test]
fn a_card_says_who_the_fare_kept_off() {
    let mut w = at(Fare::High);
    let mut kept_off = 0;
    for _ in 0..20_000 {
        w.tick();
        for c in w.transit.priced_out.clone() {
            let Some(info) = w.citizen_info(c) else {
                continue;
            };
            kept_off += u32::from(info.priced_out);
            assert!(!info.priced_out || info.bus.is_none());
        }
    }
    assert!(kept_off > 0);
}

#[test]
fn a_fare_changes_the_hash_and_the_estimate() {
    let mut w = at(Fare::Free);
    w.transit.boarded[0] = [5, 240];
    let free = w.state_hash();
    assert_eq!(w.money().fares, 0);
    assert!(w.apply(Command::SetFare {
        fare: Fare::Standard
    }));
    assert!(!w.apply(Command::SetFare {
        fare: Fare::Standard
    }));
    assert_ne!(w.state_hash(), free);
    assert_eq!(w.money().fares, 80);
    assert_eq!(w.line_info(0).unwrap().fares, 80);
}
