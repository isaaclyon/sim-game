//! What lies where across a road (ADR 0089): each lane's tracks from the kerb inward, where riders
//! and walkers keep to, and how wide it all is. Worked out from a preset's class or a design's
//! strips, never saved. Driving, land and the page's roads all go by this.

use super::design::{Layout, Strip, StripKind};
use super::{MAX_TRACKS, RoadClass};

/// Up to this much room between the pavements, decimetres, a road takes a street's ground.
const NARROW_DM: u32 = 80;
/// From a road's middle to the outer edge of its pavement, centimetres: a street's, and that of
/// any wider road.
const NARROW_KERB: i16 = 600;
const WIDE_KERB: i16 = 800;
/// How far riders without a lane of their own keep from the edge of the outermost lane.
const RIDER_ROOM: i16 = 50;

fn metres(cm: i16) -> f32 {
    f32::from(cm) / 100.0
}

/// One track. The middle of it is `at` centimetres right of the road's middle, travelling its way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    at: i16,
    /// `Car`, or `Bus` for buses and fire trucks only.
    pub kind: StripKind,
    /// Tracks with a divider between them are in groups of their own, 0 at the kerb.
    pub group: u8,
}

/// What goes one way along a road: one of its two lanes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Side {
    /// The first `count` are tracks; the rest repeat the last of them.
    places: [Place; MAX_TRACKS],
    count: u8,
    /// Where riders keep to, like `Place::at`.
    rider: i16,
    pub bike_lane: bool,
}

impl Side {
    /// `tracks` lie at these places, all of one group, the first for `kerb`. Without any, `closed`
    /// is where junctions take the lane to be.
    const fn preset(tracks: &[i16], closed: i16, kerb: StripKind, rider: i16) -> Self {
        let mut places = [Place {
            at: closed,
            kind: kerb,
            group: 0,
        }; MAX_TRACKS];
        let mut k = 0;
        while k < MAX_TRACKS && !tracks.is_empty() {
            let last = if k < tracks.len() {
                k
            } else {
                tracks.len() - 1
            };
            places[k].at = tracks[last];
            if k > 0 {
                places[k].kind = StripKind::Car;
            }
            k += 1;
        }
        Self {
            places,
            count: tracks.len() as u8,
            rider,
            bike_lane: false,
        }
    }

    /// Its tracks from the kerb inward; none where cars may not go.
    pub fn tracks(&self) -> &[Place] {
        &self.places[..self.count as usize]
    }

    /// Metres right of the road's middle, travelling this way, that a track lies.
    pub fn track_m(&self, index: u8) -> f32 {
        metres(self.places[index as usize].at)
    }

    pub fn rider_m(&self) -> f32 {
        metres(self.rider)
    }
}

/// A design's before its strips are laid out: with no tracks, the place left over is the middle.
impl Default for Side {
    fn default() -> Self {
        Self::preset(&[], 0, StripKind::Car, 0)
    }
}

/// A road from pavement to pavement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Section {
    /// From the middle to the edge of the asphalt, and to the outer edge of the pavement, cm.
    half: i16,
    kerb: i16,
    /// Along the road or its layout, then back.
    pub(super) sides: [Side; 2],
}

/// Stands for a design nobody has looked up yet.
impl Default for Section {
    fn default() -> Self {
        Self::new(0, NARROW_KERB, Default::default())
    }
}

impl Section {
    const fn new(half: i16, kerb: i16, sides: [Side; 2]) -> Self {
        Self { half, kerb, sides }
    }

    /// Edges of the asphalt and of the pavement, centimetres from the middle.
    pub fn edges_cm(&self) -> [i16; 2] {
        [self.half, self.kerb]
    }

    pub fn half_m(&self) -> f32 {
        metres(self.half)
    }

    pub fn kerb_m(&self) -> f32 {
        metres(self.kerb)
    }

    /// Whether cars go only one way, if at all.
    pub fn is_one_way(&self) -> bool {
        self.sides.iter().any(|s| s.count == 0)
    }

    /// Whether it takes more ground than a street.
    pub fn is_wide(&self) -> bool {
        self.kerb > NARROW_KERB
    }

    /// Where walkers keep to: the middle of the pavement, which fills what the lanes leave.
    pub fn walker_m(&self) -> f32 {
        (self.half_m() + self.kerb_m()) / 2.0
    }
}

const CAR: StripKind = StripKind::Car;
/// The presets' sides. A lane closed to cars meets a junction where a street's would.
const LANE: Side = Side::preset(&[200], 200, CAR, 345);
const PAIR: Side = Side::preset(&[200, -200], 200, CAR, 345);
const CLOSED: Side = Side::preset(&[], 200, CAR, 345);
const WALKED: Side = Side::preset(&[], 200, CAR, 100);
const MAIN_SIDE: Side = Side::preset(&[450, 150], 200, CAR, 550);
const BUS_SIDE: Side = Side::preset(&[450, 150], 200, StripKind::Bus, 550);
const BIKE_SIDE: Side = Side {
    bike_lane: true,
    // The lanes for cars are narrower (ADR 0070).
    ..Side::preset(&[140], 200, CAR, 345)
};

static STREET: Section = Section::new(400, NARROW_KERB, [LANE; 2]);
static BIKE_LANES: Section = Section::new(400, NARROW_KERB, [BIKE_SIDE; 2]);
static ONE_WAY: Section = Section::new(400, NARROW_KERB, [PAIR, CLOSED]);
static ONE_WAY_BACK: Section = Section::new(400, NARROW_KERB, [CLOSED, PAIR]);
static PEDESTRIAN: Section = Section::new(400, NARROW_KERB, [WALKED; 2]);
static MAIN: Section = Section::new(600, WIDE_KERB, [MAIN_SIDE; 2]);
static BUS_LANES: Section = Section::new(600, WIDE_KERB, [BUS_SIDE; 2]);

impl RoadClass {
    /// What lies where across it. A design that runs against its layout has its sides the
    /// other way round: ask `side` for those.
    pub fn section(&self) -> &Section {
        match self {
            Self::Street | Self::Alley | Self::TreeLined => &STREET,
            Self::BikeLanes => &BIKE_LANES,
            Self::OneWay => &ONE_WAY,
            Self::OneWayBack => &ONE_WAY_BACK,
            Self::Pedestrian => &PEDESTRIAN,
            Self::Main => &MAIN,
            Self::BusLanes => &BUS_LANES,
            Self::Custom(d) => d.section(),
        }
    }

    /// What goes along a road's lane `2k`, or `2k + 1` if `back`.
    pub fn side(&self, back: bool) -> &Side {
        let turned = matches!(self, Self::Custom(d) if d.reversed);
        &self.section().sides[usize::from(back != turned)]
    }
}

impl Layout {
    pub(super) fn width_dm(&self) -> u32 {
        self.strips.iter().map(|s| u32::from(s.width)).sum()
    }

    /// Each strip and where its left edge lies, decimetres right of the road's middle. Of a layout
    /// that `check` passes.
    pub fn lying(&self) -> Vec<(Strip, i16)> {
        let mut right = -(self.width_dm() as i16 / 2);
        let lie = |&s: &Strip| {
            let left = right;
            right += i16::from(s.width);
            (s, left)
        };
        self.strips.iter().map(lie).collect()
    }

    /// Metres of pavement on each side; below zero if the lanes are wider than any road.
    pub(crate) fn pavement_m(&self) -> f32 {
        let (half, kerb) = self.widths();
        metres(kerb - half)
    }

    /// `Section::half` and `kerb`.
    fn widths(&self) -> (i16, i16) {
        let width = self.width_dm();
        let kerb = if width > NARROW_DM {
            WIDE_KERB
        } else {
            NARROW_KERB
        };
        let half = i16::try_from(width * 5).unwrap_or(i16::MAX);
        (half, kerb)
    }

    /// Of a layout that `check` passes.
    pub(super) fn section(&self) -> Section {
        let (half, kerb) = self.widths();
        Section::new(half, kerb, [self.side(false), self.side(true)])
    }

    fn side(&self, back: bool) -> Side {
        let mut side = Side::default();
        let mut strips = self.lying();
        // From this way's kerb inward, with offsets to its right.
        if back {
            for (s, left) in &mut strips {
                *left = -*left - i16::from(s.width);
            }
        } else {
            strips.reverse();
        }
        let (mut group, mut parted, mut edge) = (0, false, None);
        for (s, left) in strips {
            let width = i16::from(s.width);
            if s.kind.divides() {
                parted = side.count > 0;
                continue;
            }
            edge = edge.or(Some(left + width));
            let at = 10 * left + 5 * width;
            if s.back != back {
                continue;
            }
            if s.kind == StripKind::Bike {
                side.bike_lane = true;
                side.rider = at;
                continue;
            }
            group += u8::from(parted);
            parted = false;
            side.places[side.count as usize..].fill(Place {
                at,
                kind: s.kind,
                group,
            });
            side.count += 1;
        }
        if !side.bike_lane {
            side.rider = 10 * edge.unwrap_or(0) - RIDER_ROOM;
        }
        side
    }
}
