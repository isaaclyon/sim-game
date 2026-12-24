//! Wider roads take ground up to their sidewalks (ADR 0079).
mod corners;
mod joins;
use super::*;
use crate::frontage::{kerb, taken};
use crate::geometry::{Point, dist, lerp, project};
use crate::power::PlantKind;
use crate::water::WaterKind;

fn town(net: RoadNetwork) -> World {
    let mut w = World::new(
        Config {
            ignore_demand: true,
            ..Config::default()
        },
        net,
        Rng::new(5),
    );
    assert!(w.apply(Command::UnlockAll));
    w.apply(Command::SetFires { on: false });
    w
}

fn grow(w: &mut World) {
    for _ in 0..1500 {
        w.tick();
    }
}

fn change(x: f32, y: f32, class: RoadClass) -> Command {
    Command::SetRoadClass { x, y, class }
}

fn standing(w: &World) -> Vec<u32> {
    w.buildings.active_buildings().collect()
}

/// Check every wall against the sampled road, independently of the polygon subtraction.
fn check(w: &World, x: f32, y: f32) {
    let r = crate::snap::bulldoze_target(&w.roads, x, y).unwrap();
    let width = kerb(w.roads.road_class(r));
    let check = |ring: &[Point]| {
        for (_, a, _, b) in w.roads.shape(r).segments() {
            for (&p, &q) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                let steps = (dist(p, q) * 2.).ceil() as usize;
                for k in 0..steps {
                    let t = lerp(p, q, k as f32 / steps as f32);
                    assert!(
                        dist(t, lerp(a, b, project(a, b, t))) >= width - 0.01,
                        "{t:?} inside {r}"
                    );
                }
            }
        }
    };
    for b in standing(w) {
        check(w.buildings.footprint(b));
    }
    for l in w.lots.active_lots() {
        check(w.lots.outline(l));
    }
}

/// The preview must be read-only and match the actual footprints removed in ID order.
fn upgrade(w: &mut World, raw: &[f32], class: RoadClass) -> usize {
    let before = standing(w);
    let hash = w.state_hash();
    let mut preview = Vec::new();
    w.write_clearance(raw, class, &mut preview);
    assert_eq!(hash, w.state_hash());
    let cmd = if let &[x, y] = raw {
        change(x, y, class)
    } else {
        w.draft_command(raw, class).unwrap()
    };
    assert!(w.apply(cmd));
    let mut actual = vec![0.];
    for b in before {
        if !w.buildings.active[b as usize] {
            let ring = w.buildings.footprint(b);
            actual[0] += 1.;
            actual.push(ring.len() as f32);
            actual.extend(ring.iter().flat_map(|p| [p.0, p.1]));
        }
    }
    if actual[0] == 0. {
        assert!(preview.is_empty());
    } else {
        assert_eq!(actual, preview);
    }
    assert!(w.supply_holds());
    actual[0] as usize
}

fn compare_history(w: &World, redo: bool) {
    let mut click = Vec::new();
    w.write_clearance(&[120., 60.], RoadClass::Main, &mut click);
    assert!(!click.is_empty());
    let mut preview = Vec::new();
    let hash = w.state_hash();
    assert!(w.write_history_preview(redo, &mut Vec::new(), &mut Vec::new(), &mut preview));
    assert_eq!(preview, click);
    assert_eq!(w.state_hash(), hash);
}

#[test]
fn click_and_draw_clear_both_sides_keep_roomy_yards_and_regrow_clear() {
    let mut w = town(RoadNetwork::generate_lattice(3, 3, 120.));
    for (x, zone) in [(50., Zone::ResidentialHigh), (180., Zone::ResidentialLow)] {
        assert!(w.apply(Command::FillBlock { x, y: 40., zone }));
        assert!(w.apply(Command::FillBlock {
            x,
            y: 180.,
            zone: Zone::CommercialLow
        }));
    }
    grow(&mut w);
    check(&w, 120., 60.);
    let before = standing(&w);
    let paint = w.zones.cells.clone();
    let mut twin = World::load(&w.save().unwrap()).unwrap();
    for city in [&mut w, &mut twin] {
        assert_eq!(upgrade(city, &[120., 60.], RoadClass::BikeLanes), 0);
        let funds = city.treasury.balance;
        let gone = upgrade(city, &[120., 60.], RoadClass::Main);
        assert!(gone > 0 && gone < before.len());
        check(city, 120., 60.);
        let narrow = standing(city);
        assert!(city.apply(Command::Undo));
        assert_eq!(standing(city), narrow, "undo is not resurrection");
        assert_eq!(city.treasury.balance, funds);
        grow(city);
        assert!(standing(city).len() > narrow.len());
        compare_history(city, true);
        assert!(city.apply(Command::Redo));
        check(city, 120., 60.);
        assert_eq!(standing(city), narrow);
        assert_eq!(upgrade(city, &[120., 60.], RoadClass::Street), 0);
        grow(city);
        compare_history(city, false);
        assert!(city.apply(Command::Undo)); // back to wide
        check(city, 120., 60.);
        assert!(city.apply(Command::Redo));
        grow(city);
        let gone = upgrade(city, &[120., 0., 0., 120., 240., 0.], RoadClass::BusLanes);
        assert!(gone > 0);
        grow(city);
        check(city, 120., 60.);
        check(city, 120., 180.);
        assert_eq!(paint, city.zones.cells);
    }
    assert_eq!(twin.state_hash(), w.state_hash());
}

#[test]
fn curved_fronts_and_sharp_corners_clear_the_whole_widened_road() {
    let mut w = town(RoadNetwork::default());
    for (ax, ay, bx, by) in [
        (0., 0., 120., 0.),
        (120., 0., 220., 160.),
        (220., 160., 0., 160.),
        (0., 160., 0., 0.),
    ] {
        assert!(w.apply(Command::BuildRoad {
            ax,
            ay,
            bx,
            by,
            class: RoadClass::Street
        }));
    }
    assert!(w.apply(Command::BuildCurve {
        ax: 120.,
        ay: 0.,
        cx: 110.,
        cy: 100.,
        bx: 0.,
        by: 160.,
        class: RoadClass::Street,
        chain: false
    }));
    assert!(w.apply(Command::PaintZone {
        ax: 0.,
        ay: 0.,
        bx: 225.,
        by: 166.,
        zone: Zone::ResidentialHigh
    }));
    grow(&mut w);
    let gone = upgrade(&mut w, &[85., 90.], RoadClass::BusLanes);
    assert!(gone > 0);
    check(&w, 85., 90.);
    upgrade(&mut w, &[170., 80.], RoadClass::Main);
    check(&w, 170., 80.);
    grow(&mut w);
    check(&w, 85., 90.);
    check(&w, 170., 80.);
}

#[test]
fn a_placed_site_refuses_both_tools_but_a_stop_moves_with_its_kerb() {
    let (x, y) = (60., 10.);
    for (piece, code) in [
        (
            Command::PlaceWater {
                x,
                y,
                kind: WaterKind::Pump,
            },
            -2.,
        ),
        (
            Command::PlaceWater {
                x,
                y,
                kind: WaterKind::Tower,
            },
            -2.,
        ),
        (Command::PlaceStation { x, y }, -3.),
        (
            Command::PlacePlant {
                x,
                y,
                kind: PlantKind::Coal,
            },
            -1.,
        ),
        (
            Command::PlacePlant {
                x,
                y,
                kind: PlantKind::Battery,
            },
            -1.,
        ),
        (
            Command::PlaceSchool {
                x,
                y,
                kind: SchoolKind::Primary,
            },
            -4.,
        ),
        (
            Command::PlacePark {
                x,
                y,
                kind: ParkKind::Park,
            },
            -5.,
        ),
    ] {
        let mut w = town(RoadNetwork::generate_lattice(2, 2, 120.));
        assert!(w.apply(piece));
        let before = w.save().unwrap();
        let draft = [0., 0., 0., 120., 0., 0.];
        let mut out = Vec::new();
        w.write_clearance(&[60., 0.], RoadClass::Main, &mut out);
        assert_eq!(out[..2], [code, 4.]);
        assert_eq!(out.len(), 10);
        w.write_clearance(&draft, RoadClass::Main, &mut out);
        assert_eq!(out[..2], [code, 4.]);
        assert!(!w.apply(change(60., 0., RoadClass::Main)));
        assert!(!w.apply(w.draft_command(&draft, RoadClass::Main).unwrap()));
        assert_eq!(before, w.save().unwrap());
    }
    let mut w = town(RoadNetwork::generate_lattice(2, 2, 120.));
    assert!(w.apply(Command::PlaceStop {
        x,
        y,
        line: w.free_line()
    }));
    assert!(w.apply(Command::PlaceVia {
        line: 0,
        x: 90.,
        y: 0.
    }));
    assert!(w.apply(Command::PlaceStop {
        line: 0,
        x: 60.,
        y: 110.
    }));
    let mut out = Vec::new();
    w.write_bus_stops(&mut out);
    let old = out[1];
    assert!(w.apply(change(60., 0., RoadClass::BusLanes)));
    w.write_bus_stops(&mut out);
    assert_eq!(out[1], old + 2.);
    w.write_bus_vias(&mut out);
    assert_eq!(out, [0., 90., 0.]);
    assert!(w.line_info(0).unwrap().runs);
}

#[test]
fn zoning_is_masked_on_both_sides_and_a_narrowing_reveals_it() {
    let mut w = town(RoadNetwork::default());
    for (ax, ay, bx, by) in [
        (0., 0., 100., 0.),
        (0., 0., 0., 80.),
        (0., 80., 100., 80.),
        (100., 0., 100., 80.),
        (0., 0., 100., 80.),
    ] {
        assert!(w.apply(Command::BuildRoad {
            ax,
            ay,
            bx,
            by,
            class: RoadClass::Street
        }));
    }
    assert!(w.apply(Command::PaintZone {
        ax: -20.,
        ay: -20.,
        bx: 120.,
        by: 120.,
        zone: Zone::ResidentialLow
    }));
    let before = w.visible_zones();
    let outlines = |w: &World| {
        let mut v = Vec::new();
        w.write_lot_outlines(&mut v);
        v
    };
    let narrow = outlines(&w);
    assert!(w.apply(change(50., 40., RoadClass::Main)));
    assert_ne!(narrow, outlines(&w));
    let wide = w.visible_zones();
    assert!(wide.iter().filter(|&&v| v != 0).count() < before.iter().filter(|&&v| v != 0).count());
    assert!(w.apply(change(50., 40., RoadClass::Street)));
    assert_eq!(before, w.visible_zones());
    assert_eq!(narrow, outlines(&w));
}

#[test]
fn mixed_draw_over_includes_buildings_removed_by_the_new_leg() {
    let mut w = town(RoadNetwork::generate_lattice(3, 3, 120.));
    assert!(w.apply(Command::DeleteRoad { x: 120., y: 180. }));
    assert!(w.apply(Command::PaintZone {
        ax: 0.,
        ay: 0.,
        bx: 240.,
        by: 240.,
        zone: Zone::ResidentialHigh
    }));
    grow(&mut w);
    assert!(upgrade(&mut w, &[120., 0., 0., 120., 240., 0.], RoadClass::Main) > 0);
    check(&w, 120., 60.);
    check(&w, 120., 180.);
}

#[test]
fn opening_an_already_wide_city_or_editing_elsewhere_never_clears_old_overlaps() {
    let mut w = town(RoadNetwork::generate_lattice(3, 3, 120.));
    assert!(w.apply(Command::FillBlock {
        x: 50.,
        y: 50.,
        zone: Zone::ResidentialHigh
    }));
    grow(&mut w);
    let buildings = standing(&w);
    // Simulate the former class change: the road widened but all buildings stayed.
    let r = crate::snap::bulldoze_target(&w.roads, 120., 60.).unwrap();
    w.roads.set_class(r, RoadClass::Main);
    w.sync_roads();
    let mut w = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(buildings, standing(&w));
    assert!(w.apply(change(240., 180., RoadClass::Main)));
    assert_eq!(buildings, standing(&w));
    assert_eq!(upgrade(&mut w, &[120., 60.], RoadClass::Street), 0);
    assert!(upgrade(&mut w, &[120., 60.], RoadClass::Main) > 0);
    check(&w, 120., 60.);
}

#[test]
fn widening_up_to_a_main_road_keeps_every_house_that_fits() {
    let mut w = town(RoadNetwork::default());
    for (ax, ay, bx, by, class) in [
        (0., 0., 120., 0., RoadClass::Street),
        (120., 0., 240., 0., RoadClass::Main),
        (240., 0., 240., 100., RoadClass::Street),
        (240., 100., 0., 100., RoadClass::Street),
        (0., 100., 0., 0., RoadClass::Street),
    ] {
        assert!(w.apply(Command::BuildRoad {
            ax,
            ay,
            bx,
            by,
            class
        }));
    }
    assert!(w.apply(Command::FillBlock {
        x: 50.,
        y: 50.,
        zone: Zone::ResidentialLow
    }));
    grow(&mut w);
    let id = standing(&w)
        .into_iter()
        .find(|&b| {
            let lot = w.buildings.lot[b as usize] as usize;
            w.lots.road[lot] == 0 && w.lots.front_x[lot] < 100.
        })
        .expect("a house with a yard along the street");
    let l = w.buildings.lot[id as usize];
    let outline = w.lots.outline(l).to_vec();
    let before = standing(&w);
    assert_eq!(upgrade(&mut w, &[60., 0.], RoadClass::Main), 0);
    assert_ne!(w.lots.outline(l), outline);
    check(&w, 60., 0.);
    assert_eq!(w.roads.road_count(), 5);
    assert!(w.apply(Command::Undo));
    assert_eq!(w.roads.road_count(), 5);
    assert_eq!(w.lots.outline(l), outline);
    assert!(w.apply(Command::Redo));
    assert_eq!(w.roads.road_count(), 5);
    assert_eq!(standing(&w), before);
    assert!(
        w.lots
            .active_lots()
            .all(|l| w.roads.is_road_active(w.lots.road[l as usize]))
    );
}

#[test]
fn a_trimmed_lot_keeps_its_zone_and_its_building_stays_open() {
    let mut w = town(RoadNetwork::generate_lattice(2, 2, 120.));
    let (x, y, zone) = (60., 60., Zone::ResidentialLow);
    assert!(w.apply(Command::FillBlock { x, y, zone }));
    grow(&mut w);
    let b = standing(&w)[0];
    let lot = w.buildings.lot[b as usize];
    let parcel = w.lots.parcel(lot).to_vec();
    let cells = w.lots.cells(lot).to_vec();
    // All but one cell of the half that stays is unzoned, but not most of the lot.
    let end = |c: &u32| w.zones.centre(*c);
    let mut order = cells.clone();
    order.sort_by(|a, b| {
        let along = |c| end(c).0 + 0.001 * end(c).1;
        along(a).total_cmp(&along(b))
    });
    let mid = end(&order[cells.len() / 2 - 1]).0 + 0.1;
    let stays: Vec<u32> = (cells.iter().copied()).filter(|c| end(c).0 < mid).collect();
    let bare = stays.len().min((cells.len() - 1) / 2).min(stays.len() - 1);
    assert!(bare > 1, "{cells:?}");
    w.zones.set(&stays[..bare], Zone::None);
    assert_eq!(w.lots.zone(lot, &w.zones), zone);
    let half = crate::poly::intersect(
        &[crate::poly::ring(parcel)],
        &[crate::poly::ring([
            (-999., -999.),
            (mid, -999.),
            (mid, 999.),
            (-999., 999.),
        ])],
    );
    let ring = half[0][0]
        .iter()
        .map(|&p| crate::poly::to_point(p))
        .collect();
    assert!(w.lots.clip(lot, ring, &w.zones));
    assert_eq!(w.lots.zone(lot, &w.zones), zone);
    assert!(
        w.lots.cells(lot).len() < stays.len(),
        "gives up bare ground"
    );
    for &c in cells.iter().filter(|c| !w.lots.cells(lot).contains(c)) {
        assert_eq!(w.lots.owner(c), None);
    }
    w.reconcile_closures();
    assert!(!w.building_closing(b));
}
