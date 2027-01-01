//! Footprints use lot polygons, never the zone grid. All clipping uses the fixed polygon grid.
use std::collections::BTreeSet;

use i_overlay::mesh::int::outline::offset::IntOutlineOffset;
use i_overlay::mesh::int::style::IntOutlineStyle;

use crate::block::ROAD_HALF_WIDTH;
use crate::frontage::kerb;
use crate::geometry::Point;
use crate::lot::{LotId, Lots};
use crate::poly::{self, Area, Ring};
use crate::rng::Rng;
use crate::road::RoadNetwork;
use crate::world::ParkingPolicy;
use crate::zone::Zone;

const MIN_FOOTPRINT: f32 = 25.0;
/// A house off the middle of its lot leaves this much beside it, metres, and is never more than
/// `MOST_ASIDE` from the middle (ADR 0090).
const SIDE_YARD: f32 = 2.0;
const MOST_ASIDE: f32 = 7.0;
/// Shallowest store, metres back from the pavement; the deepest are 6 m more (ADR 0075).
const STORE_DEPTH: f32 = 24.0;

pub(super) fn make(
    lots: &Lots,
    lot: LotId,
    roads: &RoadNetwork,
    zone: Zone,
    policy: ParkingPolicy,
    rng: &mut Rng,
) -> Option<Vec<Point>> {
    let l = lot as usize;
    // Every lot already excludes all nearby roads, including sidewalks (ADR 0079).
    let clear = poly::ring(lots.outline(lot).iter().copied());
    let lot_area = poly::area(&clear).abs();
    if lot_area < MIN_FOOTPRINT {
        return None;
    }
    let apron = crate::world::parking::apron_area(zone, policy, lot_area);
    let shrink = if apron > 0.0 {
        ((lot_area - apron) / lot_area).clamp(0.45, 1.0).sqrt()
    } else {
        1.0
    };
    let apron_depth = if apron > 0.0 {
        (apron / lots.frontage[l].max(6.0)).min(12.0)
    } else {
        0.0
    };
    let facing = (lots.facing_x[l], lots.facing_y[l]);
    let front = (lots.front_x[l], lots.front_y[l]);
    let road = lots.road[l];
    let (a, b) = roads.road_ends(road);
    let nearby: BTreeSet<_> = [a, b]
        .into_iter()
        .flat_map(|n| roads.out_lanes(n))
        .map(|&lane| lane / 2)
        .chain([road])
        .collect();
    let wider = roads.road_class(road).wider_m();
    let ring = match zone {
        Zone::ResidentialLow => {
            let width = ((lots.frontage[l] - 4.0) * shrink).clamp(5.0, 14.0);
            // Vary front yards even when every house fits at the minimum setback.
            let base_setback = wider + 8.0 + rng.below(7) as f32;
            let setback = base_setback + (apron_depth * 0.5).min(4.0);
            // A house on a wide lot stands to one side of it, more often than not.
            let spare = ((lots.frontage[l] - width) / 2.0 - SIDE_YARD).clamp(0.0, MOST_ASIDE);
            let aside = spare * rng.range(-1.0, 1.0);
            let right = (-facing.1, facing.0);
            let front = (front.0 + right.0 * aside, front.1 + right.1 * aside);
            road_box(&clear, front, facing, (width, 14.0 * shrink), setback)
                .or_else(|| road_box(&clear, front, facing, (width, 14.0), base_setback))
        }
        Zone::CommercialLow => {
            // Keep the trading floor small even when the lot reaches deep into a block.
            // Two frontage slots in each eight-slot run may share walls; the other six
            // keep side gaps. Curved and irregular sites still have to fit a rectangle.
            let (ax, ay) = (roads.node_x[a as usize], roads.node_y[a as usize]);
            let (bx, by) = (roads.node_x[b as usize], roads.node_y[b as usize]);
            let length = (bx - ax).hypot(by - ay);
            let along = ((front.0 - ax) * (bx - ax) + (front.1 - ay) * (by - ay)) / length;
            let slot = (along / crate::block::LOT_WIDTH).floor() as i32;
            let paired = matches!(slot.rem_euclid(8), 3 | 4) && lots.frontage[l] <= 18.0;
            let width = if paired {
                lots.frontage[l] * shrink
            } else {
                (lots.frontage[l] - 3.0) * shrink
            };
            let depth = (10.0 + rng.below(7) as f32) * shrink;
            let width_at_road = kerb(roads.road_class(road)) + (apron_depth * 0.6).min(6.0);
            road_box(
                &clear,
                front,
                facing,
                (width.clamp(5.0, 18.0), depth.max(6.0)),
                width_at_road,
            )
        }
        Zone::IndustrialLow | Zone::IndustrialHigh => {
            // Integer offsets are deterministic, including at concave corners.
            let gap = 2.0 + rng.below(3) as f32;
            let style = IntOutlineStyle::new(-(gap * 256.0) as i32);
            let inset = clear
                .validate_outline(&style)
                .ok()
                .and_then(|()| clear.outline(&style).ok())
                .and_then(largest)?;
            let frontage = lots.frontage[l];
            let depth = if frontage < 24.0 {
                rng.range(14.0, 24.0)
            } else if frontage < 48.0 {
                rng.range(24.0, 38.0)
            } else {
                rng.range(32.0, 48.0)
            } * shrink;
            let width = (frontage * rng.range(0.65, 0.85) * shrink).max(5.0);
            let setback =
                wider + ROAD_HALF_WIDTH + rng.range(4.0, 9.0) + (apron_depth * 0.4).min(5.0);
            // A pointed lot can be a yard, but must not turn into a wedge-shaped shed.
            road_box(&inset, front, facing, (width, depth.max(8.0)), setback)
        }
        // Wall to wall along the street, with a yard behind the shops (ADR 0075).
        Zone::CommercialHigh => {
            let depth = (wider + ROAD_HALF_WIDTH + STORE_DEPTH + rng.below(7) as f32) * shrink;
            front_part(
                &clear,
                front,
                facing,
                depth.max(wider + ROAD_HALF_WIDTH + 10.0),
            )
        }
        // Both stand in their garden, nearer the street than houses do, and take more of the lot.
        Zone::Plex | Zone::WalkUp => {
            let most = if zone == Zone::Plex { 15.0 } else { 26.0 };
            let width = ((lots.frontage[l] - 3.0) * shrink).clamp(7.0, most);
            let setback = wider + 8.0 + rng.below(3) as f32;
            road_box(&clear, front, facing, (width, 13.0), setback)
        }
        Zone::Townhouse => super::row::house(clear, lots, lot, roads, &nearby, rng),
        Zone::ResidentialHigh | Zone::Mixed | Zone::Office => {
            if apron_depth > 1.5 {
                // Keep the streetwall frontage and reserve surface parking at the rear of the lot.
                let depth = (lot_area / lots.frontage[l].max(6.0) - apron_depth).max(12.0);
                front_part(&clear, front, facing, wider + ROAD_HALF_WIDTH + depth).or(Some(clear))
            } else {
                Some(clear)
            }
        }
        Zone::None
        | Zone::Homes
        | Zone::Shops
        | Zone::HomesMixed
        | Zone::ShopsMixed
        | Zone::Industry
        | Zone::PrimarySchool
        | Zone::PublicSpace
        | Zone::HighSchool => None,
    }?;
    Some(ring.into_iter().map(poly::to_point).collect())
}

/// The largest piece of `land` within `depth` metres of the road's centre line.
fn front_part(land: &Ring, front: Point, facing: Point, depth: f32) -> Option<Ring> {
    const FAR: f32 = 1_000.0;
    let right = (-facing.1, facing.0);
    let point = |x: f32, y: f32| {
        (
            front.0 + right.0 * x - facing.0 * y,
            front.1 + right.1 * x - facing.1 * y,
        )
    };
    let behind = poly::ring([
        point(-FAR, depth),
        point(FAR, depth),
        point(FAR, FAR),
        point(-FAR, FAR),
    ]);
    largest(poly::subtract(std::slice::from_ref(land), &[behind]))
}

pub(super) fn largest(areas: Vec<Area>) -> Option<Ring> {
    areas
        .into_iter()
        .filter(|a| a.len() == 1)
        .map(|mut a| a.remove(0))
        .filter(|r| poly::area(r) >= MIN_FOOTPRINT)
        .max_by(|a, b| poly::area(a).total_cmp(&poly::area(b)))
}

/// Fit a road-aligned box, shrinking it on irregular lots. Exact polygon subtraction
/// (not just corner containment) prevents boxes crossing concave lot edges.
fn road_box(land: &Ring, front: Point, facing: Point, size: Point, setback: f32) -> Option<Ring> {
    let right = (-facing.1, facing.0);
    let (width, depth) = size;
    let mut best: Option<Ring> = None;
    let mut best_area = MIN_FOOTPRINT;
    for scale in [1.0, 0.85, 0.7, 0.55, 0.4] {
        let (w, d) = (width * scale, depth * scale);
        for back in [setback, setback + 6.0, setback + 14.0, setback + 22.0] {
            for side in [0.0, -width / 4.0, width / 4.0] {
                let p = (
                    front.0 - facing.0 * back + right.0 * side,
                    front.1 - facing.1 * back + right.1 * side,
                );
                let point = |x: f32, y: f32| {
                    (
                        p.0 + right.0 * x - facing.0 * y,
                        p.1 + right.1 * x - facing.1 * y,
                    )
                };
                let ring = poly::ring([
                    point(-w / 2.0, 0.0),
                    point(w / 2.0, 0.0),
                    point(w / 2.0, d),
                    point(-w / 2.0, d),
                ]);
                let area = poly::area(&ring);
                if area > best_area
                    && poly::subtract(std::slice::from_ref(&ring), std::slice::from_ref(land))
                        .is_empty()
                {
                    best_area = area;
                    best = Some(ring);
                }
            }
        }
        if best.is_some() {
            break;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::LotPlan;
    use crate::road::RoadClass;

    fn lot(outline: Vec<Point>) -> (Lots, RoadNetwork) {
        let mut roads = RoadNetwork::default();
        let a = roads.add_node(0.0, 0.0);
        let b = roads.add_node(100.0, 0.0);
        roads.add_road(a, b, RoadClass::Street);
        roads.rebuild_adjacency();
        let mut lots = Lots::default();
        lots.push(
            LotPlan {
                road: 0,
                frontage: 16.0,
                front: (18.0, 0.0),
                facing: (0.0, -1.0),
                outline,
                cells: vec![0],
            },
            [0.0, 0.0, 100.0, 100.0],
        );
        lots.fit(&roads);
        (lots, roads)
    }

    #[test]
    fn houses_have_yards_industry_has_gaps_and_dense_buildings_keep_party_walls() {
        let (lots, roads) = lot(vec![(10.0, 4.0), (26.0, 4.0), (26.0, 60.0), (10.0, 60.0)]);
        let zero = ParkingPolicy {
            res: 0,
            com: 0,
            off: 0,
            ind: 0,
            curb_fee: 0,
            garage_fee: 0,
        };
        for zone in [
            Zone::ResidentialLow,
            Zone::IndustrialLow,
            Zone::ResidentialHigh,
            Zone::CommercialLow,
        ] {
            let outline = make(&lots, 0, &roads, zone, zero, &mut Rng::new(1)).unwrap();
            let r = poly::ring(outline);
            let bounds = poly::bounds(&r);
            assert!(
                poly::subtract(&[r], &[poly::ring(lots.outline(0).iter().copied())]).is_empty()
            );
            match zone {
                Zone::ResidentialLow => {
                    assert!(bounds[0] > 10.0 && bounds[2] < 26.0);
                    assert!(bounds[1] >= 8.0 && bounds[3] < 60.0);
                }
                Zone::CommercialLow => {
                    assert!(bounds[2] - bounds[0] <= 18.01);
                    assert!(bounds[3] - bounds[1] <= 16.01);
                    assert!(bounds[3] < 60.0, "shops leave rear space");
                }
                Zone::IndustrialLow => {
                    assert!(bounds[0] >= 12.0 && bounds[2] <= 24.0);
                    assert!(bounds[1] >= 6.79 && bounds[3] <= 58.0);
                }
                _ => {
                    assert_eq!((bounds[0], bounds[2]), (10.0, 26.0));
                    assert!((bounds[1] - 6.0).abs() < 0.01);
                }
            }
        }
    }

    #[test]
    fn irregular_and_concave_lots_never_produce_outside_footprints() {
        for outline in [
            vec![(10.0, 4.0), (26.0, 4.0), (40.0, 50.0), (20.0, 60.0)],
            vec![
                (10.0, 4.0),
                (26.0, 4.0),
                (26.0, 30.0),
                (19.0, 30.0),
                (19.0, 18.0),
                (10.0, 18.0),
            ],
        ] {
            let (lots, roads) = lot(outline);
            for zone in [
                Zone::ResidentialLow,
                Zone::IndustrialHigh,
                Zone::CommercialLow,
                Zone::CommercialHigh,
            ] {
                let Some(ring) = make(
                    &lots,
                    0,
                    &roads,
                    zone,
                    ParkingPolicy::default(),
                    &mut Rng::new(1),
                ) else {
                    assert_eq!(
                        zone,
                        Zone::IndustrialHigh,
                        "awkward industrial sites may stay open"
                    );
                    continue;
                };
                let inside = poly::ring(ring);
                let outside = poly::subtract(
                    std::slice::from_ref(&inside),
                    &[poly::ring(lots.outline(0).iter().copied())],
                );
                assert!(outside.is_empty());
                assert!(poly::area(&inside) >= MIN_FOOTPRINT);
            }
        }
    }

    #[test]
    fn house_setbacks_vary_even_when_full_size_houses_fit() {
        let (lots, roads) = lot(vec![(10.0, 4.0), (26.0, 4.0), (26.0, 60.0), (10.0, 60.0)]);
        let zero = ParkingPolicy {
            res: 0,
            ..ParkingPolicy::default()
        };
        let make_seed = |seed| {
            make(
                &lots,
                0,
                &roads,
                Zone::ResidentialLow,
                zero,
                &mut Rng::new(seed),
            )
            .unwrap()
        };
        let first = make_seed(1);
        assert_eq!(first, make_seed(1));
        let mut setbacks = BTreeSet::new();
        for seed in 1..32 {
            let ring = poly::ring(make_seed(seed));
            let bounds = poly::bounds(&ring);
            assert_eq!(bounds[2] - bounds[0], 12.0);
            assert_eq!(bounds[3] - bounds[1], 14.0);
            assert!((8.0..=14.0).contains(&bounds[1]));
            setbacks.insert((bounds[1] * 256.0) as i32);
            assert!(
                poly::subtract(&[ring], &[poly::ring(lots.outline(0).iter().copied())]).is_empty()
            );
        }
        assert!(
            setbacks.len() >= 4,
            "roomy lots must not all use the minimum setback"
        );
    }

    #[test]
    fn industrial_yards_vary_without_changing_a_given_seeds_footprint() {
        let (mut lots, roads) = lot(vec![(0.0, 4.0), (64.0, 4.0), (64.0, 60.0), (0.0, 60.0)]);
        lots.frontage[0] = 64.0;
        lots.front_x[0] = 32.0;
        let make_seed = |seed| {
            make(
                &lots,
                0,
                &roads,
                Zone::IndustrialHigh,
                ParkingPolicy::default(),
                &mut Rng::new(seed),
            )
            .unwrap()
        };
        let first = make_seed(1);
        assert_eq!(first, make_seed(1));
        for seed in 2..10 {
            let ring = make_seed(seed);
            assert_ne!(ring, first);
            let bounds = poly::bounds(&poly::ring(ring.clone()));
            assert!(bounds[0] >= 2.0 && bounds[2] <= 62.0);
            assert!(bounds[1] >= 6.79 && bounds[3] <= 58.0);
            assert!(
                poly::subtract(
                    &[poly::ring(ring)],
                    &[poly::ring(lots.outline(0).iter().copied())]
                )
                .is_empty()
            );
        }
    }

    #[test]
    fn dense_buildings_clear_the_wider_main_road_surface() {
        let (mut lots, _) = lot(vec![(10.0, 4.0), (26.0, 4.0), (26.0, 60.0), (10.0, 60.0)]);
        let mut roads = RoadNetwork::default();
        let a = roads.add_node(0.0, 0.0);
        let b = roads.add_node(100.0, 0.0);
        roads.add_road(a, b, RoadClass::Main);
        roads.rebuild_adjacency();
        lots.fit(&roads);
        let ring = make(
            &lots,
            0,
            &roads,
            Zone::CommercialHigh,
            ParkingPolicy::default(),
            &mut Rng::new(1),
        )
        .unwrap();
        assert!(
            ring.iter().all(|p| p.1 >= 8.0),
            "main road including sidewalks is 16 m wide"
        );
    }

    #[test]
    fn corner_houses_clear_a_main_road_beside_the_lot() {
        let (mut lots, _) = lot(vec![(10.0, 4.0), (26.0, 4.0), (26.0, 60.0), (10.0, 60.0)]);
        let mut roads = RoadNetwork::default();
        let a = roads.add_node(6.0, 0.0);
        let b = roads.add_node(100.0, 0.0);
        let c = roads.add_node(6.0, 100.0);
        roads.add_road(a, b, RoadClass::Street);
        roads.add_road(a, c, RoadClass::Main);
        roads.rebuild_adjacency();
        lots.fit(&roads);
        let ring = make(
            &lots,
            0,
            &roads,
            Zone::ResidentialLow,
            ParkingPolicy::default(),
            &mut Rng::new(1),
        )
        .unwrap();
        assert!(
            ring.iter().all(|p| p.0 >= 14.0),
            "the house must not extend into side-road sidewalk"
        );
        assert_eq!(ring.len(), 4, "shrinking a house must keep it a box");
    }

    #[test]
    fn too_small_lots_stay_open() {
        let (lots, roads) = lot(vec![(16.0, 4.0), (18.0, 4.0), (18.0, 8.0), (16.0, 8.0)]);
        for zone in [
            Zone::ResidentialLow,
            Zone::IndustrialLow,
            Zone::CommercialLow,
            Zone::ResidentialHigh,
        ] {
            assert!(
                make(
                    &lots,
                    0,
                    &roads,
                    zone,
                    ParkingPolicy::default(),
                    &mut Rng::new(1)
                )
                .is_none()
            );
        }
    }
}
