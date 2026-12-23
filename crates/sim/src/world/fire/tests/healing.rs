//! Compare recutting around occupied and empty lots, then freeing the kept lots (0086).
use super::*;
use crate::road::RoadClass;

fn block(grown: bool) -> World {
    let mut w = lattice(2, 2);
    w.cfg.ignore_demand = true;
    assert!(w.apply(Command::FillBlock {
        x: 60.,
        y: 60.,
        zone: Zone::ResidentialLow
    }));
    if grown {
        advance(&mut w, 200);
    }
    let old = standing(&w);
    assert!(w.apply(Command::BuildRoad {
        ax: 50.,
        ay: 0.,
        bx: 70.,
        by: 120.,
        class: RoadClass::Street
    }));
    if grown {
        assert!(!standing(&w).is_empty());
        assert!(standing(&w).len() < old.len());
    }
    w
}

fn parcels(w: &World) -> Vec<Vec<u32>> {
    let mut parcels: Vec<_> = w
        .lots
        .active_lots()
        .map(|l| w.lots.cells(l).to_vec())
        .collect();
    parcels.sort();
    parcels
}

#[test]
fn a_vacancy_heals_the_same_ground_as_building_the_road_before_growth() {
    let mut vacant = block(false);
    let fresh = parcels(&vacant);
    vacant.lots = Default::default();
    vacant.update_lots(crate::world::zoning::Scope::Near(vacant.bounds()), true);
    assert_eq!(fresh, parcels(&vacant));
    let w = block(true);
    let saved = w.save().unwrap();
    let held = parcels(&w);
    let count = |lots: &[Vec<u32>]| lots.iter().map(Vec::len).sum::<usize>();
    assert!(
        count(&held) < count(&fresh),
        "{} held, {} fresh",
        count(&held),
        count(&fresh)
    );
    for how in ["bulldoze", "burn", "clear", "close"] {
        let mut w = World::load(&saved).unwrap();
        let points: Vec<_> = standing(&w)
            .iter()
            .map(|&b| w.buildings.middle(w.buildings.lot[b as usize]).unwrap())
            .collect();
        if how == "burn" || how == "clear" {
            for b in standing(&w) {
                w.start_fire(b, 0);
            }
            w.tick_fire();
            assert_eq!(parcels(&w), held);
        }
        match how {
            "close" => {
                assert!(w.apply(Command::PaintZone {
                    ax: 0.,
                    ay: 0.,
                    bx: 120.,
                    by: 120.,
                    zone: Zone::CommercialLow
                }));
                while !standing(&w).is_empty() && w.totals.tick < 3000 {
                    w.totals.tick += 1;
                    w.tick_closures();
                }
            }
            "burn" => {
                w.fire.ruin_until.fill(0);
                w.tick_fire();
            }
            _ => {
                for (x, y) in points {
                    assert!(w.apply(Command::DeleteRoad { x, y }));
                }
            }
        }
        assert!(standing(&w).is_empty());
        // A change to shops makes smaller lots than a fresh cut for houses.
        vacant.zones = w.zones.clone();
        vacant.lots = Default::default();
        vacant.update_lots(crate::world::zoning::Scope::Near(vacant.bounds()), true);
        assert_eq!(parcels(&w), parcels(&vacant), "{how}");
        let version = w.lots.version;
        for _ in 0..5 {
            w.totals.tick += 1;
            w.tick_closures();
            w.tick_fire();
        }
        assert_eq!(w.lots.version, version);
        assert!(w.apply(Command::Undo));
        assert!(w.apply(Command::Redo));
    }
}
