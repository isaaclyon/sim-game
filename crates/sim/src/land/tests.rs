use super::*;
use crate::geometry::dist;

/// The game's own map: 60 × 60 blocks and the margin around them.
const MAP: Rect = [-480.0, -480.0, 7560.0, 7560.0];

fn middle(land: Rect) -> Point {
    ((land[0] + land[2]) / 2.0, (land[1] + land[3]) / 2.0)
}

/// Whether every height cell in the square is dry, its rim included.
fn dry(land: &Land, x0: f32, y0: f32, side: f32) -> bool {
    let n = (side / 8.0) as i32;
    (0..=n).all(|i| (0..=n).all(|j| !land.needs_bridge((x0 + i as f32 * 8.0, y0 + j as f32 * 8.0))))
}

#[test]
fn every_seed_has_a_wide_flat_bank_around_the_middle_and_the_river_in_sight() {
    let c = middle(MAP);
    let mut ways = std::collections::BTreeSet::new();
    for seed in 0..100 {
        let land = Land::new(MapKind::River, seed, MAP);
        // The river lies one way from the middle; the site is a square that reaches the other.
        let beside = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)];
        let ways_to = beside.map(|(x, y): Point| {
            let far = (c.0 + x * 700.0, c.1 + y * 700.0);
            (land.bridges(c, far).first()).map(|&(from, _)| from as f32 * 700.0)
        });
        let k = (0..4)
            .filter(|&k| ways_to[k].is_some())
            .min_by(|&a, &b| ways_to[a].unwrap().total_cmp(&ways_to[b].unwrap()))
            .unwrap_or_else(|| panic!("seed {seed}: no river near the middle"));
        let away = ways_to[k].unwrap();
        assert!((170.0..=330.0).contains(&away), "seed {seed}: {away} m");
        ways.insert(k);
        let (x, y) = beside[k];
        let corner = |d: f32| -350.0 - d * 180.0;
        assert!(
            dry(&land, c.0 + corner(x), c.1 + corner(y), 700.0),
            "seed {seed}"
        );
    }
    assert_eq!(ways.len(), 4, "the river can lie any way from the middle");
}

#[test]
fn the_river_crosses_the_whole_map_and_keeps_its_width() {
    for seed in 0..20 {
        let land = Land::new(MapKind::River, seed, MAP);
        assert_eq!(land.rings.len(), 1, "seed {seed}: one river");
        let ring = &land.rings[0];
        let on = |f: &dyn Fn(&Point) -> bool| ring.iter().any(f);
        let far = (
            land.x0 + (land.cols - 1) as f32 * LAND_CELL,
            land.y0 + (land.rows - 1) as f32 * LAND_CELL,
        );
        let across = on(&|p| p.0 == land.x0) && on(&|p| p.0 == far.0);
        let up = on(&|p| p.1 == land.y0) && on(&|p| p.1 == far.1);
        assert!(across != up, "seed {seed}: from one side to the other");
        let area = poly::area(&land.clip[0]);
        let banks: f32 = (0..ring.len())
            .map(|i| dist(ring[i], ring[(i + 1) % ring.len()]))
            .sum();
        let width = 2.0 * area / (banks - 200.0);
        assert!(
            (90.0..110.0).contains(&width),
            "seed {seed}: {width} m wide"
        );
    }
}

/// The 16 m grid must not show in the bank: no corner turns by more than a few degrees.
#[test]
fn the_outline_is_smooth() {
    for seed in 0..20 {
        let land = Land::new(MapKind::River, seed, MAP);
        let ring = &land.rings[0];
        let edge = |p: Point| {
            [p.0 - land.x0, p.1 - land.y0].contains(&0.0)
                || p.0 == land.x0 + (land.cols - 1) as f32 * LAND_CELL
                || p.1 == land.y0 + (land.rows - 1) as f32 * LAND_CELL
        };
        // Tiny pieces, where the line passes close to a grid point, say nothing about its way.
        let mut line: Vec<Point> = Vec::new();
        for &p in ring.iter().filter(|&&p| !edge(p)) {
            if line.last().is_none_or(|&q| dist(p, q) > 4.0) {
                line.push(p);
            }
        }
        for w in line.windows(3) {
            let (u, v) = (
                (w[1].0 - w[0].0, w[1].1 - w[0].1),
                (w[2].0 - w[1].0, w[2].1 - w[1].1),
            );
            if dist(w[0], w[1]) > 40.0 || dist(w[1], w[2]) > 40.0 {
                continue;
            }
            let cos = (u.0 * v.0 + u.1 * v.1) / (dist(w[0], w[1]) * dist(w[1], w[2]));
            assert!(cos > 0.985, "seed {seed}: {cos} at {:?}", w[1]);
        }
    }
}

#[test]
fn the_outline_and_the_lines_across_it_agree() {
    let land = Land::new(MapKind::River, 3, MAP);
    let c = middle(MAP);
    let mut crossed = 0;
    for k in -40..40 {
        let y = c.1 + k as f32 * 93.7;
        for (a, b) in [
            ((MAP[0] + 5.0, y), (MAP[2] - 5.0, y + 211.0)),
            ((y, MAP[1] + 5.0), (y + 211.0, MAP[3] - 5.0)),
        ] {
            for (from, to) in land.below(a, b, EDGE) {
                crossed += 1;
                // A line may start or stop in the river.
                for t in [from, to]
                    .into_iter()
                    .filter(|t| (0.001..0.999).contains(t))
                {
                    let p = crate::geometry::lerp(a, b, t as f32);
                    let ring = &land.rings[0];
                    let d = (0..ring.len())
                        .map(|i| {
                            let (q, r) = (ring[i], ring[(i + 1) % ring.len()]);
                            dist(
                                crate::geometry::lerp(q, r, crate::geometry::project(q, r, p)),
                                p,
                            )
                        })
                        .fold(f32::MAX, f32::min);
                    assert!(d < 0.02, "{p:?} is {d} m off the outline");
                }
                let mid = crate::geometry::lerp(a, b, ((from + to) / 2.0) as f32);
                assert!(land.in_river(mid) && poly::contains(&land.rings[0], mid));
            }
        }
    }
    assert!(crossed > 60, "{crossed}");
}

#[test]
fn a_seed_always_makes_the_same_land() {
    let a = Land::new(MapKind::River, 8, MAP);
    assert!(a.heights == Land::new(MapKind::River, 8, MAP).heights);
    assert!(a.heights != Land::new(MapKind::River, 9, MAP).heights);
    // Changing this breaks replays of river maps: refresh those on purpose (ADR 0074).
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    a.hash_into(&mut |v| h = (h ^ v).wrapping_mul(0x0000_0100_0000_01b3));
    assert_eq!(h, 0x377c_be6a_3006_fb97, "{h:x}");
}

#[test]
fn a_flat_map_has_nothing_in_the_way() {
    let land = Land::default();
    assert!(land.is_flat() && !land.in_river((0.0, 0.0)) && !land.off_map((1e6, -1e6)));
    assert!(land.bridges((0.0, 0.0), (5000.0, 0.0)).is_empty());
    assert!(land.river_in(MAP).is_empty() && !land.wets(&[(0.0, 0.0), (9.0, 0.0), (9.0, 9.0)]));
}

#[test]
fn saved_land_comes_back_as_it_was() {
    let land = Land::new(MapKind::River, 5, MAP);
    let back = Land::restore(land.saved(), MAP, Climate::TEMPERATE).unwrap();
    assert!(back.heights == land.heights && back.rings == land.rings);
    assert!(
        Land::restore(SavedLand::default(), MAP, Climate::TEMPERATE)
            .unwrap()
            .is_flat()
    );
    let short = [MAP[0], MAP[1], MAP[2] - 64.0, MAP[3]];
    assert_eq!(
        Land::restore(land.saved(), short, Climate::TEMPERATE).err(),
        Some("land size")
    );
    for wild in [i16::MAX, slopes::SUMMIT + 1, BED - 1, i16::MIN] {
        let mut saved = Land::of(
            MAP,
            land.cols,
            land.rows,
            land.heights.clone(),
            Climate::TEMPERATE,
        )
        .saved();
        saved.steps[0] = wild;
        assert_eq!(
            Land::restore(saved, MAP, Climate::TEMPERATE).err(),
            Some("land heights")
        );
    }
}
