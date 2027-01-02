//! Who lacks a park or a school, and where one would help them. Read-only.

use std::collections::BTreeMap;

use super::super::{MAX_UNITS, ParkKind, SchoolKind, World};
use super::{Ask, Piece};
use crate::building::BuildingId;
use crate::citizen::CitizenId;
use crate::frontage::kerb;
use crate::geometry::{Point, dist, lerp};
use crate::power::{COAL_SETBACK, Footprint};
use crate::road::{NodeId, RoadClass};
use crate::world::fire::distances;
use crate::world::walking::STROLL;

/// People are counted together by squares of this side, metres, and by how far around the middle of a
/// crowded one a spot is looked for.
const SQUARE_M: f32 = 128.0;
const AROUND_M: f32 = 220.0;
/// Crowded squares tried, and how many spots with room around each are compared, the likeliest first.
const SQUARES: usize = 4;
const WITH_ROOM: usize = 6;
/// Metres between spots along a road.
const STEP_M: f32 = 24.0;
/// People farther from a crowd than this hardly tell one spot in it from another, metres.
const TOLD_BY_M: f32 = 500.0;
/// A park gets a playground if this share of those asking are children, and is a large one from this
/// many people.
const PLAYGROUND_SHARE: f32 = 0.35;
const LARGE: u32 = 150;

/// Someone without what is asked for.
#[derive(Clone, Copy)]
struct Seeker {
    c: CitizenId,
    home: BuildingId,
    /// Where they step out, and the junction they walk by.
    at: Point,
    node: NodeId,
    /// Metres they walk, and whether they live on a pedestrian street and so walk farther.
    limit: f32,
    strolls: bool,
    child: bool,
    /// A child with an adult to drive them.
    driven: bool,
}

/// Everyone without it, in the order of their households, and which junctions streets join
/// (`walk_components`).
pub(in crate::world) struct Seekers(Vec<Seeker>, Vec<u32>);

/// A spot with room, and how many it helps.
pub(super) struct Found {
    pub site: Footprint,
    pub at: Point,
    pub park: ParkKind,
    pub helped: u32,
}

impl Seekers {
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn ids(&self) -> Vec<CitizenId> {
        let mut ids: Vec<_> = self.0.iter().map(|s| s.c).collect();
        ids.sort_unstable();
        ids
    }

    /// The homes of those at `places`, each once, in ID order.
    pub(super) fn homes(&self, places: &[usize]) -> Vec<BuildingId> {
        let mut homes: Vec<_> = places.iter().map(|&i| self.0[i].home).collect();
        homes.sort_unstable();
        homes.dedup();
        homes
    }

    /// Up to `most` of those at `places`, no two from one building while there are others.
    pub(super) fn faces(&self, places: &[usize], most: usize) -> Vec<CitizenId> {
        let mut out: Vec<CitizenId> = Vec::new();
        let mut last = None;
        for s in places.iter().map(|&i| &self.0[i]) {
            if out.len() < most && last != Some(s.home) {
                out.push(s.c);
                last = Some(s.home);
            }
        }
        for s in places.iter().map(|&i| &self.0[i]) {
            if out.len() < most && !out.contains(&s.c) {
                out.push(s.c);
            }
        }
        out
    }

    /// Lets go of the people at `places`, which are in order.
    pub(super) fn drop_all(&mut self, places: &[usize]) {
        let mut i = 0;
        self.0.retain(|_| {
            i += 1;
            places.binary_search(&(i - 1)).is_err()
        });
    }

    /// The people at `places`, which are in order, and everyone else.
    pub(super) fn split(mut self, places: &[usize]) -> [Seekers; 2] {
        let those = places.iter().map(|&i| self.0[i]).collect();
        self.drop_all(places);
        [Seekers(those, self.1.clone()), self]
    }
}

fn door(at: Footprint) -> Point {
    (
        at.centre.0 + at.front.0 * at.half,
        at.centre.1 + at.front.1 * at.half,
    )
}

impl World {
    /// Children of an age for schools of `kind` who have no seat.
    pub(in crate::world) fn without_seat(&self, kind: SchoolKind) -> usize {
        (0..self.citizens.active.len() as CitizenId)
            .filter(|&c| self.citizens.active[c as usize] && self.citizens.child[c as usize])
            .filter(|&c| self.schools.school_of(c).is_none() && self.school_stage(c) == kind)
            .count()
    }

    /// Everyone who lives without `ask`: people with no public space within their own walk, or children
    /// of that age without a seat.
    pub(super) fn seekers(&self, ask: Ask) -> Seekers {
        let components = self.roads.walk_components();
        let group = |b| self.building_node(b).map(|n| components[n as usize]);
        let strolls = |b| {
            self.building_access(b)
                .is_some_and(|(r, _)| self.roads.road_class(r) == RoadClass::Pedestrian)
        };
        let parks: Vec<(Point, u32, bool)> = if ask == Ask::Park {
            (self.parks.ids().map(|i| self.parks.building[i]))
                .filter_map(|b| Some((self.building_front(b), group(b)?, strolls(b))))
                .collect()
        } else {
            Vec::new()
        };
        let mut out = Vec::new();
        for hh in 0..self.households.active.len() {
            if !self.households.active[hh] {
                continue;
            }
            let members = &self.households.members[hh];
            let without_seat = |c: CitizenId| {
                self.citizens.child[c as usize]
                    && self.schools.school_of(c).is_none()
                    && Some(self.school_stage(c)) == ask.school()
            };
            if ask != Ask::Park && !members.iter().any(|&c| without_seat(c)) {
                continue;
            }
            let home = self.homes.building[self.households.home[hh] as usize];
            let Some(node) = self.building_node(home) else {
                continue;
            };
            let (at, strolls) = (self.building_front(home), strolls(home));
            let near = (parks.iter())
                .filter(|p| p.1 == components[node as usize])
                .map(|p| dist(at, p.0) / if strolls || p.2 { STROLL } else { 1.0 })
                .fold(f32::INFINITY, f32::min);
            for &c in members {
                let i = c as usize;
                let limit = self.citizens.walk_limit[i];
                let lacks = match ask {
                    Ask::Park => near > limit,
                    _ => without_seat(c),
                };
                if lacks {
                    out.push(Seeker {
                        c,
                        home,
                        at,
                        node,
                        limit,
                        strolls,
                        child: self.citizens.child[i],
                        driven: ask != Ask::Park && self.household_drives(c),
                    });
                }
            }
        }
        Seekers(out, components)
    }

    /// Where `piece` would stand if asked for at `p`.
    pub(super) fn piece_site(&self, piece: Piece, p: Point) -> Option<Footprint> {
        match piece {
            Piece::Park(kind) => self.park_site(kind, p.0, p.1),
            Piece::School(kind) => self.school_spot(kind, p.0, p.1),
        }
    }

    /// Which of `seekers` a `piece` at `at` would be there for: within a walk, and for a school also
    /// within the streets it covers and for no more of them than it has seats.
    pub(super) fn helped(&self, piece: Piece, at: Footprint, seekers: &Seekers) -> Vec<usize> {
        let Some((road, node)) = self.roadside_access(at) else {
            return Vec::new();
        };
        let pedestrian = self.roads.road_class(road) == RoadClass::Pedestrian;
        let (cover, seats) = match piece {
            Piece::Park(_) => (f32::INFINITY, usize::MAX),
            Piece::School(kind) => (kind.cover_m(), kind.opening_seats() as usize),
        };
        // People judge a walk by the crow (ADR 0026): along the streets a park need only be joined to them.
        let far = match piece {
            Piece::Park(_) => Vec::new(),
            Piece::School(_) => distances(&self.roads, node, cover, true),
        };
        let joined = |s: &Seeker| match piece {
            Piece::Park(_) => seekers.1[s.node as usize] == seekers.1[node as usize],
            Piece::School(_) => far[s.node as usize] <= cover,
        };
        let door = door(at);
        (seekers.0.iter().enumerate())
            .filter(|(_, s)| {
                let limit = if pedestrian || s.strolls {
                    s.limit * STROLL
                } else {
                    s.limit
                };
                joined(s) && (s.driven || dist(s.at, door) <= limit)
            })
            .map(|(i, _)| i)
            .take(seats)
            .collect()
    }

    /// Buildings `at` would take.
    pub(super) fn buildings_under(&self, at: Footprint) -> usize {
        let under = |b: &BuildingId| self.takes(at, *b);
        self.buildings.active_buildings().filter(under).count()
    }

    fn takes(&self, at: Footprint, b: BuildingId) -> bool {
        let [x0, y0, x1, y1] = at.bounds();
        let ring = self.buildings.footprint(b);
        // Most are off to one side, which is quick to see.
        ring.iter().any(|p| p.0 >= x0)
            && ring.iter().any(|p| p.0 <= x1)
            && ring.iter().any(|p| p.1 >= y0)
            && ring.iter().any(|p| p.1 <= y1)
            && at.hits_ring(ring)
    }

    /// The spot of a request made before, as long as there is room at it.
    pub(super) fn still_fits(&self, piece: Piece, p: Point, seekers: &Seekers) -> Option<Found> {
        let all: Vec<_> = self.buildings.active_buildings().collect();
        let site = self.room_at(piece, p, &all)?;
        Some(Found {
            site,
            at: p,
            park: match piece {
                Piece::Park(kind) => kind,
                Piece::School(_) => ParkKind::Pocket,
            },
            helped: self.helped(piece, site, seekers).len() as u32,
        })
    }

    /// The site of `piece` at `p` if it fits there without taking any of `buildings`.
    fn room_at(&self, piece: Piece, p: Point, buildings: &[BuildingId]) -> Option<Footprint> {
        let site = self.piece_site(piece, p)?;
        let free = !buildings.iter().any(|&b| self.takes(site, b));
        (free && self.spot_fits(site, true)).then_some(site)
    }

    /// Spots for `ask`, one per crowd of `seekers`, the one that helps most first.
    pub(super) fn find_spots(&self, ask: Ask, seekers: &Seekers) -> Vec<Found> {
        let mut squares: BTreeMap<(i32, i32), (u32, f32, f32)> = BTreeMap::new();
        for s in &seekers.0 {
            let key = [s.at.0, s.at.1].map(|v| (v / SQUARE_M).floor() as i32);
            let q = squares.entry((key[0], key[1])).or_default();
            *q = (q.0 + 1, q.1 + s.at.0, q.2 + s.at.1);
        }
        // Each square with the eight around it.
        let mut crowds: Vec<(u32, Point)> = (squares.keys())
            .map(|&(x, y)| {
                let (mut n, mut at) = (0, (0.0, 0.0));
                for q in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (x + i, y + j))) {
                    if let Some(s) = squares.get(&q) {
                        n += s.0;
                        at = (at.0 + s.1, at.1 + s.2);
                    }
                }
                (n, (at.0 / n as f32, at.1 / n as f32))
            })
            .collect();
        crowds.sort_by_key(|c| std::cmp::Reverse(c.0));
        let mut tried: Vec<Point> = Vec::new();
        let mut found: Vec<Found> = Vec::new();
        for (_, middle) in crowds {
            if tried.len() >= SQUARES {
                break;
            }
            if tried.iter().any(|&p| dist(p, middle) < AROUND_M) {
                continue;
            }
            tried.push(middle);
            found.extend(self.best_near(ask, middle, seekers));
        }
        found.sort_by_key(|f| std::cmp::Reverse(f.helped));
        found
    }

    fn best_near(&self, ask: Ask, middle: Point, seekers: &Seekers) -> Option<Found> {
        let close: Vec<&Seeker> = (seekers.0.iter())
            .filter(|s| dist(s.at, middle) <= TOLD_BY_M)
            .collect();
        let pieces = match ask.school() {
            Some(kind) => vec![Piece::School(kind)],
            None => {
                let about = (close.iter()).filter(|s| dist(s.at, middle) <= s.limit);
                let (mut all, mut children) = (0, 0);
                for s in about {
                    all += 1;
                    children += u32::from(s.child);
                }
                // A pocket park goes where there is no room for more.
                if children as f32 >= all as f32 * PLAYGROUND_SHARE {
                    vec![
                        Piece::Park(ParkKind::Playground),
                        Piece::Park(ParkKind::Pocket),
                    ]
                } else if all >= LARGE {
                    vec![Piece::Park(ParkKind::Park), Piece::Park(ParkKind::Pocket)]
                } else {
                    vec![Piece::Park(ParkKind::Pocket)]
                }
            }
        };
        pieces
            .into_iter()
            .find_map(|piece| self.best_of(piece, middle, &close, seekers))
    }

    fn best_of(
        &self,
        piece: Piece,
        middle: Point,
        close: &[&Seeker],
        all: &Seekers,
    ) -> Option<Found> {
        let (half, park) = match piece {
            Piece::Park(kind) => (kind.half(), kind),
            Piece::School(kind) => (SchoolKind::half_size(kind), ParkKind::Pocket),
        };
        let mut spots: Vec<(u32, f32, Point)> = Vec::new();
        for road in self.roads.active_roads() {
            let class = self.roads.road_class(road);
            if class == RoadClass::Outside {
                continue;
            }
            let out = kerb(class) + COAL_SETBACK + half;
            for (_, a, _, b) in self.roads.shape(road).segments() {
                let length = dist(a, b);
                if length < 1.0 || dist(lerp(a, b, 0.5), middle) > AROUND_M + length {
                    continue;
                }
                let side = ((b.1 - a.1) / length * out, (a.0 - b.0) / length * out);
                let steps = (length / STEP_M).ceil() as u32;
                for k in 0..steps {
                    let on = lerp(a, b, (k as f32 + 0.5) / steps as f32);
                    for s in [1.0, -1.0] {
                        let p = (on.0 + side.0 * s, on.1 + side.1 * s);
                        let d = dist(p, middle);
                        if d <= AROUND_M {
                            let n = close.iter().filter(|q| dist(q.at, p) <= q.limit).count();
                            spots.push((n as u32, d, p));
                        }
                    }
                }
            }
        }
        // Most helped first, then nearest to the middle of them.
        spots.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.total_cmp(&b.1)));
        let mut best: Option<Found> = None;
        let near: Vec<BuildingId> = (self.buildings.active_buildings())
            .filter(|&b| dist(self.buildings.footprint(b)[0], middle) < AROUND_M * 2.0)
            .collect();
        let roomy = (spots.into_iter())
            .filter_map(|(_, _, p)| self.room_at(piece, p, &near))
            .take(WITH_ROOM);
        for first in roomy {
            // As the player's own click on it would put it.
            let at = first.centre;
            let Some(site) = self.room_at(piece, at, &near) else {
                continue;
            };
            let helped = self.helped(piece, site, all).len() as u32;
            if best.as_ref().is_none_or(|b| helped > b.helped) {
                best = Some(Found {
                    site,
                    at,
                    park,
                    helped,
                });
            }
        }
        best
    }

    /// The full school that could take on classes for most of `seekers`.
    pub(super) fn full_school(&self, seekers: &Seekers, piece: Piece) -> Option<BuildingId> {
        let Piece::School(kind) = piece else {
            return None;
        };
        let s = &self.schools;
        (s.active_schools())
            .filter(|&i| {
                let k = i as usize;
                s.kind[k] == kind && s.blocks[k] < MAX_UNITS && s.pupils[k] >= s.seats(i)
            })
            .map(|i| {
                let near = (seekers.0.iter())
                    .filter(|q| self.school_distance(i, q.node).is_some())
                    .count();
                (near, i)
            })
            .filter(|&(near, _)| near > 0)
            .max_by_key(|&(near, i)| (near, std::cmp::Reverse(i)))
            .map(|(_, i)| s.building[i as usize])
    }
}
