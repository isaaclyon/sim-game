//! Quarters where people live, work and shop side by side.

use super::{Heart, Kind, Place, Way, all, some};
use crate::era::Era;
use crate::road::RoadClass;
use crate::zone::Zone;

const STREET: &[RoadClass] = &[RoadClass::Street];
const TREES: &[RoadClass] = &[RoadClass::TreeLined];
const ROWS: &[Zone] = &[Zone::Townhouse, Zone::ResidentialLow];
const HOUSES: &[Zone] = &[Zone::ResidentialLow];
/// Flats over shops, or only shops in a village.
const OVER_SHOPS: &[Zone] = &[Zone::Mixed, Zone::CommercialLow];
const FLATS: &[Zone] = &[Zone::ResidentialHigh];

pub(super) const OLD_TOWN: Kind = Kind {
    era: Era::Village,
    depth: 58.0,
    length: 92.0,
    deepest: 80.0,
    gap: 27.0,
    uneven: 1.0,
    regular: false,
    lengthwise: false,
    straight_on: -0.5,
    way: Way::Bent(0.07),
    rounding: 16.0,
    heart: Heart::Square(62.0, 46.0),
    crescents: 0.0,
    closes: 0.0,
    around: &[RoadClass::Street],
    main: &[RoadClass::Street],
    street: &[RoadClass::Street],
    park_from: 0.0,
    link: 160.0,
    links: 3,
    rules: &[
        all(Place::Square, &[Zone::Mixed, Zone::CommercialLow]),
        some(Place::Main(105.0), 60, &[Zone::Mixed, Zone::CommercialLow]),
        some(
            Place::Within(0.6),
            80,
            &[Zone::Townhouse, Zone::ResidentialLow],
        ),
        some(Place::Rest, 20, &[Zone::Townhouse, Zone::ResidentialLow]),
        all(Place::Rest, &[Zone::ResidentialLow]),
    ],
};

pub(super) const NEIGHBORHOOD: Kind = Kind {
    era: Era::Village,
    depth: 72.0,
    length: 165.0,
    deepest: 96.0,
    gap: 42.0,
    uneven: 0.45,
    regular: false,
    lengthwise: false,
    straight_on: -0.6,
    way: Way::Smooth,
    rounding: 48.0,
    heart: Heart::Collector,
    crescents: 7.0,
    closes: 6.0,
    around: &[RoadClass::Street],
    main: &[RoadClass::TreeLined],
    street: &[RoadClass::Street],
    park_from: 6.0,
    link: 200.0,
    links: 2,
    rules: &[
        all(Place::Corner(46.0), &[Zone::CommercialLow]),
        some(
            Place::Main(f32::MAX),
            40,
            &[Zone::Townhouse, Zone::ResidentialLow],
        ),
        all(Place::Rest, &[Zone::ResidentialLow]),
    ],
};

/// One straight, wide street of shops, and quieter streets of homes behind it.
pub(super) const MAIN_STREET: Kind = Kind {
    era: Era::Village,
    depth: 66.0,
    length: 104.0,
    deepest: 88.0,
    gap: 34.0,
    uneven: 0.25,
    regular: true,
    lengthwise: false,
    straight_on: 0.9,
    way: Way::Straight,
    rounding: 18.0,
    heart: Heart::Collector,
    crescents: 0.0,
    closes: 0.0,
    around: STREET,
    main: &[RoadClass::Main, RoadClass::TreeLined],
    street: STREET,
    park_from: 9.0,
    link: 180.0,
    links: 3,
    rules: &[
        all(Place::Main(130.0), OVER_SHOPS),
        some(Place::Main(f32::MAX), 65, OVER_SHOPS),
        all(Place::Main(f32::MAX), &[Zone::CommercialLow]),
        some(Place::Rest, 40, ROWS),
        all(Place::Rest, HOUSES),
    ],
};

/// A tight grid about a square: stores, then offices, then flats.
pub(super) const DOWNTOWN: Kind = Kind {
    era: Era::Town,
    depth: 82.0,
    length: 98.0,
    deepest: 104.0,
    gap: 44.0,
    uneven: 0.05,
    regular: true,
    lengthwise: false,
    straight_on: 1.6,
    way: Way::Straight,
    rounding: 14.0,
    heart: Heart::Square(78.0, 60.0),
    crescents: 0.0,
    closes: 0.0,
    around: &[RoadClass::Main],
    main: &[RoadClass::Main],
    street: STREET,
    park_from: 0.0,
    link: 220.0,
    links: 4,
    rules: &[
        all(Place::Square, &[Zone::CommercialHigh]),
        some(Place::Main(f32::MAX), 55, &[Zone::CommercialHigh]),
        all(Place::Main(f32::MAX), &[Zone::Office]),
        some(Place::Within(0.55), 60, &[Zone::Office]),
        some(Place::Rest, 45, &[Zone::Mixed]),
        all(Place::Rest, FLATS),
    ],
};

/// Flats over shops along the water, and lower rows on the streets that lead down to it.
pub(super) const WATERFRONT: Kind = Kind {
    era: Era::Village,
    depth: 66.0,
    length: 112.0,
    deepest: 90.0,
    gap: 36.0,
    uneven: 0.4,
    regular: false,
    lengthwise: false,
    straight_on: 0.3,
    way: Way::Bent(0.03),
    rounding: 24.0,
    heart: Heart::Shore,
    crescents: 0.0,
    closes: 0.0,
    around: TREES,
    main: TREES,
    street: STREET,
    park_from: 3.0,
    link: 200.0,
    links: 3,
    rules: &[
        some(Place::Shore(62.0), 75, OVER_SHOPS),
        all(
            Place::Shore(62.0),
            &[Zone::ResidentialHigh, Zone::ResidentialLow],
        ),
        some(
            Place::Shore(150.0),
            35,
            &[Zone::ResidentialHigh, Zone::Townhouse, Zone::ResidentialLow],
        ),
        some(Place::Rest, 75, ROWS),
        all(Place::Rest, HOUSES),
    ],
};

/// Towers of flats and stores at the bus stop, lower with every street away from it.
pub(super) const TRANSIT_VILLAGE: Kind = Kind {
    era: Era::Town,
    depth: 72.0,
    length: 108.0,
    deepest: 94.0,
    gap: 38.0,
    uneven: 0.3,
    regular: false,
    lengthwise: false,
    straight_on: 0.4,
    way: Way::Bent(0.05),
    rounding: 26.0,
    heart: Heart::Stop,
    crescents: 0.0,
    closes: 0.0,
    around: STREET,
    main: &[RoadClass::BusLanes, RoadClass::TreeLined],
    street: &[RoadClass::TreeLined],
    park_from: 6.0,
    link: 220.0,
    links: 3,
    rules: &[
        all(Place::Corner(58.0), &[Zone::CommercialHigh]),
        all(Place::Main(150.0), &[Zone::Mixed]),
        all(Place::Within(0.4), FLATS),
        all(Place::Main(f32::MAX), &[Zone::Mixed]),
        all(Place::Within(0.72), ROWS),
        all(Place::Rest, HOUSES),
    ],
};

/// Workshops, shops and homes wall to wall in small blocks.
pub(super) const WORKSHOP: Kind = Kind {
    era: Era::Village,
    depth: 68.0,
    length: 108.0,
    deepest: 92.0,
    gap: 32.0,
    uneven: 0.8,
    regular: false,
    lengthwise: false,
    straight_on: 0.1,
    way: Way::Straight,
    rounding: 16.0,
    heart: Heart::None,
    crescents: 0.0,
    closes: 0.0,
    around: STREET,
    main: STREET,
    street: STREET,
    park_from: 0.0,
    link: 180.0,
    links: 3,
    rules: &[
        some(Place::Rest, 42, &[Zone::IndustrialLow]),
        some(Place::Rest, 30, OVER_SHOPS),
        some(Place::Rest, 80, ROWS),
        all(Place::Rest, HOUSES),
    ],
};
