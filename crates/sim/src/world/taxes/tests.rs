use super::*;
use crate::citizen::Education;
use crate::rng::Rng;
use crate::road::RoadNetwork;
use crate::world::SchoolKind;
use crate::zone::Zone;
use crate::{Command, Config};

/// A 4 × 1 row of 120 m blocks: homes in the first, `other` in the last.
fn town(other: Zone) -> World {
    let mut w = World::new(
        Config {
            ignore_demand: true,
            ..Config::default()
        },
        RoadNetwork::generate_lattice(5, 2, 120.0),
        Rng::new(3),
    );
    w.treasury.balance = 1_000_000;
    for (x, zone) in [(60.0, Zone::ResidentialLow), (180.0, other)] {
        // Painting nothing on bare land changes nothing.
        assert_eq!(
            w.apply(Command::FillBlock { x, y: 60.0, zone }),
            zone != Zone::None
        );
    }
    advance(&mut w, 3_000);
    w
}

fn advance(w: &mut World, ticks: u32) {
    for _ in 0..ticks {
        w.tick();
    }
}

fn homes(w: &World) -> Vec<BuildingId> {
    w.buildings
        .active_buildings()
        .filter(|&b| w.buildings.zone[b as usize].is_home())
        .collect()
}

#[test]
fn a_home_pays_by_land_value_from_fifty_cents_to_four_dollars() {
    assert_eq!(home_rate(0), 50);
    assert_eq!(home_rate(255), 400);
    let clean = home_rate(crate::pollution::LAND_BASE_BYTE);
    assert!((224..=227).contains(&clean), "{clean}");
}

#[test]
fn only_adults_and_filled_jobs_pay_and_schooling_raises_a_jobs_tax() {
    let mut w = town(Zone::CommercialLow);
    let s = w.stats();
    assert!(s.children > 0 && s.population > s.children);
    let payers: u32 = homes(&w).iter().map(|&b| w.building_tax(b).1).sum();
    assert_eq!(payers, s.population - s.children);

    let worker = (0..w.citizens.active.len())
        .find(|&i| w.citizens.active[i] && w.citizens.job[i].is_some())
        .expect("someone works");
    let job = w.citizens.job[worker].unwrap();
    let mut paid = Vec::new();
    for level in [
        Education::None,
        Education::Primary,
        Education::HighSchool,
        Education::University,
    ] {
        w.citizens.education[worker] = level;
        paid.push(w.building_tax(job).0);
    }
    assert_eq!(paid[1] - paid[0], 50);
    assert_eq!(paid[2] - paid[1], 50);
    assert_eq!(paid[3] - paid[2], 100);
}

#[test]
fn shops_nearby_raise_land_value_and_the_card_says_so() {
    let shops = town(Zone::CommercialLow);
    let none = town(Zone::None);
    let mean = |w: &World| {
        let all: Vec<u32> = homes(w)
            .iter()
            .map(|&b| u32::from(w.home_site(b).unwrap().0))
            .collect();
        all.iter().sum::<u32>() / all.len() as u32
    };
    assert!(mean(&shops) > mean(&none) + 25, "{}", mean(&shops));
    let near = |w: &World| {
        homes(w)
            .iter()
            .any(|&b| w.home_site(b).unwrap().1 & SITE_SHOPS != 0)
    };
    assert!(near(&shops) && !near(&none));
}

#[test]
fn a_shops_worth_fades_with_distance_to_nothing() {
    let w = town(Zone::CommercialLow);
    let access = w.shop_access();
    let at = |x: f32| access[w.pollution.cell_at(x, 60.0).unwrap()];
    assert!(at(180.0) > 0.8, "{}", at(180.0));
    assert!(at(60.0) < at(180.0) && at(60.0) > 0.2, "{}", at(60.0));
    assert!(at(300.0) > 0.0 && at(470.0) == 0.0);
    for (c, &value) in access.iter().enumerate() {
        assert_eq!(w.shop_in_reach(&[c]), value > 0.0, "cell {c}");
    }
    assert_eq!(town(Zone::None).shop_access().iter().sum::<f32>(), 0.0);
}

#[test]
fn each_kind_of_school_raises_a_home_once() {
    let mut w = town(Zone::None);
    let b = homes(&w)[0];
    let land = |w: &World| i32::from(w.home_site(b).unwrap().0);
    let before = land(&w);
    let mut school = |kind, x| {
        assert!(w.apply(Command::PlaceSchool { kind, x, y: 140.0 }));
        advance(&mut w, 200);
        land(&w)
    };
    let primary = school(SchoolKind::Primary, 180.0);
    let second = school(SchoolKind::Primary, 300.0);
    let high = school(SchoolKind::High, 420.0);
    // One step is 4% of 255; traffic noise moves the rest by a little.
    assert!((6..=14).contains(&(primary - before)), "{before} {primary}");
    assert!((second - primary).abs() <= 4, "{primary} {second}");
    assert!((6..=14).contains(&(high - second)), "{second} {high}");
    assert_eq!(
        w.home_site(b).unwrap().1 & (SITE_PRIMARY | SITE_HIGH),
        SITE_PRIMARY | SITE_HIGH
    );
}

#[test]
fn the_tax_map_covers_every_building_and_reading_changes_nothing() {
    let mut w = town(Zone::CommercialLow);
    assert!(w.apply(Command::PlaceSchool {
        kind: SchoolKind::Primary,
        x: 420.0,
        y: 140.0
    }));
    advance(&mut w, 200);
    let hash = w.state_hash();
    for (b, &tax) in w.tax_by_building().iter().enumerate() {
        if w.buildings.active[b] {
            assert_eq!(w.building_tax(b as u32), tax, "building {b}");
        }
    }
    let mut out = Vec::new();
    w.write_tax_map(&mut out);
    let (mut i, mut buildings) = (0, 0);
    while i < out.len() {
        assert!(
            out[i] == -1.0 || (0.0..=1.0).contains(&out[i]),
            "{}",
            out[i]
        );
        i += 2 + 2 * out[i + 1] as usize;
        buildings += 1;
    }
    assert_eq!(buildings, w.buildings.active_buildings().count());
    assert_eq!(w.state_hash(), hash);
}

#[test]
fn half_dollars_are_paid_in_full() {
    let mut w = town(Zone::None);
    // One unschooled adult on worthless land, with no other money moving but the grant.
    for i in 0..w.citizens.active.len() {
        w.citizens.child[i] = true;
    }
    let one = (0..w.citizens.active.len())
        .find(|&i| w.citizens.active[i])
        .unwrap();
    w.citizens.child[one] = false;
    w.pollution.ground.fill(u16::MAX);
    w.pollution.derive(&w.pollution.sources());
    let m = w.money();
    assert!((50..=100).contains(&m.home_tax_cents), "{m:?}");
    // Settle 120 clock minutes at this rate, wherever the clock stands.
    let (start, carry) = (w.treasury.balance, w.treasury.carry);
    let rate = m.home_tax_cents + (m.grant - m.upkeep - m.utilities) * 100;
    let mut settled = 0;
    while settled < 120 {
        let minute = |t: u64| crate::clock::clock_seconds(t, w.cfg.dt) / 60;
        let tick = w.totals.tick;
        settled += (minute(tick) - minute(tick - 1)) as i64;
        w.settle_money();
        w.totals.tick += 1;
    }
    let owed = rate * settled + carry;
    assert_eq!(w.treasury.balance - start, owed.div_euclid(6_000));
}
