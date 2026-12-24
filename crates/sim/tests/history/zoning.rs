//! Zoning in the history (ADR 0051, 0083): a release is one step, with the alleys it cut.
use super::*;
use sim::road::Layout;
use sim::world::StepKind;
use sim::{Pick, Zone};
use std::collections::BTreeSet;

pub(super) const HOUSES: Zone = Zone::ResidentialLow;
pub(super) const SHOPS: Zone = Zone::CommercialLow;

pub(super) fn block(w: &mut World, x: f32, y: f32, width: f32, height: f32) {
    let (x1, y1) = (x + width, y + height);
    for (a, b) in [
        ((x, y), (x1, y)),
        ((x1, y), (x1, y1)),
        ((x1, y1), (x, y1)),
        ((x, y1), (x, y)),
    ] {
        street(w, a, b);
    }
}

pub(super) fn sweep(w: &mut World, pick: Pick, path: &[(f32, f32)], zone: Zone) -> bool {
    let path = path.to_vec();
    w.apply(Command::ZoneSweep { pick, path, zone })
}

pub(super) fn grow(w: &mut World, ticks: u32) {
    for _ in 0..ticks {
        w.tick();
    }
}

fn standing(w: &World) -> BTreeSet<u32> {
    w.buildings.active_buildings().collect()
}

/// Each building at its place, whatever its ID.
fn closing(w: &World) -> BTreeSet<u32> {
    let all = standing(w).into_iter();
    all.filter(|&b| w.building_closing(b)).collect()
}

/// Undoes or redoes, checking that the preview said how many buildings would be demolished,
/// which would start to close and what ground would change.
pub(super) fn as_shown(w: &mut World, back: bool) {
    let (mut gone, mut come, mut lost) = Default::default();
    let hash = w.state_hash();
    assert!(w.write_history_preview(!back, &mut gone, &mut come, &mut lost));
    let (mut ground, mut close) = Default::default();
    w.write_zone_history_preview(!back, &mut ground, &mut close);
    assert_eq!(hash, w.state_hash());
    if !ground.is_empty() {
        let roads = |list: &[f32]| list.len() / 5;
        assert_eq!(
            roads(&gone).min(roads(&come)),
            0,
            "streets split are not drawn"
        );
    }
    let (stood, closed, cells) = (standing(w), closing(w), w.zones.cells.clone());
    assert!(w.apply(if back { Command::Undo } else { Command::Redo }));
    let now = standing(w);
    let count = lost.first().copied().unwrap_or(0.) as usize;
    // A school or public space has a building of its own, which goes with it.
    let homes = |&&b: &&u32| !w.buildings.zone[b as usize].is_service();
    let lost = stood.difference(&now).filter(homes).count();
    assert_eq!(lost, count, "demolished");
    let mut told = BTreeSet::new();
    let mut i = 0;
    while i < close.len() {
        let end = i + 2 + 2 * close[i + 1] as usize;
        told.insert(format!("{:?}", &close[i + 2..end]));
        i = end;
    }
    let started: BTreeSet<_> = (closing(w).difference(&closed))
        .map(|&b| {
            let ring = w.buildings.footprint(b);
            let flat: Vec<f32> = ring.iter().flat_map(|p| [p.0, p.1]).collect();
            format!("{flat:?}")
        })
        .collect();
    assert_eq!(told, started, "closing");
    for run in ground.chunks(5) {
        for c in w.zones.cells_in([run[0], run[1], run[2], run[3]]) {
            assert_ne!(cells[c as usize], w.zones.cells[c as usize]);
            assert_eq!(run[4], f32::from(w.zones.cells[c as usize]));
        }
    }
    let changed = cells != w.zones.cells;
    assert!(changed || ground.is_empty());
}

#[test]
fn a_drag_over_several_blocks_and_zones_is_one_step() {
    let mut w = empty();
    for x in [0., 120., 240.] {
        block(&mut w, x, 0., 120., 100.);
    }
    assert!(sweep(&mut w, Pick::Side, &[(60., 15.)], HOUSES));
    assert!(sweep(&mut w, Pick::Block, &[(180., 50.)], Zone::Townhouse));
    let before = w.zones.cells.clone();
    let steps = w.history().len().0;
    assert!(sweep(
        &mut w,
        Pick::Block,
        &[(60., 50.), (300., 50.)],
        SHOPS
    ));
    let after = w.zones.cells.clone();
    assert_eq!(w.history().len(), (steps + 1, 0));
    assert_eq!(w.history_view().undo, Some(StepKind::Zone));
    assert_eq!(w.history_view().undo_refund, Some(0));
    let records = w.history().undo_step().unwrap();
    assert!(
        records.before.len() + records.after.len() < 12,
        "{records:?}"
    );
    as_shown(&mut w, true);
    assert_eq!(w.zones.cells, before);
    let mut w = World::load(&w.save().unwrap()).unwrap();
    as_shown(&mut w, false);
    assert_eq!(w.zones.cells, after);
    assert!(sweep(&mut w, Pick::Block, &[(60., 50.)], Zone::None));
    assert_eq!(w.history_view().undo, Some(StepKind::Unzone));
    as_shown(&mut w, true);
    assert_eq!(w.zones.cells, after);
    // A sweep that changes nothing makes no step and leaves redo alone.
    assert!(!sweep(&mut w, Pick::Block, &[(60., 50.)], SHOPS));
    assert_eq!(w.history_view().redo, Some(StepKind::Unzone));
    assert!(sweep(&mut w, Pick::Block, &[(60., 50.)], HOUSES));
    assert_eq!(w.history_view().redo, None, "a zoning edit clears redo");
}

#[test]
fn buildings_still_emptying_stay_and_new_ones_empty_gradually() {
    let mut w = empty();
    block(&mut w, 0., 0., 200., 110.);
    assert!(sweep(&mut w, Pick::Block, &[(100., 55.)], HOUSES));
    grow(&mut w, 3000);
    let homes = standing(&w);
    assert!(homes.len() > 5);
    assert!(sweep(&mut w, Pick::Block, &[(100., 55.)], SHOPS));
    assert_eq!(closing(&w), homes);
    as_shown(&mut w, true);
    assert_eq!(
        (standing(&w), closing(&w)),
        (homes.clone(), BTreeSet::new())
    );

    as_shown(&mut w, false);
    assert_eq!(closing(&w), homes);
    grow(&mut w, 6000);
    let shops = standing(&w);
    let new: BTreeSet<u32> = shops.difference(&homes).copied().collect();
    assert!(!new.is_empty(), "shops grew where homes closed");
    as_shown(&mut w, true);
    assert_eq!(standing(&w), shops, "nothing goes at once");
    assert!(new.is_subset(&closing(&w)));
}

#[test]
fn undo_takes_back_the_alleys_a_drag_cut_and_redo_cuts_the_same() {
    let mut w = empty();
    block(&mut w, 0., 0., 300., 240.);
    block(&mut w, 300., 0., 120., 240.);
    for x in [-300., -150.] {
        block(&mut w, x, 0., 100., 100.);
    }
    street(&mut w, (-200., 0.), (-150., 0.));
    street(&mut w, (-50., 0.), (0., 0.));
    assert!(sweep(&mut w, Pick::Block, &[(360., 120.)], HOUSES));
    grow(&mut w, 2500);
    let (streets, neighbours) = (roads(&w), standing(&w));
    assert!(neighbours.len() > 3);
    assert!(sweep(&mut w, Pick::Block, &[(100., 100.)], HOUSES));
    let cut = roads(&w);
    let work = [(-300., Zone::IndustrialLow), (-150., SHOPS)];
    assert!(cut.len() > streets.len());
    assert_eq!(standing(&w), neighbours, "the drag leaves next door alone");
    as_shown(&mut w, true);
    assert_eq!(roads(&w), streets);
    assert_eq!(standing(&w), neighbours, "next door is left alone");
    as_shown(&mut w, false);
    assert_eq!(roads(&w), cut);
    // Work elsewhere, so homes fill the alleys.
    for (x, zone) in work {
        let path = [x, 0., x + 100., 100.];
        w.apply(Command::PaintZone {
            ax: path[0],
            ay: path[1],
            bx: path[2],
            by: path[3],
            zone,
        });
    }
    grow(&mut w, 12_000);
    let grown = standing(&w);
    assert!(grown.len() > neighbours.len() + 5);
    as_shown(&mut w, true);
    assert_eq!(roads(&w), streets);
    let left = standing(&w);
    let on_alley = |b: &u32| {
        let lot = w.buildings.lot[*b as usize] as usize;
        let (x, y) = (w.lots.front_x[lot], w.lots.front_y[lot]);
        x > 1. && x < 299. && y > 1. && y < 239.
    };
    let kept = grown.iter().filter(|b| !on_alley(b)).copied().collect();
    assert_eq!(left, kept, "only homes on the alleys go at once");
    assert!(left.len() < grown.len(), "homes on the alleys go with them");
    assert!(neighbours.is_subset(&left));
}

#[test]
fn homes_that_stood_before_a_drag_cut_alleys_stand_after_it_is_undone() {
    let mut w = empty();
    block(&mut w, 0., 0., 300., 240.);
    for y in [10., 230.] {
        assert!(sweep(&mut w, Pick::Side, &[(150., y)], HOUSES));
    }
    grow(&mut w, 4000);
    assert!(standing(&w).len() > 8);
    assert!(sweep(&mut w, Pick::Block, &[(150., 120.)], HOUSES));
    let through = standing(&w);
    for back in [true, false, true] {
        as_shown(&mut w, back);
        if back {
            assert_eq!(standing(&w), through, "{} homes", through.len());
            assert!(closing(&w).is_empty());
        }
    }
    let mut w = World::load(&w.save().unwrap()).unwrap();
    grow(&mut w, 500);
}

#[test]
fn a_station_placed_first_keeps_its_place_through_undo_and_redo() {
    let mut w = empty();
    block(&mut w, 0., 0., 300., 240.);
    assert!(w.apply(Command::PlaceStation { x: 148., y: 15. }));
    assert!(sweep(&mut w, Pick::Block, &[(100., 120.)], HOUSES));
    let (cut, cells) = (roads(&w), w.zones.cells.clone());
    as_shown(&mut w, true);
    as_shown(&mut w, false);
    assert_eq!((roads(&w), &w.zones.cells), (cut, &cells));
    assert_eq!(w.fire_stats().stations, 1);
}

#[test]
fn a_random_session_undoes_to_nothing_and_redoes_to_the_same_city() {
    for seed in 0..4u32 {
        let mut w = empty();
        let mut x = seed.wrapping_mul(2_654_435_761) ^ 0x9e37_79b9;
        let mut below = |n: u32| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x % n
        };
        for _ in 0..4 {
            let at = [below(3) as f32 * 160., below(3) as f32 * 130.];
            let size = [120. + below(200) as f32, 90. + below(170) as f32];
            block(&mut w, at[0], at[1], size[0], size[1]);
        }
        let first = w.history().len().0;
        let start = (roads(&w), w.zones.cells.clone());
        let mut states = Vec::new();
        for _ in 0..25 {
            let mut at = || (below(600) as f32, below(500) as f32);
            let (a, b) = (at(), at());
            let steps = w.history().len().0;
            match below(6) {
                0 => {
                    street(&mut w, a, b);
                }
                1 => {
                    w.apply(Command::PlaceStation { x: a.0, y: a.1 });
                }
                _ => {
                    let pick = Pick::from_u8(below(4) as u8).unwrap();
                    let zone = [HOUSES, SHOPS, Zone::None, Zone::Townhouse][below(4) as usize];
                    let path = if below(2) == 0 { vec![a] } else { vec![a, b] };
                    sweep(&mut w, pick, &path, zone);
                }
            }
            if w.history().len().0 > steps {
                states.push((roads(&w), w.zones.cells.clone()));
            }
            grow(&mut w, below(300));
        }
        let steps = w.history().len().0 - first;
        assert_eq!(steps, states.len());
        for k in (0..steps).rev() {
            as_shown(&mut w, true);
            if k == 0 {
                assert_eq!(roads(&w), start.0, "seed {seed}");
            } else {
                assert_eq!(roads(&w), states[k - 1].0, "seed {seed}, undo {k}");
            }
            w.tick();
        }
        for (k, state) in states.iter().enumerate() {
            as_shown(&mut w, false);
            assert_eq!(roads(&w), state.0, "seed {seed}, redo {k}");
        }
        World::load(&w.save().unwrap()).unwrap();
    }
}

/// A deep block of homes with the alleys its zoning cut, beside a block of shops.
fn town(sides_first: bool) -> World {
    let mut w = empty();
    w.add_funds_for_bench(100_000_000);
    w.apply(Command::SetFires { on: false });
    block(&mut w, 0., 0., 300., 240.);
    block(&mut w, 300., 0., 120., 240.);
    assert!(sweep(&mut w, Pick::Block, &[(360., 120.)], SHOPS));
    if sides_first {
        for at in [(150., 10.), (150., 230.), (10., 120.), (290., 120.)] {
            assert!(sweep(&mut w, Pick::Side, &[at], HOUSES));
        }
    }
    assert!(sweep(&mut w, Pick::Block, &[(100., 100.)], HOUSES));
    grow(&mut w, 6000);
    w
}

/// A road of the player's own, wider than a street (ADR 0084).
fn own_design(w: &mut World) -> RoadClass {
    let strips = [0, 1, 30, 4, 0, 10, 0, 0, 30, 1, 0, 30];
    let layout = Layout::from_flat(true, &strips).unwrap();
    assert!(w.apply(Command::DefineRoad {
        layout: layout.clone()
    }));
    let number = u32::from(w.design_number(&layout).unwrap());
    w.class_of(16 + 2 * number).unwrap()
}

fn widen(w: &mut World, (x, y): (f32, f32), class: RoadClass) {
    let (stood, mut lost) = (standing(w).len(), Vec::new());
    w.write_clearance(&[x, y], class, &mut lost);
    if w.apply(Command::SetRoadClass { x, y, class }) {
        let count = lost.first().copied().unwrap_or(0.) as usize;
        assert_eq!(stood - standing(w).len(), count, "widening at {x} {y}");
    }
}

#[test]
fn a_street_built_elsewhere_after_an_undo_takes_no_buildings() {
    for (sides_first, back) in [(false, false), (false, true), (true, false), (true, true)] {
        for (a, b) in [
            ((0., 0.), (-150., -150.)),
            ((300., 240.), (300., 360.)),
            ((110., 0.), (110., -120.)),
            ((420., 100.), (540., 100.)),
        ] {
            let mut w = town(sides_first);
            if back {
                as_shown(&mut w, true);
                // With only the block zoned, its homes are due to empty.
                grow(&mut w, if sides_first { 1000 } else { 0 });
            }
            let mut w = World::load(&w.save().unwrap()).unwrap();
            for class in [RoadClass::Main, RoadClass::Street] {
                widen(&mut w, (150., 0.), class);
            }
            let stood = standing(&w);
            assert!(stood.len() > 10);
            assert!(street(&mut w, a, b));
            assert_eq!(standing(&w), stood, "{sides_first} {back} {a:?}");
        }
    }
}

/// Square metres that belong to more than one lot, on a 1 m lattice.
fn shared_ground(w: &World) -> usize {
    let mut seen = BTreeSet::new();
    let mut twice = 0;
    for l in w.lots.active_lots() {
        let ring = w.lots.outline(l);
        let span = |of: fn(&(f32, f32)) -> f32| {
            let low = ring.iter().map(of).fold(f32::MAX, f32::min);
            low as i32..ring.iter().map(of).fold(f32::MIN, f32::max) as i32 + 1
        };
        for (x, y) in span(|p| p.0).flat_map(|x| span(|p| p.1).map(move |y| (x, y))) {
            let p = (x as f32 + 0.37, y as f32 + 0.41);
            let edges = ring.iter().zip(ring.iter().cycle().skip(1));
            let crossed = edges.filter(|(a, b)| {
                (a.1 > p.1) != (b.1 > p.1) && p.0 < a.0 + (p.1 - a.1) * (b.0 - a.0) / (b.1 - a.1)
            });
            twice += usize::from(crossed.count() % 2 == 1 && !seen.insert((x, y)));
        }
    }
    twice
}

#[test]
fn no_edit_takes_a_building_its_preview_did_not_show() {
    let corners = [
        (0., 0.),
        (300., 0.),
        (420., 0.),
        (300., 240.),
        (0., 240.),
        (110., 0.),
        (420., 100.),
        (200., 240.),
        (0., 90.),
    ];
    for seed in 0..6u32 {
        let mut x = seed.wrapping_mul(2_654_435_761) ^ 0x51f1_5eed;
        let mut below = |n: usize| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as usize % n
        };
        let mut w = town(seed % 2 == 0);
        let classes = [RoadClass::Main, RoadClass::Street, own_design(&mut w)];
        for _ in 0..14 {
            let a: (f32, f32) = corners[below(9)];
            match below(8) {
                0 | 1 if w.history().len().0 > 9 => as_shown(&mut w, true),
                2 if w.history().len().1 > 0 => as_shown(&mut w, false),
                3 | 4 => {
                    // Away from both blocks.
                    let far = 60. + below(80) as f32;
                    let out = |v: f32, end: f32| match v {
                        0. => -far,
                        _ if v == end => end + far,
                        _ => v,
                    };
                    let stood = standing(&w);
                    let b = (out(a.0, 420.), out(a.1, 240.));
                    w.apply(Command::BuildRoad {
                        ax: a.0,
                        ay: a.1,
                        bx: b.0,
                        by: b.1,
                        class: classes[1 + below(2)],
                    });
                    assert_eq!(standing(&w), stood, "seed {seed}, street from {a:?}");
                }
                5 | 6 => {
                    let along = a.1 == 0. || a.1 == 240.;
                    let at = if along {
                        (a.0 + 20., a.1)
                    } else {
                        (a.0, a.1 + 20.)
                    };
                    widen(&mut w, at, classes[below(3)]);
                }
                _ => {
                    let at = (below(420) as f32, below(240) as f32);
                    let zone = [HOUSES, SHOPS, Zone::None][below(3)];
                    let pick = [Pick::Block, Pick::Side, Pick::Lot][below(3)];
                    sweep(&mut w, pick, &[at], zone);
                }
            }
            let stood = standing(&w);
            w = World::load(&w.save().unwrap()).unwrap();
            assert_eq!(standing(&w), stood);
            assert_eq!(shared_ground(&w), 0, "seed {seed}");
            if below(3) == 0 {
                grow(&mut w, 600);
            }
        }
    }
}
