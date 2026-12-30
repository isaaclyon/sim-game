//! What lies where across a road (ADR 0089): each lane's tracks from the kerb inward, where riders
//! and walkers keep to, and how wide it all is. Worked out from a preset's class or a design's
//! strips, never saved. Driving, land and the page's roads all go by this.

use super::design::{ANY_TURN, Layout, Strip, StripKind, TURN_LEFT, TURN_ON, TURN_RIGHT};
use super::{MAX_TRACKS, RoadClass};

/// Up to this much room between the pavements, decimetres, a road takes a street's ground, and
/// up to this much a main road's.
const NARROW_DM: u32 = 80;
const USUAL_DM: u32 = 120;
/// From a road's middle to the outer edge of its pavement, centimetres: a street's, and that of
/// any wider road.
const NARROW_KERB: i16 = 600;
pub(super) const WIDE_KERB: i16 = 800;
/// The farthest any road reaches from its middle, centimetres.
pub(super) const MOST_KERB: i16 = 1500;
/// A pavement beside lanes wider than a main road's, without a width of its own, centimetres.
const PAVEMENT: i16 = 200;
/// How far riders without a lane of their own keep from the edge of the outermost lane.
const RIDER_ROOM: i16 = 50;
/// And on a road with a bike lane inside it for one way, the riders going the other way.
const RIDER_ROOM_INSIDE: i16 = 25;
/// How far people keep from the edges of a sidewalk given its own width: half the usual one.
const WALKER_ROOM: i16 = 100;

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
    /// The first `count` are tracks, then come its turn lanes; the rest repeat the last of them.
    places: [Place; MAX_TRACKS],
    count: u8,
    /// Which of `places` is the turn lane on the left and on the right, 0 for none (ADR 0095).
    bays: [u8; 2],
    /// Per track, the turns cars make from there as `TURN_*` bits.
    turns: [u8; MAX_TRACKS],
    /// Cars go by `turns`: a divider parts the tracks, or the player drew their arrows. Elsewhere
    /// those are only where cars turn from first.
    sorted: bool,
    /// Where riders keep to, like `Place::at`.
    rider: i16,
    pub bike_lane: bool,
    /// Whether tracks lie outside the bike lane.
    pub bike_inside: bool,
    /// Where riders wait at a corner: beside the outermost lane, wherever their own is.
    corner: i16,
    /// Middle of the sidewalk, and how far to each side of it people walk.
    walk: i16,
    spread: i16,
    /// Outer edge of the sidewalk.
    edge: i16,
    /// Edges of the platform beside its innermost track, for buses, the inner first; both 0
    /// without one (ADR 0094).
    platform: [i16; 2],
    /// Whether this side has kerb parking, and its centre offset in cm right of road middle (ADR 0097).
    pub parking: bool,
    parking_at: i16,
}

impl Side {
    /// `tracks` lie at these places, all of one group, the first for `kerb`. Without any, `closed`
    /// is where junctions take the lane to be.
    const fn preset(tracks: &[i16], closed: i16, kerb: StripKind, rider: i16, walk: i16) -> Self {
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
            bays: [0; 2],
            turns: [ANY_TURN; MAX_TRACKS],
            sorted: false,
            rider,
            bike_lane: false,
            bike_inside: false,
            corner: rider,
            walk,
            spread: 0,
            edge: walk + WALKER_ROOM,
            platform: [0; 2],
            parking: false,
            parking_at: 0,
        }
    }

    /// Its tracks from the kerb inward; none where cars may not go.
    pub fn tracks(&self) -> &[Place] {
        &self.places[..self.count as usize]
    }

    /// The numbers after its tracks' of the turn lanes on its left and right, near junctions that
    /// have room for them (ADR 0095).
    pub fn bays(&self) -> [Option<u8>; 2] {
        self.bays.map(|k| (k > 0).then_some(k))
    }

    /// Its tracks and turn lanes, at least one.
    pub(crate) fn queues(&self) -> u8 {
        let bays = self.bays().iter().flatten().count() as u8;
        (self.count + bays).max(1)
    }

    /// Whether each track is for some turns only.
    pub(crate) fn is_sorted(&self) -> bool {
        self.sorted
    }

    /// The turns of a track as `TURN_*` bits.
    pub(crate) fn turns(&self, index: u8) -> u8 {
        self.turns[index as usize]
    }

    /// The group of a track; a turn lane has its neighbour's.
    pub(crate) fn group(&self, index: u8) -> u8 {
        self.places[index as usize].group
    }

    /// Whether its kerb group is one lane for cars, parted from the rest: a side lane (ADR 0093).
    pub fn has_side_lane(&self) -> bool {
        let lone = |t: &[Place]| t[0].kind == StripKind::Car && t[1].group > 0;
        self.count > 1 && lone(self.tracks())
    }

    /// How many groups dividers part its tracks into; none where cars may not go.
    pub fn groups(&self) -> u8 {
        self.tracks().last().map_or(0, |t| t.group + 1)
    }

    /// Metres right of the road's middle, travelling this way, that a track lies.
    pub fn track_m(&self, index: u8) -> f32 {
        metres(self.places[index as usize].at)
    }

    /// The inner and outer edge of the platform where people wait for buses on its innermost
    /// track, if it has one.
    pub fn platform(&self) -> Option<[f32; 2]> {
        (self.platform != [0; 2]).then(|| self.platform.map(metres))
    }

    pub fn rider_m(&self) -> f32 {
        metres(self.rider)
    }

    pub fn corner_m(&self) -> f32 {
        metres(self.corner)
    }

    /// Where on the sidewalk someone walks. `who` is any number that stays with them: it spreads
    /// people over a wide one.
    pub fn walker_m(&self, who: u32) -> f32 {
        let over = (who % 7) as f32 / 3.0 - 1.0;
        metres(self.walk) + over * metres(self.spread)
    }

    /// How wide its sidewalk is.
    pub fn sidewalk_m(&self) -> f32 {
        metres(2 * (self.spread + WALKER_ROOM))
    }

    /// From the road's middle to the outer edge of this side's pavement, centimetres.
    pub fn edge_cm(&self) -> i16 {
        self.edge
    }

    /// Metres right of the road's middle where kerb-parked cars stand, if this side has parking.
    pub fn parking_m(&self) -> Option<f32> {
        self.parking.then(|| metres(self.parking_at))
    }
}

/// A design's before its strips are laid out: with no tracks, the place left over is the middle.
impl Default for Side {
    fn default() -> Self {
        Self::preset(&[], 0, StripKind::Car, 0, 500)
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

    pub fn half_cm(&self) -> i16 {
        self.half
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
}

const CAR: StripKind = StripKind::Car;
/// The presets' sides. A lane closed to cars meets a junction where a street's would.
const ALLEY_LANE: Side = Side::preset(&[200], 200, CAR, 345, 500);
const LANE: Side = Side {
    parking: true,
    parking_at: 310,
    ..ALLEY_LANE
};
const PAIR: Side = Side::preset(&[200, -200], 200, CAR, 345, 500);
const CLOSED: Side = Side::preset(&[], 200, CAR, 345, 500);
const WALKED: Side = Side::preset(&[], 200, CAR, 100, 500);
const MAIN_SIDE: Side = Side::preset(&[450, 150], 200, CAR, 550, 700);
const BUS_SIDE: Side = Side::preset(&[450, 150], 200, StripKind::Bus, 550, 700);
const BIKE_SIDE: Side = Side {
    bike_lane: true,
    // The lanes for cars are narrower (ADR 0070).
    ..Side::preset(&[140], 200, CAR, 345, 500)
};

static STREET: Section = Section::new(400, NARROW_KERB, [LANE; 2]);
static ALLEY: Section = Section::new(400, NARROW_KERB, [ALLEY_LANE; 2]);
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
            Self::Street | Self::TreeLined => &STREET,
            Self::Alley => &ALLEY,
            Self::BikeLanes => &BIKE_LANES,
            Self::OneWay => &ONE_WAY,
            Self::OneWayBack => &ONE_WAY_BACK,
            Self::Pedestrian => &PEDESTRIAN,
            Self::Main | Self::Outside => &MAIN,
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

impl Side {
    /// Which turns each track is for: `drawn` by the player, or by where it lies.
    fn sort_turns(&mut self, drawn: [u8; MAX_TRACKS]) {
        self.sorted = self.groups() > 1 || drawn != [0; MAX_TRACKS];
        let car = |p: &Place| p.kind == StripKind::Car;
        let (Some(first), Some(last)) = (
            self.tracks().iter().position(car),
            self.tracks().iter().rposition(car),
        ) else {
            return;
        };
        let parted = self.groups() > 1;
        for k in 0..self.count as usize {
            let beside =
                |end: usize| k == end || parted && self.places[k].group == self.places[end].group;
            self.turns[k] = match (car(&self.places[k]), drawn[k]) {
                (false, _) => ANY_TURN,
                (true, 0) => {
                    TURN_ON
                        | if beside(last) { TURN_LEFT } else { 0 }
                        | if beside(first) { TURN_RIGHT } else { 0 }
                }
                (true, drawn) => drawn,
            };
        }
    }
}

impl Layout {
    /// Adds the turn lanes one way, each in the middle of the strip that gives way to it.
    fn lay_bays(&self, side: &mut Side, back: bool) {
        let inner = side.groups().saturating_sub(1);
        let mut next = side.count;
        for (hand, strip) in self.bay_strips(back).into_iter().enumerate() {
            let Some(i) = strip else { continue };
            let (s, left) = self.lying()[i];
            let at = 10 * left + 5 * i16::from(s.width);
            side.places[next as usize..].fill(Place {
                at: if back { -at } else { at },
                kind: StripKind::Car,
                group: inner,
            });
            side.turns[next as usize] = [TURN_LEFT, TURN_RIGHT][hand];
            side.bays[hand] = next;
            next += 1;
        }
    }

    pub(super) fn width_dm(&self) -> u32 {
        let lanes = self.strips.iter().filter(|s| s.kind != StripKind::Sidewalk);
        lanes.map(|s| u32::from(s.width)).sum()
    }

    /// The sidewalk on the right, or on the left if `back`, if it has a width of its own.
    fn sidewalk(&self, back: bool) -> Option<i16> {
        let strip = if back {
            self.strips.first()
        } else {
            self.strips.last()
        };
        strip
            .filter(|s| s.kind == StripKind::Sidewalk)
            .map(|s| 10 * i16::from(s.width))
    }

    /// Each strip and where its left edge lies, decimetres right of the road's middle. Of a layout
    /// that `check` passes.
    pub fn lying(&self) -> Vec<(Strip, i16)> {
        let mut right = -(self.width_dm() as i16 / 2) - self.sidewalk(true).unwrap_or(0) / 10;
        let lie = |&s: &Strip| {
            let left = right;
            right += i16::from(s.width);
            (s, left)
        };
        self.strips.iter().map(lie).collect()
    }

    /// Metres of pavement where no sidewalk has a width of its own.
    pub(crate) fn pavement_m(&self) -> f32 {
        let (half, kerb) = self.widths();
        metres(kerb - half)
    }

    /// `Section::half` and `kerb`. The ground is as wide on both sides, and never less than a
    /// street's, whatever the sidewalks.
    fn widths(&self) -> (i16, i16) {
        let width = self.width_dm();
        let half = i16::try_from(width * 5).unwrap_or(i16::MAX);
        let kerb = match self.sidewalk(false).max(self.sidewalk(true)) {
            Some(walk) => half.saturating_add(walk).max(NARROW_KERB),
            None if width > USUAL_DM => half.saturating_add(PAVEMENT),
            None if width > NARROW_DM => WIDE_KERB,
            None => NARROW_KERB,
        };
        (half, kerb)
    }

    /// Of a layout that `check` passes.
    pub(super) fn section(&self) -> Section {
        let (half, kerb) = self.widths();
        let mut sides = [self.side(false), self.side(true)];
        if sides.iter().any(|s| s.bike_inside) {
            // Older roads leave cars and riders less room, which their cities count on.
            for side in sides.iter_mut().filter(|s| !s.bike_lane) {
                side.rider += RIDER_ROOM - RIDER_ROOM_INSIDE;
                side.corner = side.rider;
            }
        }
        Section::new(half, kerb, sides)
    }

    fn side(&self, back: bool) -> Side {
        let mut side = Side::default();
        let (half, kerb) = self.widths();
        // Without a width of its own the pavement is walked along its middle.
        (side.walk, side.spread, side.edge) = match self.sidewalk(back) {
            Some(width) => (half + width / 2, width / 2 - WALKER_ROOM, half + width),
            None => ((half + kerb) / 2, 0, kerb),
        };
        let mut strips = self.lying();
        // From this way's kerb inward, with offsets to its right.
        if back {
            for (s, left) in &mut strips {
                *left = -*left - i16::from(s.width);
            }
        } else {
            strips.reverse();
        }
        let (mut group, mut parted, mut edge, mut crossed) = (0, false, None, false);
        let mut drawn = [0; MAX_TRACKS];
        for (s, left) in strips {
            let width = i16::from(s.width);
            if s.kind.divides() {
                parted = side.count > 0;
                // One of the other way's lies past the middle, where no lane of this way follows.
                if s.kind == StripKind::Platform && !crossed {
                    side.platform = [10 * left, 10 * (left + width)];
                }
                if s.kind == StripKind::Parking && !side.parking && 10 * left + 5 * width >= 0 {
                    side.parking = true;
                    side.parking_at = 10 * left + 5 * width;
                }
                continue;
            }
            edge = edge.or(Some(left + width));
            let at = 10 * left + 5 * width;
            crossed |= s.back != back;
            if s.back != back {
                continue;
            }
            if s.kind == StripKind::Bike {
                side.bike_lane = true;
                side.bike_inside = side.count > 0;
                side.rider = at;
                continue;
            }
            group += u8::from(parted);
            parted = false;
            drawn[side.count as usize] = s.turns;
            side.places[side.count as usize..].fill(Place {
                at,
                kind: s.kind,
                group,
            });
            side.count += 1;
        }
        let kerbside = 10 * edge.unwrap_or(0) - RIDER_ROOM;
        if !side.bike_lane {
            side.rider = kerbside;
        }
        side.corner = if side.bike_inside {
            kerbside
        } else {
            side.rider
        };
        side.sort_turns(drawn);
        self.lay_bays(&mut side, back);
        side
    }
}
