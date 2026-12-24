use super::*;
use crate::road::{RoadClass, RoadNetwork};

/// `c` car, `b` bus, `k` bike, `t` trees, `m` median, `s` sidewalk; capitals run back. Widths in decimetres.
fn layout(main: bool, strips: &str) -> Layout {
    let strips = strips.split_whitespace().map(|w| {
        let c = w.chars().next().unwrap();
        let kind = match c.to_ascii_lowercase() {
            'c' => StripKind::Car,
            'b' => StripKind::Bus,
            'k' => StripKind::Bike,
            't' => StripKind::Trees,
            'm' => StripKind::Median,
            's' => StripKind::Sidewalk,
            'p' => StripKind::Platform,
            _ => StripKind::Barrier,
        };
        Strip {
            kind,
            back: c.is_ascii_uppercase(),
            turns: 0,
            width: w[1..].parse().unwrap(),
        }
    });
    Layout {
        main,
        strips: strips.collect(),
    }
}

fn road(class: RoadClass) -> RoadNetwork {
    let mut net = RoadNetwork::default();
    let a = net.add_node(0.0, 0.0);
    let b = net.add_node(100.0, 0.0);
    net.add_road(a, b, class);
    net
}

/// The presets are cases of the same rules: a design with a preset's lanes acts and costs the
/// same.
#[test]
fn a_design_with_a_presets_lanes_is_that_preset() {
    use crate::junction::Along;
    use crate::traffic::Track;
    for (preset, price) in [
        (RoadClass::Street, 10.0),
        (RoadClass::Main, 25.0),
        (RoadClass::BusLanes, 30.0),
        (RoadClass::OneWay, 12.0),
        (RoadClass::BikeLanes, 14.0),
    ] {
        let l = Layout::of_preset(preset).unwrap();
        assert_eq!(l.check(), Ok(()), "{preset:?}");
        let design = RoadClass::Custom(l.design(0));
        let (was, now) = (road(preset), road(design));
        assert_eq!(l.design(0).price(), price, "{preset:?}");
        assert_eq!(design.speed(), preset.speed());
        assert_eq!(design.kerb(), preset.kerb());
        assert_eq!(design.half_m(), preset.half_m());
        assert_eq!(design.is_main(), preset.is_main());
        assert_eq!(design.closes_lanes(), preset.closes_lanes());
        for lane in [0, 1] {
            assert_eq!(now.drives(lane), was.drives(lane));
            assert_eq!(now.tracks(lane), was.tracks(lane));
            assert_eq!(now.keeps_kerb(lane), was.keeps_kerb(lane));
            assert_eq!(now.felt(lane), was.felt(lane));
            assert_eq!(
                Along::walking(&now, lane, 0).side,
                Along::walking(&was, lane, 0).side
            );
            let rider = Along::riding(&now, lane).side - Along::riding(&was, lane).side;
            assert!(rider.abs() < 0.11, "{preset:?}: {rider}");
            if was.drives(lane) {
                for t in Track::of(&was, lane) {
                    let cars = Along::driving(&now, t).side - Along::driving(&was, t).side;
                    assert!(cars.abs() < 0.01, "{preset:?}: {cars}");
                }
            }
        }
    }
    let trees = Layout::of_preset(RoadClass::TreeLined).unwrap().design(0);
    assert_eq!(trees.price(), 16.0);
    assert_eq!(
        RoadClass::Custom(trees).tree_rows(),
        RoadClass::TreeLined.tree_rows()
    );
}

#[test]
fn an_uneven_design_has_its_own_lanes_each_way_and_turns_round() {
    // One lane back, a median, two on: the divide lies left of the middle.
    let l = layout(true, "C30 m10 c30 b30 k14");
    assert_eq!(l.check(), Ok(()));
    let class = RoadClass::Custom(l.design(3));
    let net = road(class);
    assert!(net.tracks(1) == 1 && net.tracks(0) == 2);
    assert!(net.keeps_kerb(0) && !net.keeps_kerb(1));
    let [on, back] = [false, true].map(|b| *class.side(b));
    assert_eq!([on.track_m(1), on.track_m(0)], [-0.2, 2.8]);
    assert_eq!(back.track_m(0), 4.2);
    assert_eq!(on.rider_m(), 5.0);
    // Riders the other way keep to the edge of the lane there.
    assert_eq!(back.rider_m(), 5.2);
    let turned = class.flipped();
    assert_ne!(turned, class);
    assert_eq!(turned.flipped(), class);
    assert_eq!(turned.code(), class.code() + 1);
    assert_eq!([false, true].map(|b| *turned.side(b)), [back, on]);
    let net = road(turned);
    assert!(net.tracks(1) == 2 && net.tracks(0) == 1 && net.keeps_kerb(1));
    let even = RoadClass::Custom(layout(false, "k14 C30 t10 c30 k14").design(0));
    assert_ne!(even.flipped(), even, "both bike lanes run on");
    let even = RoadClass::Custom(layout(false, "K14 C30 t10 c30 k14").design(0));
    assert_eq!(even.flipped(), even);
}

/// What stands between two lanes going one way parts them, whatever divides the directions.
#[test]
fn dividers_part_a_lanes_tracks_into_groups() {
    let groups = |strips: &str| {
        let l = layout(true, strips);
        assert_eq!(l.check(), Ok(()), "{strips}");
        (l.design(0).section().sides)
            .map(|s| -> Vec<_> { (s.tracks().iter()).map(|t| (t.kind, t.group)).collect() })
    };
    let (car, bus) = (StripKind::Car, StripKind::Bus);
    let one = vec![(car, 0), (car, 0)];
    assert_eq!(groups("C28 C28 m8 c28 c28"), [one.clone(), one.clone()]);
    let two = vec![(car, 0), (car, 1)];
    assert_eq!(groups("t10 c30 x4 c30 m6 t10"), [two.clone(), vec![]]);
    assert_eq!(groups("K14 C30 t10 C30 c30"), [vec![(car, 0)], two.clone()]);
    assert_eq!(
        groups("C30 c30 x4 x4 b30"),
        [vec![(bus, 0), (car, 1)], vec![(car, 0)]]
    );
}

#[test]
fn roads_nobody_could_drive_are_refused_with_the_strip_at_fault() {
    for (strips, fault, at) in [
        ("", Fault::NoCars, None),
        ("K14 k14 t10", Fault::NoCars, None),
        ("C40 C40 C40 C40 c40 c40 c40 c40", Fault::TooWide, None),
        ("c30 c30 c30 c30 c30", Fault::TooManyLanes, Some(4)),
        ("c30 C30", Fault::Crossed, Some(1)),
        ("k14 C30 c30", Fault::Crossed, Some(1)),
        ("B30 c30", Fault::BusAlone, Some(0)),
        ("C30 b30 c30", Fault::BusAlone, Some(1)),
        ("C30 c30 c30 c30 b30 c30", Fault::TooManyLanes, Some(5)),
        ("C30 c30 k14 k14", Fault::TwoBikeLanes, Some(3)),
        ("C22 c30", Fault::StripWidth, Some(0)),
        ("C31 c30", Fault::StripWidth, Some(0)),
        ("s20 C30 c30", Fault::WalkPlace, Some(2)),
        ("C30 s20 c30", Fault::WalkPlace, Some(0)),
        ("s20 C30 s20 c30 s20", Fault::WalkPlace, Some(2)),
        ("s20", Fault::WalkPlace, Some(0)),
        ("s20 s20", Fault::NoCars, None),
        ("s18 C30 c30 s20", Fault::StripWidth, Some(0)),
        (
            "s20 C32 C32 C32 c32 c32 c32 s60",
            Fault::WalkTooWide,
            Some(7),
        ),
    ] {
        assert_eq!(layout(false, strips).check(), Err((fault, at)), "{strips}");
    }
}

/// Sidewalks move nothing between them, whichever way the road runs.
#[test]
fn sidewalks_have_widths_of_their_own() {
    let plain = *layout(true, "C28 K14 c30").design(0).section();
    let l = layout(true, "s20 C28 K14 c30 s44");
    assert_eq!(l.check(), Ok(()));
    let class = RoadClass::Custom(l.design(0));
    let section = class.section();
    assert_eq!(section.half_m(), plain.half_m());
    // The ground goes by the wider side.
    assert_eq!(section.kerb_m(), 8.0);
    assert_eq!([true, false].map(|b| class.side(b).edge_cm()), [560, 800]);
    let turned = class.flipped();
    assert_eq!([true, false].map(|b| turned.side(b).edge_cm()), [800, 560]);
    for (side, was) in section.sides.iter().zip(&plain.sides) {
        assert_eq!(side.tracks(), was.tracks());
        assert_eq!(
            (side.rider_m(), side.bike_inside),
            (was.rider_m(), was.bike_inside)
        );
    }
    assert!(section.sides[1].bike_inside && !section.sides[0].bike_inside);
    // $2.50 a metre for each beyond the usual two.
    let price = |s: &str| layout(true, s).design(0).price();
    assert_eq!(price("s20 C28 c30 s20"), price("C28 c30"));
    assert_eq!(price("s20 C28 c30 s44"), price("C28 c30") + 6.0);
}

/// A design says so when it takes more ground than a street, and one too wide says by how much.
#[test]
fn a_design_says_how_much_ground_it_takes() {
    let wide = |s: &str| layout(false, s).notes() & (NOTE_WIDE | NOTE_WIDER | NOTE_WIDEST);
    assert_eq!(wide("s20 C40 c40 s20"), 0);
    assert_eq!(wide("s20 C40 c40 s28"), NOTE_WIDER);
    assert_eq!(wide("s20 C40 c40 s40"), NOTE_WIDE);
    assert_eq!(wide("C40 c42"), NOTE_WIDE);
    assert_eq!(wide("s20 C40 c40 s42"), NOTE_WIDEST);
    let l = layout(true, "s30 C40 C40 C40 c40 c40 c40 s40");
    assert_eq!(l.check(), Err((Fault::WalkTooWide, Some(7))));
    assert_eq!((l.beyond_m(7), l.beyond_m(0)), (1.0, 0.0));
}

/// Without sidewalks of their own, roads wider than a main road have 2 m beside their lanes, and
/// those up to that keep the ground they had.
#[test]
fn wide_roads_reach_farther_and_the_ready_ones_can_be_built() {
    let kerb = |s: &str| layout(true, s).design(0).section().kerb_m();
    assert_eq!(kerb("C40 c40"), 6.0);
    assert_eq!(kerb("C30 C30 c30 c30"), 8.0);
    assert_eq!(kerb("C30 C30 C30 c30 c30 c30"), 11.0);
    for (name, l) in Layout::ready() {
        assert_eq!(l.check(), Ok(()), "{name}");
        assert!(l.design(0).section().kerb_m() <= 15.0);
    }
    assert_eq!(Layout::ready()[0].1.design(0).section().kerb_m(), 13.6);
}

/// A platform stands to the right of an inner bus lane, and nowhere else (ADR 0094).
#[test]
fn a_platform_serves_the_innermost_lane() {
    let fault = |strips: &str| layout(true, strips).check().map_err(|(f, _)| f);
    assert_eq!(fault("C30 C30 p30 B32 b32 p30 c30 c30"), Ok(()));
    assert_eq!(fault("C30 m10 b32 p20 c30"), Ok(()));
    assert_eq!(fault("C30 c30 b32 p20 c30"), Err(Fault::PlatformPlace));
    assert_eq!(fault("C30 p30 b32 c30"), Err(Fault::PlatformPlace));
    assert_eq!(fault("C30 b32 m10 c30"), Err(Fault::BusAlone));
    assert_eq!(fault("C30 b32 p30"), Err(Fault::BusAlone));
    assert_eq!(fault("C30 c30 p30"), Err(Fault::PlatformPlace));

    let l = layout(true, "C30 C30 p30 B32 b32 p30 c30 c30");
    let net = road(RoadClass::Custom(l.design(0)));
    for lane in [0, 1] {
        assert_eq!(net.side(lane).platform(), Some([3.2, 6.2]));
        assert_eq!(net.open_tracks(lane, false), 0..2);
        assert_eq!(net.open_tracks(lane, true), 2..3);
        assert!(net.is_parted(lane) && net.has_inner_buses(lane));
    }
    let one = road(RoadClass::Custom(
        layout(true, "C30 m10 b32 p20 c30").design(0),
    ));
    assert!(one.has_inner_buses(0) && !one.has_inner_buses(1));
}

/// Medians and platforms wide enough to stand on part the way over a road.
#[test]
fn wide_islands_part_a_crossing_into_stages() {
    let stages = |strips: &str| {
        let over = layout(true, strips).way_over();
        let all = over.stages.iter().map(|s| (s.lo, s.hi, s.tracks));
        (all.collect::<Vec<_>>(), over.walled)
    };
    assert!(!stages("C30 c30").1);
    assert_eq!(
        stages("t10 C30 c30 t10"),
        (vec![(-4.0, 4.0, [1, 1])], false)
    );
    assert_eq!(stages("C30 m10 c30"), (vec![(-3.5, 3.5, [1, 1])], true));
    assert_eq!(
        stages("C32 C32 m20 c32 c32"),
        (vec![(-7.4, -1.0, [0, 3]), (1.0, 7.4, [3, 0])], true)
    );
    assert_eq!(
        stages("C30 C30 p30 B32 b32 p30 c30 c30"),
        (
            vec![
                (-12.2, -6.2, [0, 3]),
                (-3.2, 3.2, [4, 4]),
                (6.2, 12.2, [3, 0])
            ],
            true
        )
    );
}
