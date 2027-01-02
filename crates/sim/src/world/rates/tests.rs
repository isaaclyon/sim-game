use super::*;
use crate::world::Policy;
use crate::world::happiness::{COMPLAINTS, Complaint};
use crate::{Command, Config};

const DAY: u64 = 48_000;

/// Homes, shops and factories on a small lattice, grown for a few minutes without regard to demand.
fn town() -> World {
    let mut w = World::new(
        Config {
            ignore_demand: true,
            ..Config::default()
        },
        crate::road::RoadNetwork::generate_lattice(4, 3, 120.0),
        crate::rng::Rng::new(1),
    );
    for (x, zone) in [
        (50.0, Zone::ResidentialLow),
        (170.0, Zone::CommercialLow),
        (290.0, Zone::IndustrialLow),
    ] {
        assert!(w.apply(Command::FillBlock { x, y: 50.0, zone }));
    }
    for _ in 0..3_000 {
        w.tick();
    }
    assert!(w.taxes_by_payer().iter().all(|&cents| cents > 0));
    w
}

/// Decides in the next session with room, whatever was decided before.
fn decide(w: &mut World, policy: Policy, level: u8) {
    w.council = Default::default();
    assert!(w.apply(Command::Enact { policy, level }));
}

#[test]
fn each_rate_moves_only_its_own_taxes_by_about_a_quarter() {
    let mut w = town();
    let normal = w.taxes_by_payer();
    for (p, policy) in [Policy::HomeTaxes, Policy::TradeTaxes, Policy::IndustryTaxes]
        .into_iter()
        .enumerate()
    {
        for (level, share) in [(0, 0.75), (2, 1.25)] {
            decide(&mut w, policy, level);
            let now = w.taxes_by_payer();
            for other in (0..3).filter(|&o| o != p) {
                assert_eq!(now[other], normal[other]);
            }
            let ratio = now[p] as f64 / normal[p] as f64;
            assert!((ratio - share).abs() < 0.01, "{policy:?} {level}: {ratio}");
        }
        decide(&mut w, policy, 1);
    }
    assert_eq!(w.taxes_by_payer(), normal);
}

#[test]
fn the_cards_of_buildings_add_up_to_the_total_at_any_rate() {
    let mut w = town();
    decide(&mut w, Policy::HomeTaxes, 2);
    decide(&mut w, Policy::TradeTaxes, 0);
    decide(&mut w, Policy::IndustryTaxes, 2);
    let cards: i64 = (w.buildings.active_buildings())
        .map(|b| i64::from(w.building_tax(b).0))
        .sum();
    assert_eq!(cards, w.taxes_by_payer().iter().sum::<i64>());
}

#[test]
fn adults_mind_high_home_taxes_and_children_do_not() {
    let mut w = town();
    let of = |w: &World, child: bool| {
        (0..w.citizens.active.len())
            .find(|&c| w.citizens.active[c] && w.citizens.child[c] == child)
            .unwrap() as u32
    };
    let (adult, child) = (of(&w, false), of(&w, true));
    let [before, young] = [adult, child].map(|c| w.citizen_mood(c).0);
    decide(&mut w, Policy::HomeTaxes, 2);
    let (mood, why) = w.citizen_mood(adult);
    assert_eq!(i32::from(before) - i32::from(mood), HOME_TAX_MOOD);
    assert!(why.list().contains(&Complaint::HighTaxes));
    assert_eq!(w.citizen_mood(child).0, young);
    let adults = w.residents.population - w.residents.children;
    assert_eq!(w.happiness_stats().high_taxes, adults);
    assert_eq!(w.happiness_stats().complaints.len(), COMPLAINTS);
    decide(&mut w, Policy::HomeTaxes, 0);
    assert!(w.citizen_mood(adult).0 > before);
    assert_eq!(w.happiness_stats().high_taxes, 0);
}

#[test]
fn businesses_want_less_at_high_rates_and_more_at_low_ones() {
    let mut w = town();
    w.residents.population = 1_000;
    let want = |w: &World| (w.demand().commercial, w.demand().industrial);
    let (shops, industry) = want(&w);
    decide(&mut w, Policy::TradeTaxes, 2);
    assert_eq!(want(&w), (shops - 60, industry), "15% of 400 jobs");
    decide(&mut w, Policy::IndustryTaxes, 0);
    assert_eq!(want(&w), (shops - 60, industry + 90), "15% of 600 jobs");
}

#[test]
fn running_a_town_costs_by_the_resident_after_the_first_five_hundred() {
    let mut w = World::empty(Config::default(), 10, 10);
    for (people, cost) in [(0, 0), (500, 0), (502, 5), (7_000, 16_250)] {
        w.residents.population = people;
        assert_eq!(w.money().running, cost);
    }
    // And it is paid: a clock hour is 2,000 ticks.
    w.residents.population = 1_300;
    let before = w.money();
    assert_eq!(before.running, before.grant);
    w.totals.tick = DAY;
    for _ in 0..2_000 {
        w.totals.tick += 1;
        w.settle_money();
    }
    assert_eq!(w.money().balance, before.balance);
}

#[test]
fn rates_are_saved_and_count_in_the_hash() {
    let mut w = town();
    let normal = w.state_hash();
    w.tax_rates.set(Payer::Trade, 2);
    assert_ne!(w.state_hash(), normal);
    let loaded = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(loaded.tax_rates, w.tax_rates);
    assert_eq!(loaded.state_hash(), w.state_hash());
    w.tax_rates.0[0] = 3;
    assert!(World::load(&w.save().unwrap()).is_err(), "no such level");
}
