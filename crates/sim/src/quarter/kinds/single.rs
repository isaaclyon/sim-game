//! Quarters mostly for one use.

use super::{Heart, Kind, Place, Way, all, some};
use crate::era::Era;
use crate::road::RoadClass;
use crate::zone::Zone;

const STREET: &[RoadClass] = &[RoadClass::Street];
const TREES: &[RoadClass] = &[RoadClass::TreeLined];

pub(super) const INDUSTRIAL_PARK: Kind = Kind {
    era: Era::Village,
    depth: 116.0,
    length: 240.0,
    deepest: 126.0,
    gap: 60.0,
    uneven: 0.0,
    regular: true,
    lengthwise: false,
    straight_on: 0.8,
    way: Way::Straight,
    rounding: 26.0,
    heart: Heart::None,
    crescents: 0.0,
    closes: 0.0,
    around: &[RoadClass::Main, RoadClass::Street],
    main: &[RoadClass::Street],
    street: &[RoadClass::Street],
    park_from: 0.0,
    link: 260.0,
    links: 2,
    rules: &[all(Place::Rest, &[Zone::IndustrialLow])],
};

/// Big gardens along leafy lanes that bend with no plan at all.
pub(super) const COTTAGE_LANES: Kind = Kind {
    era: Era::Village,
    depth: 104.0,
    length: 190.0,
    deepest: 124.0,
    gap: 50.0,
    uneven: 1.0,
    regular: false,
    lengthwise: false,
    straight_on: -1.0,
    way: Way::Bent(0.13),
    rounding: 60.0,
    heart: Heart::None,
    crescents: 0.0,
    closes: 0.0,
    around: TREES,
    main: TREES,
    street: TREES,
    park_from: 0.0,
    link: 200.0,
    links: 1,
    rules: &[all(Place::Rest, &[Zone::ResidentialLow])],
};

/// Houses only, on crescents and cul-de-sacs wherever they fit.
pub(super) const WINDING_SUBURB: Kind = Kind {
    era: Era::Village,
    depth: 74.0,
    length: 210.0,
    deepest: 98.0,
    gap: 50.0,
    uneven: 0.7,
    regular: false,
    lengthwise: false,
    straight_on: -1.2,
    way: Way::Smooth,
    rounding: 70.0,
    heart: Heart::Collector,
    crescents: 3.0,
    closes: 1.8,
    around: STREET,
    main: STREET,
    street: STREET,
    park_from: 10.0,
    link: 200.0,
    links: 1,
    rules: &[all(Place::Rest, &[Zone::ResidentialLow])],
};

/// Rows of narrow houses on straight streets, all alike, with a shop at the middle corner.
pub(super) const TOWNHOUSE_ROWS: Kind = Kind {
    era: Era::Town,
    depth: 62.0,
    length: 136.0,
    deepest: 80.0,
    gap: 36.0,
    uneven: 0.0,
    regular: true,
    lengthwise: false,
    straight_on: 1.0,
    way: Way::Straight,
    rounding: 14.0,
    heart: Heart::Collector,
    crescents: 0.0,
    closes: 0.0,
    around: STREET,
    main: TREES,
    street: STREET,
    park_from: 4.0,
    link: 180.0,
    links: 3,
    rules: &[
        all(Place::Corner(30.0), &[Zone::CommercialLow]),
        all(Place::Rest, &[Zone::Homes]),
    ],
};

/// Deep green blocks, with room for towers of flats once the town asks for them (ADR 0109).
pub(super) const APARTMENT_QUARTER: Kind = Kind {
    era: Era::Town,
    depth: 112.0,
    length: 150.0,
    deepest: 124.0,
    gap: 60.0,
    uneven: 0.2,
    regular: true,
    lengthwise: false,
    straight_on: 0.6,
    way: Way::Straight,
    rounding: 34.0,
    heart: Heart::Collector,
    crescents: 0.0,
    closes: 0.0,
    around: STREET,
    main: TREES,
    street: TREES,
    park_from: 5.0,
    link: 220.0,
    links: 3,
    rules: &[
        all(Place::Corner(60.0), &[Zone::Mixed]),
        all(Place::Rest, &[Zone::Homes]),
    ],
};

/// Stores either side of a street for people on foot, inside a wide road for those who drive there.
pub(super) const SHOPPING_CENTER: Kind = Kind {
    era: Era::Town,
    depth: 96.0,
    length: 124.0,
    deepest: 120.0,
    gap: 56.0,
    uneven: 0.0,
    regular: true,
    lengthwise: false,
    straight_on: 1.0,
    way: Way::Straight,
    rounding: 30.0,
    heart: Heart::Collector,
    crescents: 0.0,
    closes: 0.0,
    around: &[RoadClass::Main, RoadClass::Street],
    main: &[RoadClass::Pedestrian],
    street: STREET,
    park_from: 0.0,
    link: 260.0,
    links: 3,
    rules: &[
        all(Place::Main(f32::MAX), &[Zone::CommercialHigh]),
        some(Place::Within(0.6), 50, &[Zone::CommercialHigh]),
        all(Place::Rest, &[Zone::CommercialLow]),
    ],
};

/// Low shops along a wide road, one block deep, in long blocks with room to park.
pub(super) const STRIP_MALL: Kind = Kind {
    era: Era::Village,
    depth: 88.0,
    length: 260.0,
    deepest: 112.0,
    gap: 70.0,
    uneven: 0.45,
    regular: true,
    lengthwise: true,
    straight_on: 0.2,
    way: Way::Straight,
    rounding: 20.0,
    heart: Heart::Collector,
    crescents: 0.0,
    closes: 0.0,
    around: STREET,
    main: &[RoadClass::Main, RoadClass::Street],
    street: STREET,
    park_from: 0.0,
    link: 260.0,
    links: 2,
    rules: &[all(Place::Rest, &[Zone::CommercialLow])],
};

/// Offices on long, easy curves under trees, with lawns left between them.
pub(super) const OFFICE_PARK: Kind = Kind {
    era: Era::Town,
    depth: 112.0,
    length: 190.0,
    deepest: 126.0,
    gap: 64.0,
    uneven: 0.4,
    regular: false,
    lengthwise: false,
    straight_on: -0.4,
    way: Way::Smooth,
    rounding: 64.0,
    heart: Heart::Collector,
    crescents: 9.0,
    closes: 0.0,
    around: &[RoadClass::TreeLined],
    main: &[RoadClass::Main],
    street: TREES,
    park_from: 3.0,
    link: 260.0,
    links: 2,
    rules: &[all(Place::Rest, &[Zone::Office])],
};
