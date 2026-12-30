//! What each kind of quarter is like, as data (ADR 0108). Another kind is another entry in `kind`, and
//! another number in `QuarterKind`.

use crate::era::Era;
use crate::road::RoadClass;
use crate::zone::Zone;

/// The kinds a player can lay out. The discriminant is what commands and the page carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum QuarterKind {
    OldTown = 0,
    Neighborhood = 1,
    IndustrialPark = 2,
}

impl QuarterKind {
    pub const ALL: [QuarterKind; 3] = [Self::OldTown, Self::Neighborhood, Self::IndustrialPark];

    pub fn from_u8(v: u8) -> Option<Self> {
        Self::ALL.get(v as usize).copied()
    }

    /// The era that unlocks it.
    pub fn era(self) -> Era {
        self.table().era
    }
}

/// How a street runs from one side of the ground it divides to the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Way {
    Straight,
    /// In one slight bend, up to this share of its length to a side.
    Bent(f32),
    /// Leaving and arriving square to the streets it joins, curving between.
    Smooth,
}

/// What the quarter is built around.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Heart {
    /// Nothing: its middle is like the rest.
    None,
    /// An open square, about this long and wide, with streets leaving from its corners.
    Square(f32, f32),
    /// A street running the length of it, from which the others branch.
    Collector,
}

/// Which street sides a zoning rule is for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Place {
    /// Facing the square.
    Square,
    /// Within this many metres of the heart, whatever they face.
    Corner(f32),
    /// Facing one of its main streets within this many metres of the heart.
    Main(f32),
    /// Within this share of the way from the heart to the edge.
    Within(f32),
    Rest,
}

/// The first rule that fits a street side, and whose share of such sides takes it, zones it: with the
/// first of `zones` the era has.
pub(super) struct Rule {
    pub place: Place,
    /// Percent.
    pub share: u32,
    pub zones: &'static [Zone],
}

pub(super) struct Kind {
    pub era: Era,
    /// A block between the middles of its streets, metres: usual depth and length, and the deepest it
    /// may be. Nothing deeper than twice `LOT_REACH` can be reached from its edges.
    pub depth: f32,
    pub length: f32,
    pub deepest: f32,
    /// The least between two junctions, metres.
    pub gap: f32,
    /// 0 = every block alike, 1 = no two.
    pub uneven: f32,
    /// Whether all its streets run along or across one line, rather than each as its ground lies.
    pub regular: bool,
    /// What a street gains by going straight on over another. Below 0 it keeps to T-junctions.
    pub straight_on: f32,
    pub way: Way,
    /// How far from a corner of the street round it that one starts to turn, metres.
    pub rounding: f32,
    pub heart: Heart,
    /// Hectares to every crescent and to every cul-de-sac; 0 for none.
    pub crescents: f32,
    pub closes: f32,
    /// The first class the era has of each: the street round it, its main streets and the rest.
    pub around: &'static [RoadClass],
    pub main: &'static [RoadClass],
    pub street: &'static [RoadClass],
    /// Hectares from which on one block is left open for a park; 0 for never.
    pub park_from: f32,
    /// How far off a road is still worth a link of its own, metres, and how many links it wants.
    pub link: f32,
    pub links: usize,
    pub rules: &'static [Rule],
}

const OLD_TOWN: Kind = Kind {
    era: Era::Village,
    depth: 58.0,
    length: 92.0,
    deepest: 80.0,
    gap: 27.0,
    uneven: 1.0,
    regular: false,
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
        Rule {
            place: Place::Square,
            share: 100,
            zones: &[Zone::Mixed, Zone::CommercialLow],
        },
        Rule {
            place: Place::Main(105.0),
            share: 60,
            zones: &[Zone::Mixed, Zone::CommercialLow],
        },
        Rule {
            place: Place::Within(0.6),
            share: 80,
            zones: &[Zone::Townhouse, Zone::ResidentialLow],
        },
        Rule {
            place: Place::Rest,
            share: 20,
            zones: &[Zone::Townhouse, Zone::ResidentialLow],
        },
        Rule {
            place: Place::Rest,
            share: 100,
            zones: &[Zone::ResidentialLow],
        },
    ],
};

const NEIGHBORHOOD: Kind = Kind {
    era: Era::Village,
    depth: 72.0,
    length: 165.0,
    deepest: 96.0,
    gap: 42.0,
    uneven: 0.45,
    regular: false,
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
        Rule {
            place: Place::Corner(46.0),
            share: 100,
            zones: &[Zone::CommercialLow],
        },
        Rule {
            place: Place::Main(f32::MAX),
            share: 40,
            zones: &[Zone::Townhouse, Zone::ResidentialLow],
        },
        Rule {
            place: Place::Rest,
            share: 100,
            zones: &[Zone::ResidentialLow],
        },
    ],
};

const INDUSTRIAL_PARK: Kind = Kind {
    era: Era::Village,
    depth: 116.0,
    length: 240.0,
    deepest: 126.0,
    gap: 60.0,
    uneven: 0.0,
    regular: true,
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
    rules: &[Rule {
        place: Place::Rest,
        share: 100,
        zones: &[Zone::IndustrialLow],
    }],
};

impl QuarterKind {
    pub(super) fn table(self) -> &'static Kind {
        match self {
            Self::OldTown => &OLD_TOWN,
            Self::Neighborhood => &NEIGHBORHOOD,
            Self::IndustrialPark => &INDUSTRIAL_PARK,
        }
    }
}
