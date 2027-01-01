//! Townhouses (ADR 0076): rows of narrow houses, wall to wall, on lots of their own.
use super::*;
use crate::poly;
use crate::zone::Zone;

fn city(network: RoadNetwork) -> World {
    let mut w = World::new(
        Config {
            ignore_demand: true,
            ..Config::default()
        },
        network,
        Rng::new(1),
    );
    assert!(w.apply(Command::UnlockAll));
    w
}

fn block() -> World {
    city(RoadNetwork::generate_lattice(2, 2, 120.0))
}

fn fill(w: &mut World, zone: Zone) {
    assert!(w.apply(Command::FillBlock {
        x: 60.0,
        y: 60.0,
        zone
    }));
}

fn run(w: &mut World, ticks: u32) {
    for _ in 0..ticks {
        w.tick();
    }
}

fn standing(w: &World) -> Vec<u32> {
    w.buildings.active_buildings().collect()
}

fn capacity(w: &World) -> u32 {
    let info = |b| w.building_info(b).unwrap().capacity;
    standing(w).into_iter().map(info).sum()
}

fn ring(w: &World, b: u32) -> poly::Ring {
    poly::ring(w.buildings.footprint(b).iter().copied())
}

/// How far apart two houses' side walls stand, metres: the second nearest corner of either to
/// the other's edges, so walls that only meet at a point do not count.
fn wall_gap(w: &World, a: u32, b: u32) -> f32 {
    let (a, b) = (w.buildings.footprint(a), w.buildings.footprint(b));
    let off = |p: (f32, f32), ring: &[(f32, f32)]| {
        (0..ring.len())
            .map(|i| {
                let (q, r) = (ring[i], ring[(i + 1) % ring.len()]);
                let (dx, dy) = (r.0 - q.0, r.1 - q.1);
                let t = ((p.0 - q.0) * dx + (p.1 - q.1) * dy) / (dx * dx + dy * dy).max(1e-9);
                let t = t.clamp(0.0, 1.0);
                (p.0 - q.0 - dx * t).hypot(p.1 - q.1 - dy * t)
            })
            .fold(f32::MAX, f32::min)
    };
    let mut gaps: Vec<f32> = (a.iter().map(|&p| off(p, b)))
        .chain(b.iter().map(|&p| off(p, a)))
        .collect();
    gaps.sort_by(f32::total_cmp);
    gaps[1]
}

/// How many pairs of houses stand wall to wall; no two may overlap.
fn shared_walls(w: &World) -> usize {
    let all = standing(w);
    let rings: Vec<poly::Ring> = all.iter().map(|&b| ring(w, b)).collect();
    let mut walls = 0;
    for i in 0..all.len() {
        for j in i + 1..all.len() {
            let over = poly::intersect(&rings[i..=i], &rings[j..=j]);
            let over: f32 = over.iter().flatten().map(|r| poly::area(r).abs()).sum();
            assert!(over < 0.1, "houses overlap by {over} m²");
            walls += usize::from(wall_gap(w, all[i], all[j]) < 0.02);
        }
    }
    walls
}

#[test]
fn a_block_holds_five_times_the_people_of_houses_on_wells() {
    let (mut houses, mut rows) = (block(), block());
    fill(&mut houses, Zone::ResidentialLow);
    fill(&mut rows, Zone::Townhouse);
    run(&mut houses, 1_500);
    run(&mut rows, 1_500);
    let (few, more) = (capacity(&houses), capacity(&rows));
    assert!((4 * few..=6 * few).contains(&more), "{few} and {more}");
    assert_eq!(rows.stats().water.demand, 0);
    let mut power = 0;
    for b in standing(&rows) {
        let i = b as usize;
        let info = rows.building_info(b).unwrap();
        power += info.capacity.div_ceil(2);
        let floors = crate::building::townhouse_floors(rows.buildings.height[i]);
        assert!((3..=4).contains(&floors), "{floors} floors");
        assert!((2..=20).contains(&info.capacity), "{}", info.capacity);
    }
    assert_eq!(rows.stats().power.demand, power);
}

#[test]
fn neighbours_share_their_walls_on_straight_slanted_and_curved_streets() {
    let mut w = block();
    fill(&mut w, Zone::Townhouse);
    run(&mut w, 1_500);
    let n = standing(&w).len();
    // Four rows of n / 4 houses: every house but one per row has another beside it.
    assert!(n >= 32, "{n} houses");
    assert!(shared_walls(&w) >= n - 4, "{} of {n}", shared_walls(&w));

    let mut w = city(RoadNetwork::generate_lattice(2, 1, 1.0));
    for (ax, ay, bx, by) in [
        (300.0, 0.0, 460.0, 60.0),
        (460.0, 60.0, 420.0, 180.0),
        (420.0, 180.0, 300.0, 180.0),
    ] {
        assert!(build(&mut w, ax, ay, bx, by));
    }
    assert!(w.apply(Command::BuildCurve {
        ax: 300.0,
        ay: 180.0,
        cx: 220.0,
        cy: 90.0,
        bx: 300.0,
        by: 0.0,
        class: RoadClass::Street,
        chain: false,
    }));
    assert!(w.apply(Command::FillBlock {
        x: 340.0,
        y: 100.0,
        zone: Zone::Townhouse
    }));
    run(&mut w, 1_500);
    let n = standing(&w).len();
    assert!(n >= 35, "{n} houses");
    assert!(shared_walls(&w) >= n - 5, "{} of {n}", shared_walls(&w));
}

#[test]
fn repainting_cuts_the_land_again_once_the_buildings_have_gone() {
    let mut w = block();
    fill(&mut w, Zone::ResidentialLow);
    run(&mut w, 1_500);
    let houses = standing(&w);
    fill(&mut w, Zone::Townhouse);
    assert_eq!(standing(&w), houses, "families get time to leave");
    run(&mut w, 6_000);
    assert!(standing(&w).iter().all(|b| !houses.contains(b)));
    assert!(standing(&w).len() >= 32, "{}", standing(&w).len());
    assert!(shared_walls(&w) >= standing(&w).len() - 4);
    let rows = standing(&w);
    fill(&mut w, Zone::ResidentialLow);
    run(&mut w, 1_500);
    assert_eq!(
        standing(&w),
        rows,
        "homes that stood before stay (ADR 0109)"
    );
    fill(&mut w, Zone::ResidentialHigh);
    run(&mut w, 6_000);
    let narrowest = (w.lots.active_lots()).map(|l| w.lots.frontage[l as usize]);
    assert!(narrowest.fold(f32::MAX, f32::min) > 11.0);
    let zone = |b: u32| w.buildings.zone[b as usize];
    assert!(
        standing(&w)
            .iter()
            .all(|&b| zone(b) == Zone::ResidentialHigh)
    );
    assert!(standing(&w).len() >= 6);
}

/// A strip half in townhouses keeps its narrow lots, which would make a tower one window wide.
#[test]
fn nothing_else_builds_on_lots_one_house_wide() {
    for zone in [Zone::ResidentialHigh, Zone::Mixed, Zone::CommercialLow] {
        let mut w = block();
        fill(&mut w, Zone::Townhouse);
        run(&mut w, 1_500);
        assert!(w.apply(Command::PaintZone {
            ax: 0.0,
            ay: 0.0,
            bx: 53.0,
            by: 120.0,
            zone
        }));
        run(&mut w, 12_000);
        let b = &w.buildings;
        let of = |z| (standing(&w).into_iter()).filter(move |&i| b.zone[i as usize] == z);
        let front = |i: u32| w.lots.frontage[b.lot[i as usize] as usize];
        let slabs: Vec<f32> = of(zone).map(front).filter(|&f| f < 9.0).collect();
        assert!(slabs.is_empty(), "{zone:?} {slabs:?}");
        assert!(of(zone).count() >= 2, "the rest of the land is used");
        assert!(of(Zone::Townhouse).count() >= 12);
    }
}

#[test]
fn painting_back_before_they_leave_keeps_the_row() {
    let mut w = block();
    fill(&mut w, Zone::Townhouse);
    run(&mut w, 1_500);
    let (row, lots) = (standing(&w), w.lots.version);
    fill(&mut w, Zone::ResidentialHigh);
    run(&mut w, 40);
    fill(&mut w, Zone::Townhouse);
    run(&mut w, 6_000);
    assert_eq!(standing(&w), row);
    assert_eq!(w.lots.version, lots);
    // Nor does a road somewhere else cut a standing row again.
    let before: Vec<u32> = w.lots.active_lots().collect();
    assert!(build(&mut w, 0.0, 120.0, 0.0, 220.0));
    assert_eq!(w.lots.active_lots().collect::<Vec<_>>(), before);
}

#[test]
fn a_strip_painted_in_two_goes_grows_a_whole_row_and_keeps_it() {
    let mut w = block();
    // Deeper at one end than the other, so later cells do not fall evenly to the houses.
    for (bx, by) in [(120.0, 34.0), (45.0, 60.0)] {
        assert!(w.apply(Command::PaintZone {
            ax: 0.0,
            ay: 0.0,
            bx,
            by,
            zone: Zone::Townhouse,
        }));
    }
    run(&mut w, 1_500);
    let row = standing(&w);
    assert!(row.len() >= 16, "{} houses", row.len());
    let lots: Vec<u32> = w.lots.active_lots().collect();
    // The gardens and the other three sides come later.
    fill(&mut w, Zone::Townhouse);
    run(&mut w, 1_500);
    // A road edit beside the block cuts its lots again and must find the same ones.
    assert!(build(&mut w, 0.0, 120.0, 0.0, 220.0));
    assert!(row.iter().all(|&b| w.buildings.active[b as usize]));
    assert!(lots.iter().all(|&l| w.lots.active_lots().any(|m| m == l)));
    let n = standing(&w).len();
    assert!(n >= 32 && shared_walls(&w) >= n - 4, "{n} houses");
}

#[test]
fn a_gap_in_a_row_is_filled_by_a_house_like_the_one_that_went() {
    let mut w = block();
    fill(&mut w, Zone::Townhouse);
    run(&mut w, 1_500);
    let n = standing(&w).len();
    let (gone, walls) = (standing(&w)[n / 8], shared_walls(&w));
    let r = w.buildings.footprint(gone).to_vec();
    let k = r.len() as f32;
    let mid = r
        .iter()
        .fold((0.0, 0.0), |m, p| (m.0 + p.0 / k, m.1 + p.1 / k));
    assert!(w.apply(Command::DeleteRoad { x: mid.0, y: mid.1 }));
    assert_eq!(standing(&w).len(), n - 1);
    run(&mut w, 3_000);
    assert_eq!(standing(&w).len(), n);
    assert_eq!(shared_walls(&w), walls);
}

#[test]
fn they_want_better_land_than_houses_do() {
    // Demand the least and most eager lots of the block wait for.
    let wanted = |w: &World, zone| {
        let lots = w
            .lots
            .active_lots()
            .filter(|&l| w.lots.front_x[l as usize] < 121.0);
        let of = lots.map(|l| w.land_threshold(l, zone));
        of.fold((i32::MAX, 0), |(lo, hi), v| (lo.min(v), hi.max(v)))
    };
    let mut w = city(RoadNetwork::generate_lattice(3, 2, 120.0));
    fill(&mut w, Zone::Townhouse);
    run(&mut w, 1_500);
    assert_eq!(wanted(&w, Zone::ResidentialLow), (0, 0));
    let (_, plain) = wanted(&w, Zone::Townhouse);
    // Fewer than the 10 from which the page says the town wants homes.
    assert!((5..10).contains(&plain), "{plain} people");
    // Shops on the next block and trees along the street settle it.
    assert!(w.apply(Command::FillBlock {
        x: 180.0,
        y: 60.0,
        zone: Zone::CommercialLow
    }));
    for (x, y) in [(60.0, 0.0), (0.0, 60.0), (120.0, 60.0), (60.0, 120.0)] {
        let class = RoadClass::TreeLined;
        assert!(w.apply(Command::SetRoadClass { x, y, class }));
    }
    run(&mut w, 3_000);
    let (lo, hi) = wanted(&w, Zone::Townhouse);
    assert!(lo == 0 && hi < plain, "{lo} to {hi}, from {plain}");
}

#[test]
fn a_row_survives_a_save() {
    let mut w = block();
    fill(&mut w, Zone::Townhouse);
    run(&mut w, 1_500);
    let mut twin = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(twin.state_hash(), w.state_hash());
    assert!(w.supply_holds() && twin.supply_holds());
    run(&mut w, 500);
    run(&mut twin, 500);
    assert_eq!(twin.state_hash(), w.state_hash());
}
