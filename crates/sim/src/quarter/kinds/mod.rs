//! What each kind of quarter is like, as data (ADR 0108). Another kind is another entry in `kind`, and
//! another number in `QuarterKind`.

mod mixed;
mod single;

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
    CottageLanes = 3,
    WindingSuburb = 4,
    TownhouseRows = 5,
    ApartmentQuarter = 6,
    ShoppingCenter = 7,
    StripMall = 8,
    OfficePark = 9,
    MainStreet = 10,
    Downtown = 11,
    Waterfront = 12,
    TransitVillage = 13,
    Workshop = 14,
}

impl QuarterKind {
    pub const ALL: [QuarterKind; 15] = [
        Self::OldTown,
        Self::Neighborhood,
        Self::IndustrialPark,
        Self::CottageLanes,
        Self::WindingSuburb,
        Self::TownhouseRows,
        Self::ApartmentQuarter,
        Self::ShoppingCenter,
        Self::StripMall,
        Self::OfficePark,
        Self::MainStreet,
        Self::Downtown,
        Self::Waterfront,
        Self::TransitVillage,
        Self::Workshop,
    ];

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
    /// The same, past a bus stop if there is one, which is then its heart.
    Stop,
    /// The middle of its shore. Without a river or the sea beside it there is no such quarter.
    Shore,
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
    /// Within this many metres of a river or the sea.
    Shore(f32),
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
    /// Whether its streets run the long way of the ground they divide, beside its main street.
    pub lengthwise: bool,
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

/// A rule for all such sides.
const fn all(place: Place, zones: &'static [Zone]) -> Rule {
    some(place, 100, zones)
}

const fn some(place: Place, share: u32, zones: &'static [Zone]) -> Rule {
    Rule {
        place,
        share,
        zones,
    }
}

impl QuarterKind {
    pub(super) fn table(self) -> &'static Kind {
        match self {
            Self::OldTown => &mixed::OLD_TOWN,
            Self::Neighborhood => &mixed::NEIGHBORHOOD,
            Self::MainStreet => &mixed::MAIN_STREET,
            Self::Downtown => &mixed::DOWNTOWN,
            Self::Waterfront => &mixed::WATERFRONT,
            Self::TransitVillage => &mixed::TRANSIT_VILLAGE,
            Self::Workshop => &mixed::WORKSHOP,
            Self::CottageLanes => &single::COTTAGE_LANES,
            Self::WindingSuburb => &single::WINDING_SUBURB,
            Self::TownhouseRows => &single::TOWNHOUSE_ROWS,
            Self::ApartmentQuarter => &single::APARTMENT_QUARTER,
            Self::ShoppingCenter => &single::SHOPPING_CENTER,
            Self::StripMall => &single::STRIP_MALL,
            Self::OfficePark => &single::OFFICE_PARK,
            Self::IndustrialPark => &single::INDUSTRIAL_PARK,
        }
    }
}
