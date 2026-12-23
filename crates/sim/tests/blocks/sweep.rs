//! Zoning by whole blocks, street sides and lots with one drag (ADR 0083).

use std::collections::BTreeSet;

use sim::block::{LOT_REACH, ROAD_HALF_WIDTH};
use sim::road::RoadClass;
use sim::{Command, Era, Pick, World, Zone};

use super::{check_lots, empty, rect, road, road_dist};

type Path = [(f32, f32)];

fn sweep(w: &mut World, pick: Pick, path: &Path, zone: Zone) -> bool {
    let path = path.to_vec();
    w.apply(Command::ZoneSweep { pick, path, zone })
}

fn curve(w: &mut World, a: (f32, f32), c: (f32, f32), b: (f32, f32), class: RoadClass) {
    let ((ax, ay), (cx, cy), (bx, by)) = (a, c, b);
    assert!(w.apply(Command::BuildCurve {
        ax,
        ay,
        cx,
        cy,
        bx,
        by,
        class,
        chain: false
    }));
}

/// The five lists of a preview, checked to change nothing.
fn preview(w: &mut World, pick: Pick, path: &Path, zone: Zone) -> [Vec<f32>; 5] {
    let hash = w.state_hash();
    let mut out = Vec::new();
    w.write_zone_preview(pick, path, zone, &mut out);
    assert_eq!(w.state_hash(), hash, "previewing changes nothing");
    let mut at = 5;
    let lists = [0, 1, 2, 3, 4].map(|k| {
        let from = at;
        at += out[k] as usize;
        out[from..at].to_vec()
    });
    assert_eq!(at, out.len());
    lists
}

/// Footprints from `[height, n, x0, y0, …]` per building.
fn feet(list: &[f32]) -> Vec<&[f32]> {
    let (mut out, mut at) = (Vec::new(), 0);
    while at < list.len() {
        assert!(list[at] > 0.0, "a height");
        let end = at + 2 + 2 * list[at + 1] as usize;
        out.push(&list[at + 2..end]);
        at = end;
    }
    out
}

/// `[n, x0, y0, …]` per ring.
fn rings(list: &[f32]) -> Vec<&[f32]> {
    let (mut out, mut at) = (Vec::new(), 0);
    while at < list.len() {
        let n = 2 * list[at] as usize;
        out.push(&list[at + 1..at + 1 + n]);
        at += 1 + n;
    }
    out
}

/// Cells in the preview's runs, with the zone they have.
fn cells(w: &World, runs: &[f32]) -> BTreeSet<(u32, u8)> {
    let mut out = BTreeSet::new();
    for r in runs.chunks(5) {
        for c in w.zones.cells_in([r[0], r[1], r[2], r[3]]) {
            assert!(out.insert((c, r[4] as u8)), "a cell twice");
        }
    }
    out
}

/// Sweeps, checking that exactly the previewed cells and buildings change.
pub fn sweep_as_shown(w: &mut World, pick: Pick, path: &Path, zone: Zone) -> [Vec<f32>; 5] {
    let shown = preview(w, pick, path, zone);
    let before = w.zones.cells.clone();
    let seen = w.visible_zones();
    let stood: Vec<u32> = w.buildings.active_buildings().collect();
    let closed: BTreeSet<u32> = (stood.iter().copied())
        .filter(|&b| w.building_closing(b))
        .collect();
    let roads = w.roads.active_roads().count();
    assert_eq!(sweep(w, pick, path, zone), !shown[1].is_empty());
    let changed: BTreeSet<(u32, u8)> = (0..before.len() as u32)
        .filter(|&c| before[c as usize] != w.zones.cells[c as usize])
        .map(|c| (c, before[c as usize]))
        .collect();
    let told = cells(w, &shown[1]);
    assert!(told.is_subset(&changed));
    assert!(told.iter().all(|&(c, zone)| seen[c as usize] == zone));
    // The rest is paint under a road, which nobody sees (ADR 0079).
    let now = w.visible_zones();
    for &(c, _) in changed.difference(&told) {
        assert_eq!(now[c as usize], 0);
        let (x, y) = w.zones.centre(c);
        assert!(road_dist(w, x, y) < 20.0);
    }
    let foot = |b: u32| -> Vec<f32> {
        let ring = w.buildings.footprint(b).iter();
        ring.flat_map(|p| [p.0, p.1]).collect()
    };
    let gone: Vec<Vec<f32>> = (stood.iter())
        .filter(|&&b| !w.buildings.active[b as usize])
        .map(|&b| foot(b))
        .collect();
    let closing: Vec<Vec<f32>> = (stood.iter())
        .filter(|&&b| w.building_closing(b) && !closed.contains(&b))
        .map(|&b| foot(b))
        .collect();
    let mut shown_gone = feet(&shown[3]);
    shown_gone.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mut gone: Vec<&[f32]> = gone.iter().map(Vec::as_slice).collect();
    gone.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(gone, shown_gone, "demolished");
    assert_eq!(closing, feet(&shown[2]), "closing");
    assert_eq!(w.roads.active_roads().count() > roads, !shown[4].is_empty());
    shown
}

/// No standing lot has cells of two zones.
pub fn check_one_zone(w: &World, name: &str) {
    for lot in w.lots.active_lots() {
        let zones: BTreeSet<_> = (w.lots.cells(lot).iter())
            .map(|&c| w.zones.cells[c as usize])
            .collect();
        assert_eq!(zones.len(), 1, "{name}: lot {lot} straddles {zones:?}");
    }
}

/// Three by three blocks of 120 m.
fn town() -> World {
    let mut w = empty();
    rect(&mut w, 0., 0., 360., 360.);
    for at in [120., 240.] {
        road(&mut w, at, 0., at, 360.);
        road(&mut w, 0., at, 360., at);
    }
    w
}

fn grow(w: &mut World) {
    for _ in 0..12_000 {
        w.tick();
    }
    assert!(w.buildings.active_buildings().count() > 3, "a town grows");
}

fn zone_at(w: &World, x: f32, y: f32) -> Zone {
    w.zones.zone_at(x, y).unwrap()
}

fn shapes() -> Vec<(&'static str, World, [f32; 4])> {
    let mut out = Vec::new();
    let mut add = |name, bounds, build: &dyn Fn(&mut World)| {
        let mut w = empty();
        build(&mut w);
        out.push((name, w, bounds));
    };
    add("square", [0., 0., 120., 120.], &|w| {
        rect(w, 0., 0., 120., 120.)
    });
    add("triangle", [0., 0., 200., 170.], &|w| {
        road(w, 0., 0., 200., 0.);
        road(w, 200., 0., 80., 170.);
        road(w, 80., 170., 0., 0.);
    });
    add("curved", [0., 0., 200., 180.], &|w| {
        road(w, 0., 0., 200., 0.);
        curve(w, (200., 0.), (200., 160.), (0., 160.), RoadClass::Main);
        road(w, 0., 160., 0., 0.);
    });
    add("round", [-100., -100., 100., 100.], &|w| {
        let (r, k) = (90., 90.);
        for (a, c, b) in [
            ((r, 0.), (k, k), (0., r)),
            ((0., r), (-k, k), (-r, 0.)),
            ((-r, 0.), (-k, -k), (0., -r)),
            ((0., -r), (k, -k), (r, 0.)),
        ] {
            curve(w, a, c, b, RoadClass::Street);
        }
    });
    add("very deep", [0., 0., 300., 260.], &|w| {
        rect(w, 0., 0., 300., 260.)
    });
    add("with an alley", [0., 0., 200., 180.], &|w| {
        rect(w, 0., 0., 200., 180.);
        assert!(w.apply(Command::BuildRoad {
            ax: 0.,
            ay: 90.,
            bx: 200.,
            by: 90.,
            class: RoadClass::Alley
        }));
    });
    add("dead end inside", [0., 0., 200., 160.], &|w| {
        rect(w, 0., 0., 200., 160.);
        road(w, 100., 0., 100., 90.);
    });
    add("mixed widths, slanted", [0., 0., 220., 150.], &|w| {
        for (ax, ay, bx, by, class) in [
            (0., 0., 200., 30., RoadClass::Main),
            (200., 30., 220., 150., RoadClass::Street),
            (220., 150., 20., 130., RoadClass::Alley),
            (20., 130., 0., 0., RoadClass::TreeLined),
        ] {
            assert!(w.apply(Command::BuildRoad {
                ax,
                ay,
                bx,
                by,
                class
            }));
        }
    });
    out
}

#[test]
fn odd_blocks_split_by_side_into_whole_lots_with_nothing_left_over() {
    for (name, mut w, [x0, y0, x1, y1]) in shapes() {
        let roads = w.roads.active_roads().count();
        // Zone the side nearest each point in turn, with zones that take turns.
        let kinds = [
            Zone::ResidentialLow,
            Zone::CommercialLow,
            Zone::IndustrialLow,
        ];
        let mut sides = 0;
        for c in w.zones.cells_in([x0, y0, x1, y1]).collect::<Vec<_>>() {
            let p = w.zones.centre(c);
            if w.zones.zone(c) == Zone::None
                && (ROAD_HALF_WIDTH..=LOT_REACH).contains(&road_dist(&w, p.0, p.1))
                && !sweep_as_shown(&mut w, Pick::Side, &[p], kinds[sides % 3])[1].is_empty()
            {
                assert_eq!(
                    w.zones.zone(c),
                    kinds[sides % 3],
                    "{name}: the side under {p:?}"
                );
                sides += 1;
                check_one_zone(&w, name);
            }
        }
        assert_eq!(w.roads.active_roads().count(), roads, "{name}: no alleys");
        // The wedges of a circle come to points at the edge of its open middle.
        if name != "round" {
            check_lots(&w);
        }
        // Everything in reach of a street is zoned: filling the block adds only its middle.
        let [_, fill, ..] = preview(&mut w, Pick::Block, &[(x0 + 30.0, y0 + 12.0)], Zone::Office);
        let missed: Vec<_> = (cells(&w, &fill).into_iter())
            .filter(|&(c, zone)| {
                let (x, y) = w.zones.centre(c);
                zone == 0 && road_dist(&w, x, y) <= LOT_REACH
            })
            .collect();
        assert!(missed.is_empty(), "{name}: {missed:?}");
        let expect = match name {
            "round" => 1,
            "triangle" | "curved" => 3,
            "dead end inside" => 7,
            // Two long sides, and each short end that has lots of its own; twice where an alley
            // makes two blocks of it.
            "square" | "mixed widths, slanted" | "very deep" | "with an alley" => {
                let divided = name.contains("deep") || name.contains("alley");
                let most = if divided { 8 } else { 4 };
                assert!((2..=most).contains(&sides), "{name}: {sides}");
                continue;
            }
            _ => 4,
        };
        assert_eq!(sides, expect, "{name}");
    }
}

#[test]
fn a_fast_drag_fills_every_block_it_crosses_in_one_step() {
    let mut w = town();
    let shown = sweep_as_shown(
        &mut w,
        Pick::Block,
        &[(60., 60.), (300., 70.), (300., 300.)],
        Zone::ResidentialLow,
    );
    assert_eq!(rings(&shown[0]).len(), 5);
    let homes = |x: f32, y: f32| zone_at(&w, x, y) == Zone::ResidentialLow;
    for (x, y) in [
        (60., 60.),
        (180., 60.),
        (300., 60.),
        (300., 180.),
        (300., 300.),
    ] {
        assert!(homes(x, y), "({x}, {y})");
    }
    assert!(!homes(60., 180.) && !homes(180., 180.));
}

#[test]
fn a_drag_along_a_road_picks_nothing_on_its_far_side() {
    // Down the middle of a street: only the press counts, and it picks one side.
    let mut w = town();
    let path = [(60., 121.), (180., 119.), (300., 121.)];
    let shown = preview(&mut w, Pick::Block, &path, Zone::ResidentialLow);
    assert_eq!(rings(&shown[0]).len(), 1);
    // On the land beside it: one row of lots per block, all facing that street.
    sweep_as_shown(
        &mut w,
        Pick::Side,
        &[(60., 130.), (300., 130.)],
        Zone::CommercialLow,
    );
    let shown = preview(&mut w, Pick::Side, &[(60., 130.), (300., 130.)], Zone::None);
    // The first block's lots at its short end take the corner the drag starts on.
    assert_eq!(rings(&shown[0]).len(), 4, "one outline round each side");
    for x in [60., 180., 300.] {
        assert_eq!(zone_at(&w, x, 150.), Zone::CommercialLow);
        assert_eq!(
            zone_at(&w, x, 210.),
            Zone::None,
            "the far side of the block"
        );
        assert_eq!(zone_at(&w, x, 110.), Zone::None, "across the street");
    }
}

#[test]
fn walking_a_road_of_any_width_picks_only_the_side_it_starts_on() {
    use RoadClass::*;
    for class in [
        Street, Main, Alley, TreeLined, OneWay, Pedestrian, BikeLanes, BusLanes,
    ] {
        let mut w = empty();
        rect(&mut w, 0., 0., 200., 160.);
        road(&mut w, 0., 80., 200., 80.);
        if class != Street {
            let (x, y) = (100., 80.);
            assert!(w.apply(Command::SetRoadClass { x, y, class }));
        }
        let kerb = if matches!(class, Main | BusLanes) {
            8.
        } else {
            6.
        };
        for side in [1., -1.] {
            let at = |off: f32| 80. + side * off;
            let on = kerb - 0.5;
            let walk = [(30., at(on)), (100., at(-on)), (170., at(on))];
            let over = [(100., at(on)), (100., at(-kerb - 1.))];
            for pick in [Pick::Block, Pick::Side, Pick::Lot] {
                let shown = preview(&mut w, pick, &walk, Zone::ResidentialLow);
                let ys = rings(&shown[0]).into_iter().flat_map(|r| r.chunks(2));
                assert!(ys.clone().count() > 0);
                for p in ys {
                    assert!(side * (p[1] - 80.) > 0., "{class:?} {pick:?}: far side");
                }
                let both = preview(&mut w, pick, &over, Zone::ResidentialLow);
                assert_eq!(rings(&both[0]).len(), 2, "{class:?} {pick:?}: crossed");
            }
        }
    }
}

#[test]
fn a_block_half_shops_half_homes_grows_both_and_unzones_by_side() {
    let mut w = town();
    sweep_as_shown(&mut w, Pick::Side, &[(180., 130.)], Zone::CommercialLow);
    sweep_as_shown(&mut w, Pick::Side, &[(180., 230.)], Zone::ResidentialLow);
    check_one_zone(&w, "half and half");
    grow(&mut w);
    let kinds: BTreeSet<Zone> = (w.buildings.active_buildings())
        .map(|b| w.buildings.zone[b as usize])
        .collect();
    assert_eq!(kinds, [Zone::ResidentialLow, Zone::CommercialLow].into());
    // Standing lots go whole: one click repaints all of a lot, wide ones too.
    let lot = w.buildings.lot[0];
    let at = w.zones.centre(w.lots.cells(lot)[0]);
    let shown = sweep_as_shown(&mut w, Pick::Lot, &[at], Zone::IndustrialLow);
    assert_eq!((rings(&shown[0]).len(), feet(&shown[2]).len()), (1, 1));
    assert_eq!(w.lots.zone(lot, &w.zones), Zone::IndustrialLow);
    check_one_zone(&w, "one lot repainted");
    let shown = sweep_as_shown(&mut w, Pick::Side, &[(180., 230.)], Zone::None);
    assert!(!feet(&shown[2]).is_empty(), "homes close");
    assert_eq!(zone_at(&w, 180., 230.), Zone::None);
    // Again changes nothing, though it still shows what is picked.
    let again = sweep_as_shown(&mut w, Pick::Side, &[(180., 230.)], Zone::None);
    assert!(!again[0].is_empty() && again[1].is_empty());
}

#[test]
fn filling_the_middle_of_a_deep_block_shows_the_alley_and_what_it_demolishes() {
    let mut w = empty();
    rect(&mut w, 0., 0., 300., 240.);
    let edges = [(150., 10.), (290., 120.), (150., 230.), (10., 120.)];
    for p in edges {
        sweep_as_shown(&mut w, Pick::Side, &[p], Zone::ResidentialLow);
    }
    grow(&mut w);
    let shown = sweep_as_shown(&mut w, Pick::Block, &[(150., 120.)], Zone::ResidentialLow);
    assert!(!shown[4].is_empty(), "a road is cut through");
    assert!(!shown[3].is_empty(), "homes in its way go at once");
}

#[test]
fn ground_a_widened_road_took_is_not_shown_and_lots_carry_their_own_colour() {
    let mut w = empty();
    rect(&mut w, 0., -3., 200., 80.);
    assert!(sweep(
        &mut w,
        Pick::Side,
        &[(100., 12.)],
        Zone::CommercialLow
    ));
    let lots = w.lots.version;
    let shown = preview(&mut w, Pick::Side, &[(100., 12.)], Zone::ResidentialLow);
    let class = RoadClass::Main;
    assert!(w.apply(Command::SetRoadClass {
        x: 100.,
        y: -3.,
        class
    }));
    assert_ne!(w.lots.version, lots, "the lots' outlines moved back");
    let wide = sweep_as_shown(&mut w, Pick::Side, &[(100., 20.)], Zone::ResidentialLow);
    let low = |list: &[f32]| {
        let ys = rings(list)
            .into_iter()
            .flat_map(|r| r.chunks(2).map(|p| p[1]));
        ys.fold(f32::MAX, f32::min)
    };
    assert_eq!(low(&wide[0]) - low(&shown[0]), 2.0, "off the road");
    assert!(cells(&w, &wide[1]).len() < cells(&w, &shown[1]).len());

    let zones = w.lot_zones();
    assert_eq!(zones.len(), w.lots.active_lots().count());
    assert!(zones.iter().all(|&z| z == Zone::ResidentialLow as u8));
    // Cells are square, so none is drawn where a lot ends at bare ground; with both sides
    // zoned they fill what the outlines leave open.
    let bare = |w: &World| {
        let loose = w.loose_zones();
        let own = w.lots.active_lots().flat_map(|l| w.lots.cells(l));
        own.filter(|&&c| w.zones.centre(c).1 > 32.0 && loose[c as usize] == 0)
            .count()
    };
    assert!(bare(&w) > 0);
    assert!(sweep(
        &mut w,
        Pick::Side,
        &[(100., 68.)],
        Zone::CommercialLow
    ));
    let mid: Vec<u32> = w.zones.cells_in([56., 32., 144., 48.]).collect();
    let loose = w.loose_zones();
    assert!(mid.iter().all(|&c| loose[c as usize] != 0));
}

#[test]
fn a_village_refuses_dense_zones_and_a_bad_path_does_nothing() {
    let mut w = town().with_era(Era::Village);
    let at = [(60., 60.)];
    assert!(preview(&mut w, Pick::Block, &at, Zone::ResidentialHigh)[0].is_empty());
    assert!(!sweep(&mut w, Pick::Block, &at, Zone::ResidentialHigh));
    for path in [
        &[][..],
        &[(f32::NAN, 60.)],
        &[(60., 60.), (f32::INFINITY, 0.)],
    ] {
        assert!(!sweep(&mut w, Pick::Side, path, Zone::ResidentialLow));
    }
    assert!(!sweep(
        &mut w,
        Pick::Lot,
        &[(-90., -90.)],
        Zone::ResidentialLow
    ));
    assert!(sweep(&mut w, Pick::Block, &at, Zone::ResidentialLow));
}

#[test]
fn an_area_zones_open_land_that_waits_for_streets_and_shows_its_cells() {
    let mut w = empty();
    road(&mut w, 0., 0., 200., 0.);
    let path = [(10., 60.), (300., 90.), (190., 5.)];
    let shown = sweep_as_shown(&mut w, Pick::Area, &path, Zone::ResidentialLow);
    assert_eq!(shown[0], [4., 10., 5., 190., 5., 190., 60., 10., 60.]);
    assert!(w.lots.is_empty(), "an open street has no block yet");
    road(&mut w, 200., 0., 200., 100.);
    road(&mut w, 200., 100., 0., 100.);
    road(&mut w, 0., 100., 0., 0.);
    assert!(!w.lots.is_empty(), "closing the block cuts its lots");
}
