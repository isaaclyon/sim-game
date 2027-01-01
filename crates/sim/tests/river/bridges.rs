//! Roads over the river.
use sim::Command;
use sim::land::Refusal;
use sim::road::RoadClass::{Main, Street};
use sim::snap::MIN_ROAD_LEN;

use crate::Site;

#[test]
fn a_road_over_the_river_is_a_bridge_with_a_price_by_the_metre() {
    let mut s = Site::rich(1);
    let far = s.width + 60.0;
    let (a, b) = (s.at(-60.0, 0.0), s.at(far, 0.0));
    let cost = s.w.road_cost(a.0, a.1, b.0, b.1, Street).unwrap();
    let before = s.w.money();
    assert!(s.road((-60.0, 0.0), (far, 0.0), Street));
    let (metres, count) = s.bridges();
    assert_eq!(count, 1);
    // Bank to bank, and the few metres where the road's edges would hang over.
    assert!(
        (s.width + 8.0..s.width + 25.0).contains(&metres),
        "{metres}"
    );
    let price = f64::from(far + 60.0) * 10.0 + f64::from(metres) * 500.0;
    assert!((cost as f64 - price).abs() < 5.0, "{cost} for {price}");
    let now = s.w.money();
    assert_eq!(before.balance - now.balance, cost);
    let kept = f64::from(far + 60.0) * 0.1 + f64::from(metres);
    assert!(((now.upkeep - before.upkeep) as f64 - kept).abs() < 2.0);
}

/// The far bank is a goal: a village can pay for one bridge from its first money, not two.
#[test]
fn a_village_can_afford_one_bridge_and_pays_full_price_for_it() {
    for seed in 0..12 {
        let mut s = Site::new(seed);
        let far = s.width + 40.0;
        let (a, b) = (s.at(-40.0, 0.0), s.at(far, 0.0));
        let cost = s.w.road_cost(a.0, a.1, b.0, b.1, Street).unwrap();
        assert!((45_000..75_000).contains(&cost), "seed {seed}: {cost}");
        assert!(s.road((-40.0, 0.0), (far, 0.0), Street));
        assert!(s.bridges().0 > 90.0);
    }
}

#[test]
fn no_road_ends_bends_or_meets_another_over_the_river() {
    let mut s = Site::rich(1);
    let (mid, far) = (s.width / 2.0, s.width + 60.0);
    assert_eq!(s.refusal(&[(mid, 0.0)]), Refusal::End as u8 as f32);
    assert_eq!(
        s.refusal(&[(-60.0, 0.0), (mid, 0.0)]),
        Refusal::End as u8 as f32
    );
    assert!(!s.road((-60.0, 0.0), (mid, 0.0), Street));
    let bend = [(-60.0, 0.0), (mid, 50.0), (far, 0.0)];
    assert_eq!(s.refusal(&bend), Refusal::Bend as u8 as f32);
    let [a, c, b] = bend.map(|p| s.at(p.0, p.1));
    assert!(!s.w.apply(Command::BuildCurve {
        ax: a.0,
        ay: a.1,
        cx: c.0,
        cy: c.1,
        bx: b.0,
        by: b.1,
        class: Street,
        chain: false,
    }));
    assert!(s.road((-60.0, 0.0), (far, 0.0), Street));
    // One that would cross the first over the water, and one that would start from it.
    let cross = [(-60.0, -70.0), (far, 70.0)];
    assert_eq!(s.refusal(&cross), Refusal::Junction as u8 as f32);
    assert!(!s.road(cross[0], cross[1], Street));
    assert_eq!(s.refusal(&[(mid, 3.0)]), Refusal::Junction as u8 as f32);
    assert_eq!(
        s.refusal(&[(mid, 3.0), (-60.0, -90.0)]),
        Refusal::Junction as u8 as f32
    );
    // Beside it is fine, and so is a bend that stays on land.
    assert_eq!(s.refusal(&[(-60.0, 90.0), (far, 90.0)]), 0.0);
    assert_eq!(
        s.refusal(&[(-200.0, 0.0), (-100.0, 80.0), (-60.0, 200.0)]),
        0.0
    );
    assert_eq!(s.bridges().1, 1);
}

/// Or a road could go round the end of the river.
#[test]
fn nothing_is_built_off_a_map_with_a_river() {
    let mut s = Site::rich(1);
    let b = s.w.bounds();
    let mut build = |ax: f32, bx: f32| {
        s.w.apply(Command::BuildRoad {
            ax,
            ay: b[1] + 700.0,
            bx,
            by: b[1] + 700.0,
            class: Street,
        })
    };
    let dry = b[0] + 60.0;
    assert!(!build(dry, b[0] - 60.0));
    assert!(build(dry, dry + 60.0) || build(b[2] - 60.0, b[2] - 120.0));
}

#[test]
fn a_bridge_splits_upgrades_and_goes_like_any_road() {
    let mut s = Site::rich(1);
    let far = s.width + 100.0;
    assert!(s.road((-100.0, 0.0), (far, 0.0), Street));
    let (metres, _) = s.bridges();
    // Streets along both banks split it; the bridge is one piece still.
    for bank in [-50.0, s.width + 50.0] {
        assert!(s.road((bank, -60.0), (bank, 60.0), Street));
    }
    assert_eq!(s.w.roads.active_roads().count(), 7);
    let (after, count) = s.bridges();
    assert!(count == 1 && (after - metres).abs() < 0.1);
    // A main road over it pays the difference by the metre, for the road and for the bridge.
    let mid = s.at(s.width / 2.0, 0.0);
    let cost = s.w.class_cost(mid.0, mid.1, Main).unwrap() as f64;
    let price = f64::from(s.width + 100.0) * 15.0 + f64::from(metres) * 500.0;
    assert!((cost - price).abs() < 20.0, "{cost} for {price}");
    let before = s.w.money();
    assert!(s.w.apply(Command::SetRoadClass {
        x: mid.0,
        y: mid.1,
        class: Main
    }));
    assert_eq!((before.balance - s.w.money().balance) as f64, cost);
    assert!(s.w.money().upkeep - before.upkeep >= metres as i64);
    assert_eq!(s.w.class_cost(mid.0, mid.1, Street), Some(0));
    // Bulldozed, it stops costing.
    assert!(s.w.apply(Command::DeleteRoad { x: mid.0, y: mid.1 }));
    assert_eq!(s.bridges(), (0.0, 0));
    assert!(before.upkeep - s.w.money().upkeep >= metres as i64);
}

#[test]
fn undo_and_redo_put_a_bridge_back_exactly() {
    let mut s = Site::rich(1);
    let far = s.width + 60.0;
    assert!(s.road((-60.0, -90.0), (-60.0, 90.0), Street));
    let before = s.w.money();
    assert!(s.road((-60.0, 0.0), (far, 13.0), Street));
    let (built, spans) = (s.w.money(), s.bridges());
    let shape = |s: &Site| {
        let mut out = Vec::new();
        s.w.write_bridges(&mut out);
        out
    };
    let there = shape(&s);
    for _ in 0..3 {
        assert!(s.w.apply(Command::Undo));
        assert_eq!(s.bridges().1, 0);
        assert_eq!(s.w.money(), before);
        assert!(s.w.apply(Command::Redo));
        assert_eq!((s.w.money(), s.bridges()), (built, spans));
        assert_eq!(shape(&s), there);
    }
    // Bulldozing one is undone as exactly.
    let mid = s.at(s.width / 2.0, 6.5);
    assert!(s.w.apply(Command::DeleteRoad { x: mid.0, y: mid.1 }));
    assert_eq!(s.bridges().1, 0);
    assert!(s.w.apply(Command::Undo));
    assert_eq!(shape(&s), there);
}

/// The grid tool lays blocks up to the bank and leaves the rest out.
#[test]
fn a_grid_never_bridges() {
    let mut s = Site::rich(1);
    let o = s.at(-200.0, -160.0);
    let grid = Command::BuildGrid {
        ox: o.0,
        oy: o.1,
        ux: s.way.0,
        uy: s.way.1,
        cell: 80.0,
        cols: 6,
        rows: 4,
        class: Street,
        bend: false,
    };
    let plan = s.w.grid_preview(&grid).unwrap();
    assert!(plan.dropped.len() >= 10, "{}", plan.dropped.len());
    let before = s.w.money().balance;
    assert!(s.w.apply(grid));
    assert_eq!(before - s.w.money().balance, plan.cost.unwrap());
    assert!(s.w.roads.active_roads().count() > 10);
    assert_eq!(s.bridges().1, 0);
    let wet = |x: f32, y: f32| s.w.land.in_river((x, y));
    assert!(!(0..s.w.roads.node_count()).any(|n| wet(s.w.roads.node_x[n], s.w.roads.node_y[n])));
}

/// Cars and people go over: a home on one bank, the only work on the other.
#[test]
fn people_cross_to_work() {
    use sim::Zone;
    let mut s = Site::rich(1);
    let far = s.width + 160.0;
    assert!(s.road((-160.0, 0.0), (far, 0.0), Street));
    for (from, to, zone) in [
        (-160.0, -30.0, Zone::ResidentialLow),
        (s.width + 30.0, far, Zone::IndustrialLow),
    ] {
        for along in [-100.0, 100.0] {
            assert!(s.road((from, 0.0), (from, along), Street));
            assert!(s.road((to, 0.0), (to, along), Street));
            assert!(s.road((from, along), (to, along), Street));
            let p = s.at((from + to) / 2.0, along / 2.0);
            assert!(s.w.apply(Command::FillBlock {
                x: p.0,
                y: p.1,
                zone
            }));
        }
    }
    for _ in 0..12_000 {
        s.w.tick();
    }
    let stats = s.w.stats();
    assert!(stats.population > 10, "{}", stats.population);
    assert!(stats.trips_completed > 10, "{}", stats.trips_completed);
    assert!(MIN_ROAD_LEN < s.width);
}
