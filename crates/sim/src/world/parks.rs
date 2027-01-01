//! Roadside public spaces (ADR 0082). IDs persist through demolition, like schools.
use super::{Piece, World, fire::distances_from};
use crate::{
    check::{Check, ensure, lens},
    frontage::frontage,
    geometry::Point,
    pollution::{POLLUTION_CELL, Sources},
    power::{COAL_SETBACK, COAL_SNAP, Footprint},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum ParkKind {
    Pocket,
    Park,
    Plaza,
    Playground,
    /// Sand on the shore of the sea (ADR 0101).
    Beach,
}

impl ParkKind {
    pub const ALL: [Self; 5] = [
        Self::Pocket,
        Self::Park,
        Self::Plaza,
        Self::Playground,
        Self::Beach,
    ];
    pub fn from_u8(v: u8) -> Option<Self> {
        Self::ALL.get(v as usize).copied()
    }
    pub fn half(self) -> f32 {
        [7., 22., 14., 9., 16.][self as usize]
    }
    /// Build dollars, dollars per clock hour.
    pub fn price(self) -> (i64, i64) {
        [(400, 15), (3000, 95), (1800, 55), (850, 30), (1500, 50)][self as usize]
    }
    /// Relative to a shop: worker lunches, errands, adult leisure and children's outings.
    pub fn appeal(self) -> [f32; 4] {
        match self {
            Self::Pocket => [0.7, 0., 0.6, 0.6],
            Self::Park => [1.5, 0., 3., 2.5],
            Self::Plaza => [2.5, 0., 1.5, 0.8],
            Self::Playground => [0.2, 0., 0.4, 3.],
            Self::Beach => [0.6, 1.5, 14., 6.],
        }
    }
    pub fn hours(self) -> (u8, u8) {
        [(6, 22), (6, 22), (6, 24), (7, 20), (8, 20)][self as usize]
    }
    pub fn capacity(self) -> u32 {
        [12, 96, 64, 24, 120][self as usize]
    }
    /// Distance and maximum share of full land value.
    fn benefit(self) -> (f32, f32) {
        [
            (95., 0.04),
            (210., 0.08),
            (160., 0.06),
            (120., 0.05),
            (160., 0.05),
        ][self as usize]
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Parks {
    pub(super) active: Vec<bool>,
    pub building: Vec<u32>,
    pub kind: Vec<ParkKind>,
    centre: Vec<Point>,
    front: Vec<Point>,
    #[serde(skip)]
    pub version: u32,
    #[serde(skip)]
    walk: Walk,
    #[serde(skip)]
    boost: Vec<f32>,
}
#[derive(Default)]
struct Walk {
    key: Option<(u32, u32)>,
    road: Vec<Option<crate::road::RoadId>>,
    any: Vec<f32>,
    play: Vec<f32>,
}
const WALK: f32 = 320.;
/// A beach is reached over the grass from a road this far off, metres.
const BEACH_ROAD_M: f32 = 60.;
impl Parks {
    pub fn ids(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.kind.len()).filter(|&i| self.active[i])
    }
    pub fn footprint(&self, i: usize) -> Footprint {
        Footprint {
            centre: self.centre[i],
            front: self.front[i],
            half: self.kind[i].half(),
        }
    }
    pub(super) fn validate(&self, buildings: &crate::building::Buildings) -> Check {
        lens(
            &[
                self.building.len(),
                self.centre.len(),
                self.front.len(),
                self.active.len(),
            ],
            self.kind.len(),
            "park fields",
        )?;
        ensure(
            self.building.iter().copied().eq(buildings
                .zone
                .iter()
                .enumerate()
                .filter(|(_, z)| **z == crate::Zone::PublicSpace)
                .map(|(i, _)| i as u32))
                && self.building.iter().enumerate().all(|(i, &b)| {
                    buildings.lot.get(b as usize) == Some(&crate::building::NO_LOT)
                        && buildings.active.get(b as usize) == Some(&self.active[i])
                }),
            "park buildings",
        )?;
        ensure(
            self.centre
                .iter()
                .all(|&(x, y)| x.is_finite() && y.is_finite())
                && self
                    .front
                    .iter()
                    .all(|&(x, y)| (x.hypot(y) - 1.).abs() < 0.001),
            "park site",
        )
    }
    pub(super) fn hash_into(&self, mix: &mut impl FnMut(u64)) {
        for i in 0..self.kind.len() {
            mix(self.building[i] as u64);
            mix(self.kind[i] as u64);
            mix(self.active[i] as u64);
            for (x, y) in [self.centre[i], self.front[i]] {
                mix(x.to_bits() as u64);
                mix(y.to_bits() as u64);
            }
        }
    }
    pub(super) fn upkeep(&self) -> i64 {
        self.ids().map(|i| self.kind[i].price().1).sum()
    }
    fn at(&self, x: f32, y: f32) -> Option<usize> {
        self.ids().find(|&i| self.footprint(i).contains((x, y), 0.))
    }
}

impl World {
    pub fn park_kind(&self, b: u32) -> Option<ParkKind> {
        let i = self.parks.building.binary_search(&b).ok()?;
        self.parks.active[i].then_some(self.parks.kind[i])
    }
    /// People at building `b` who are not on their way anywhere.
    pub fn visitors(&self, b: u32) -> u32 {
        let c = &self.citizens;
        (0..c.active.len())
            .filter(|&i| c.active[i] && c.location[i] == b && c.destination[i].is_none())
            .count() as u32
    }
    /// `[building, citizen, figure, child]` per person at a public space, in citizen ID order:
    /// the figure is the agent they are drawn as when they walk, child is 1 for a child.
    pub fn write_visitors(&self, out: &mut Vec<u32>) {
        out.clear();
        if self.parks.ids().next().is_none() {
            return;
        }
        let c = &self.citizens;
        for i in 0..c.active.len() {
            let at = c.location[i];
            if c.active[i] && c.destination[i].is_none() && self.park_kind(at).is_some() {
                let id = i as u32;
                out.extend([at, id, c.agent[i].unwrap_or(id), u32::from(c.child[i])]);
            }
        }
    }
    pub(super) fn park_access(&self, b: u32) -> Option<(crate::road::RoadId, Point)> {
        let i = self.parks.building.binary_search(&b).ok()?;
        if !self.parks.active[i] {
            return None;
        }
        let road = self.parks.walk.road.get(i).copied()??;
        if !self.roads.is_road_active(road) {
            return None;
        }
        Some((road, self.building_front(b)))
    }
    /// Whether `day` is one for the beach, by the map's warmth and the season (ADR 0102, 0115).
    pub fn warm_day(&self, day: u32) -> bool {
        self.land.climate().warm_day(self.cfg.seed, day)
    }
    /// The same for the day it is.
    pub fn warm_today(&self) -> bool {
        self.warm_day(crate::clock::clock_at(self.totals.tick, self.cfg.dt).day)
    }
    /// A beach lies along the shore nearest the cursor, as near the water as its corners allow.
    fn beach_site(&self, p: Point) -> Option<Footprint> {
        let half = ParkKind::Beach.half();
        let (on, front) = self.land.seashore(p, COAL_SNAP, half)?;
        let at = |back: f32| Footprint {
            centre: (
                on.0 + front.0 * (half + back),
                on.1 + front.1 * (half + back),
            ),
            front,
            half,
        };
        let dry = (0..=7)
            .map(|k| at(k as f32 * 2.))
            .find(|at| !self.land.wets(&at.ring()));
        Some(dry.unwrap_or(at(0.)))
    }
    fn park_way(&self, i: usize) -> Option<(crate::road::RoadId, u32)> {
        let at = self.parks.footprint(i);
        match self.parks.kind[i] {
            ParkKind::Beach => self.access_within(at, BEACH_ROAD_M),
            _ => self.roadside_access(at),
        }
    }
    pub(super) fn park_site(&self, kind: ParkKind, x: f32, y: f32) -> Option<Footprint> {
        if kind == ParkKind::Beach {
            return self.beach_site((x, y));
        }
        let f = frontage(&self.roads, (x, y), COAL_SNAP)?;
        let half = kind.half();
        Some(Footprint {
            centre: f.out(f.kerb + COAL_SETBACK + half),
            front: f.front,
            half,
        })
    }
    fn park_refusal(&self, at: Footprint, kind: ParkKind) -> u8 {
        let beach = kind == ParkKind::Beach;
        if beach && self.access_within(at, BEACH_ROAD_M).is_none() {
            return 1;
        }
        if self.spot_fits(at, !beach) {
            return if self.can_afford(kind.price().0) {
                0
            } else {
                5
            };
        }
        let ring = at.ring();
        if ring.iter().any(|&p| self.land.off_map(p)) {
            2
        } else if self.land.blocked_ring(&ring) {
            3
        } else if !self.spot_free(at) {
            6
        } else {
            4
        }
    }
    pub(super) fn place_park(&mut self, kind: ParkKind, x: f32, y: f32) -> bool {
        let Some(at) = self.park_site(kind, x, y) else {
            return false;
        };
        if self.park_refusal(at, kind) != 0 {
            return false;
        }
        let piece = Piece::Park(kind);
        let people = self.who_asked(piece, at);
        self.treasury.balance -= kind.price().0;
        self.add_park(kind, at);
        let building = self.parks.building[self.parks.building.len() - 1];
        self.answer_requests(piece, building, people);
        true
    }
    pub(super) fn add_park(&mut self, kind: ParkKind, at: Footprint) {
        self.claim_land(at);
        let p = &mut self.parks;
        let r = at.ring();
        p.building.push(self.buildings.add_service(
            crate::Zone::PublicSpace,
            0.2,
            &[r[2], r[3], r[0], r[1]],
            self.era,
        ));
        p.active.push(true);
        p.kind.push(kind);
        p.centre.push(at.centre);
        p.front.push(at.front);
        p.version = p.version.wrapping_add(1);
        self.refresh_upkeep();
    }
    pub(super) fn remove_park(&mut self, i: usize) {
        self.buildings.remove_service(self.parks.building[i]);
        self.parks.active[i] = false;
        self.parks.version = self.parks.version.wrapping_add(1);
        self.refresh_upkeep();
    }
    pub(super) fn bulldoze_park(&mut self, x: f32, y: f32) -> bool {
        let Some(i) = self.parks.at(x, y) else {
            return false;
        };
        self.remove_park(i);
        true
    }
    pub(super) fn write_park_bulldoze(&self, x: f32, y: f32, out: &mut Vec<f32>) -> bool {
        let Some(i) = self.parks.at(x, y) else {
            return false;
        };
        outline(self.parks.footprint(i), out);
        true
    }
    /// Reason code followed by a closed footprint, if any.
    pub fn write_park_preview(&self, kind: ParkKind, x: f32, y: f32, out: &mut Vec<f32>) {
        out.clear();
        let Some(at) = self.park_site(kind, x, y) else {
            out.push(if kind == ParkKind::Beach { 7. } else { 1. });
            return;
        };
        out.push(self.park_refusal(at, kind) as f32);
        outline(at, out);
    }
    pub fn write_parks(&self, out: &mut Vec<f32>) {
        out.clear();
        for i in self.parks.ids() {
            let at = self.parks.footprint(i);
            out.extend([
                self.parks.kind[i] as u8 as f32,
                at.centre.0,
                at.centre.1,
                at.half,
                at.front.0,
                at.front.1,
            ]);
        }
    }

    /// The strongest nearby amenity wins; overlapping parks never compound rents or quiet.
    pub(super) fn park_boost(&self, src: &mut Sources) {
        for (i, &b) in self.parks.boost.iter().enumerate() {
            src.boost[i] += b;
            src.noise[i] *= 1. - b * 2.;
        }
    }

    pub(super) fn park_nearby(&self, cells: &[usize]) -> bool {
        cells
            .iter()
            .any(|&c| self.parks.boost.get(c).is_some_and(|&v| v >= 0.005))
    }

    /// Per pollution cell, only rebuilt on edits to the parks themselves.
    fn park_benefits(&self) -> Vec<f32> {
        if self.parks.ids().next().is_none() {
            return vec![];
        }
        let p = &self.pollution;
        let mut best = vec![0f32; p.len()];
        for i in self.parks.ids() {
            let (x, y) = self.parks.centre[i];
            let (radius, peak) = self.parks.kind[i].benefit();
            let range = |a: f32, n: u32| {
                ((a - radius) / POLLUTION_CELL) as u32
                    ..(((a + radius) / POLLUTION_CELL).ceil() as u32).min(n)
            };
            for row in range(y - p.y0, p.rows) {
                for col in range(x - p.x0, p.cols) {
                    let dx = p.x0 + (col as f32 + 0.5) * POLLUTION_CELL - x;
                    let dy = p.y0 + (row as f32 + 0.5) * POLLUTION_CELL - y;
                    let cell = (row * p.cols + col) as usize;
                    best[cell] = best[cell].max(peak * (1. - dx.hypot(dy) / radius));
                }
            }
        }
        best
    }
    /// Two multi-source walks instead of a town-sized table per park.
    pub(super) fn ensure_parks(&mut self) {
        let key = Some((self.roads.version, self.parks.version));
        if self.parks.walk.key == key {
            return;
        }
        if self.parks.walk.key.map(|k| k.1) != Some(self.parks.version) {
            self.parks.boost = self.park_benefits();
        }
        let mut road = vec![None; self.parks.kind.len()];
        let mut any = vec![];
        let mut play = vec![];
        for i in self.parks.ids() {
            if let Some((r, n)) = self.park_way(i) {
                road[i] = Some(r);
                any.push(n);
                if self.parks.kind[i] == ParkKind::Playground {
                    play.push(n);
                }
            }
        }
        if !any.is_empty() {
            self.roads.rebuild_adjacency();
        }
        let walk = |nodes: Vec<u32>| {
            if nodes.is_empty() {
                vec![]
            } else {
                distances_from(&self.roads, nodes, WALK, true)
            }
        };
        self.parks.walk = Walk {
            key,
            road,
            any: walk(any),
            play: walk(play),
        };
    }
    pub(super) fn park_mood(&self, b: u32) -> (i32, bool) {
        let w = &self.parks.walk;
        if !w.any.is_empty()
            && let Some(n) = self.building_node(b)
        {
            let near = |v: &[f32]| v.get(n as usize).is_some_and(|&d| d <= WALK);
            return (if near(&w.any) { 3 } else { 0 }, near(&w.play));
        }
        (0, false)
    }
}
fn outline(at: Footprint, out: &mut Vec<f32>) {
    let ring = at.ring();
    for p in ring.iter().chain(ring.first()) {
        out.extend([p.0, p.1]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A block of homes on streets, with the sidewalk at y = 0 between x = 0 and 480.
    fn town() -> World {
        let mut w = World::new(
            crate::Config {
                ignore_demand: true,
                ..Default::default()
            },
            crate::road::RoadNetwork::generate_lattice(5, 3, 120.),
            crate::rng::Rng::new(3),
        );
        w.treasury.balance = 1_000_000;
        assert!(w.apply(crate::Command::FillBlock {
            x: 50.,
            y: 50.,
            zone: crate::Zone::ResidentialLow
        }));
        w
    }

    #[test]
    fn cached_lot_clearance_tracks_park_placement_and_removal() {
        let mut w = town();
        let site = w.park_site(ParkKind::Park, 60., 10.).unwrap();
        let lot = (0..w.lots.len() as u32)
            .find(|&l| {
                w.lots.active[l as usize] && site.hits_ring(w.lots.outline(l)) && !w.lot_blocked(l)
            })
            .unwrap();
        assert!(w.apply(crate::Command::PlacePark {
            kind: ParkKind::Park,
            x: 60.,
            y: 10.
        }));
        assert!(w.lot_blocked(lot));
        assert!(w.apply(crate::Command::Undo));
        assert!(!w.lot_blocked(lot));
    }

    #[test]
    fn trees_filter_nearby_noise_sources_only() {
        let mut w = town();
        assert!(w.apply(crate::Command::PlacePark {
            kind: ParkKind::Park,
            x: 60.,
            y: -10.
        }));
        let mut src = w.pollution.sources();
        src.noise.fill(1.);
        w.park_boost(&mut src);
        let noise = |x| src.noise[w.pollution.cell_at(x, -30.).unwrap()];
        assert!(noise(60.) < noise(140.) && noise(140.) < 1.);
        assert_eq!(noise(300.), 1.);
    }
}
