use super::*;
#[test]
fn country() {
    for seed in [1, 2, 3] {
        let mut w = World::empty(
            crate::Config {
                seed,
                ..Default::default()
            },
            60,
            60,
        )
        .with_countryside(Some(45));
        assert!(
            !w.farms.yards.is_empty(),
            "seed {seed}, {} fields, {} roads",
            w.farms.fields.len(),
            w.roads.active_roads().count()
        );
        assert!(w.residents.population > 0);
        for _ in 0..100 {
            w.tick();
        }
        let save = w.save().unwrap();
        let mut loaded = World::load(&save).unwrap();
        assert_eq!(w.state_hash(), loaded.state_hash());
        for _ in 0..100 {
            w.tick();
            loaded.tick();
        }
        assert_eq!(w.state_hash(), loaded.state_hash());
    }
}
#[test]
fn clearing_fallow_and_protection() {
    let mut w = World::empty(Default::default(), 30, 30);
    let click = |w: &mut World, action, x| {
        w.apply(Command::Farm {
            action,
            path: vec![(x, 520.)],
        })
    };
    assert!(!click(&mut w, 0, 500.));
    let cash = w.money().balance;
    assert!(click(&mut w, 1, 500.));
    assert!(w.money().balance < cash);
    assert!(!click(&mut w, 1, 500.));
    assert!(click(&mut w, 1, 580.));
    assert!(w.apply(Command::BuildRoad {
        ax: 380.,
        ay: 470.,
        bx: 740.,
        by: 470.,
        class: RoadClass::Street
    }));
    assert!(!click(&mut w, 0, 500.));
    let t = w
        .farms
        .fields
        .iter()
        .map(|f| f.ready.unwrap())
        .max()
        .unwrap();
    for _ in 0..t {
        w.tick();
    }
    assert!(w.apply(Command::Farm {
        action: 0,
        path: vec![(500., 520.), (600., 520.)]
    }));
    assert_eq!(w.farms.yards.len(), 1);
    assert!(w.farms.fields.iter().all(|f| f.barn.is_some()));
    assert!(click(&mut w, 2, 500.));
    assert!(!click(&mut w, 3, 500.));
    assert!(click(&mut w, 3, 580.));
    assert_eq!(w.farms.yards.len(), 1);
    assert!(click(&mut w, 2, 500.));
    assert!(click(&mut w, 3, 500.));
    assert!(w.farms.yards.is_empty());
    World::load(&w.save().unwrap()).unwrap();
}
#[test]
fn no_farms_means_no_fields() {
    let w = World::empty(Default::default(), 40, 40).with_countryside(Some(0));
    assert!(w.fields().is_empty());
    assert_eq!(w.residents.population, 0);
}

#[test]
fn land_can_be_reclaimed_after_development_but_never_for_free() {
    let mut w = World::empty(Default::default(), 30, 30);
    let path = vec![(500., 500.), (610., 610.)];
    let quote = w.farm_preview(1, &path);
    assert_eq!(quote.len(), 3 + 4 * 8);
    let price = quote[0] as i64;
    let prepare = Command::Farm { action: 1, path };
    w.treasury.balance = price - 1;
    let hash = w.state_hash();
    assert!(!w.apply(prepare.clone()));
    assert_eq!(hash, w.state_hash());
    w.treasury.balance = price;
    assert!(w.apply(prepare));
    assert_eq!(w.money().balance, 0);
    let protect = Command::Farm {
        action: 2,
        path: vec![(505., 505.)],
    };
    let zone = |zone| Command::ZoneSweep {
        pick: crate::Pick::Area,
        path: vec![(500., 500.), (531., 531.)],
        zone,
    };
    let soil = w.farms.fields[0].fertility;
    assert!(w.apply(protect.clone()));
    assert!(!w.apply(zone(Zone::Homes)));
    assert!(w.apply(protect));
    assert!(w.apply(zone(Zone::Homes)));
    assert_eq!(w.farms.fields[0].ready, None);
    assert!(w.apply(zone(Zone::None)));
    w.treasury.balance = price;
    assert!(w.apply(Command::Farm {
        action: 1,
        path: vec![(500., 500.)]
    }));
    assert_eq!(w.farms.fields.len(), 4);
    assert_eq!(w.farms.fields[0].fertility, soil);
    assert!(w.farms.fields[0].ready.unwrap() > w.tick_count());
}
#[test]
fn village_jobs_and_goods_come_from_the_farm() {
    let mut w = World::empty(Default::default(), 60, 60).with_countryside(Some(35));
    let (&b, &home) = w.farms.yards.first_key_value().unwrap();
    for _ in 0..2000 {
        w.tick();
    }
    assert!(w.building_info(b).unwrap().workers > 0);
    assert!(
        w.building_people(home, 5)
            .iter()
            .any(|&c| w.citizens.job[c as usize] == Some(b))
    );
    assert!(w.goods_at(b).is_some());
    assert!(w.outlook(b).is_none());
}
#[test]
fn a_new_farm_works_its_field_once_the_barn_stands() {
    let mut w = World::empty(Default::default(), 30, 30).with_construction();
    let farm = |action| Command::Farm {
        action,
        path: vec![(500., 520.)],
    };
    assert!(w.apply(farm(1)));
    assert!(w.apply(Command::BuildRoad {
        ax: 380.,
        ay: 470.,
        bx: 740.,
        by: 470.,
        class: RoadClass::Street
    }));
    for _ in 0..w.farms.fields[0].ready.unwrap() {
        w.tick();
    }
    assert!(w.apply(farm(0)));
    let barn = w.farms.fields[0].barn.unwrap();
    let opens = w.works(barn).unwrap().until;
    assert_eq!(w.fields()[0], 2.);
    while w.tick_count() <= opens {
        w.tick();
    }
    assert_eq!(w.fields()[0], 3.);
}

#[test]
fn crops_follow_the_year() {
    let year = |crop| [0.0, 0.3, 1.0, 1.7, 2.3, 2.9, 3.5].map(|y| crop_stage(crop, y));
    assert_eq!(year(0), [1, 2, 2, 3, 4, 0, 1]);
    assert_eq!(year(1), [0, 1, 2, 3, 4, 0, 0]);
    // A field that is late at new year is still in the old one.
    assert_eq!(crop_stage(1, -0.36), crop_stage(1, 3.64));
}
