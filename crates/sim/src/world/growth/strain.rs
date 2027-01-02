//! What the next block would be short of: what it is likely to use, on top of everything on its way.

use super::phase::Proposal;
use super::{Area, World};
use crate::block::{self, Rect};
use crate::geometry::{Point, dist};
use crate::poly;
use crate::road::RoadId;
use crate::world::SchoolKind;
use crate::world::requests::MIN_CHILDREN;
use crate::zone::Zone;

/// People in a home, and how many of a hundred are children, about.
const PER_HOME: f32 = 3.0;
const CHILDREN: f32 = 0.2;
/// Ground of a lot for homes, square metres, about.
const M2_PER_HOME: f32 = 650.0;

/// What a phase would be short of, as bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Strain {
    Power = 1,
    Water = 2,
    /// Seats in primary schools.
    Seats = 4,
    /// No fire station reaches it.
    Fire = 8,
}

#[derive(Clone, Copy, Default)]
struct Use {
    power: f32,
    water: f32,
    children: f32,
}

impl Use {
    /// What `m2` of ground in `zone` comes to use in its first days. Measured per 1,000 m² of lot in towns
    /// of every kind of quarter.
    fn add(&mut self, zone: Zone, m2: f32) {
        let (power, water) = match zone {
            Zone::None | Zone::PrimarySchool | Zone::HighSchool | Zone::PublicSpace => (0.0, 0.0),
            Zone::Office => (37.0, 74.0),
            Zone::ResidentialHigh | Zone::CommercialHigh | Zone::IndustrialHigh | Zone::Mixed => {
                (22.0, 42.0)
            }
            // Large shops come among small ones, and each needs water.
            Zone::ShopsMixed => (12.0, 20.0),
            Zone::IndustrialLow | Zone::Industry => (9.0, 0.0),
            _ => (6.0, 0.0),
        };
        self.power += power * m2 / 1000.0;
        self.water += water * m2 / 1000.0;
        if zone.is_home() {
            self.children += m2 / M2_PER_HOME * PER_HOME * CHILDREN;
        }
    }
}

impl World {
    /// `Strain` bits of what `area` asks for.
    pub(super) fn strain(&self, area: &Area, p: &Proposal) -> u8 {
        let mut new = Use::default();
        for &f in &p.faces {
            for (zone, m2) in area.faces[usize::from(f)].ground() {
                new.add(zone, m2);
            }
        }
        let at = self.middle_of(area, p);
        if new.power == 0.0 || self.cfg.ignore_demand {
            return 0;
        }
        let Some(road) = self.road_near(at) else {
            return 0;
        };
        // Lots that are zoned in any area and still empty will want the same power, water and seats.
        for l in self.lots.active_lots() {
            if self.buildings.to_come(l) && self.in_an_area(self.lot_middle(l)) {
                let parcel = poly::ring(self.lots.parcel(l).iter().copied());
                new.add(self.lots.zone(l, &self.zones), poly::area(&parcel).abs());
            }
        }
        let mut out = 0;
        let power = self.power_stats();
        let short = new.power > self.spare_power(road) as f32;
        if power.waiting > 0 || power.unpowered > 0 || short {
            out |= Strain::Power as u8;
        }
        let water = self.water_stats();
        let short = new.water > 0.0 && new.water > self.spare_water(road) as f32;
        if water.waiting > 0 || water.dry > 0 || short {
            out |= Strain::Water as u8;
        }
        let schools = self.school_stats(SchoolKind::Primary);
        let homes = self.homes_nobody_comes_to() + self.homes_under_construction();
        let children = new.children + homes as f32 * PER_HOME * CHILDREN;
        let children = children + self.without_seat(SchoolKind::Primary) as f32;
        let free = schools.seats.saturating_sub(schools.pupils) as f32;
        if children - free >= MIN_CHILDREN as f32 {
            out |= Strain::Seats as u8;
        }
        if self.fire_gaps_shown() && !self.road_covered(road) {
            out |= Strain::Fire as u8;
        }
        out
    }

    fn road_near(&self, at: Point) -> Option<RoadId> {
        let far = |r| {
            let s = self.roads.shape(r);
            dist(s.point(s.nearest(at)), at)
        };
        (self.roads.active_roads())
            .map(|r| (r, far(r)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(r, _)| r)
    }

    fn in_an_area(&self, at: Point) -> bool {
        (self.growth.areas.iter()).any(|a| poly::contains(&a.outline, at))
    }

    /// The middle of a lot's corners.
    pub(super) fn lot_middle(&self, l: crate::lot::LotId) -> Point {
        let ring = self.lots.parcel(l);
        let (x, y) = (ring.iter()).fold((0.0, 0.0), |s, p| (s.0 + p.0, s.1 + p.1));
        let n = ring.len().max(1) as f32;
        (x / n, y / n)
    }

    /// The middle of the land a proposal is for, or of its streets.
    pub(super) fn middle_of(&self, area: &Area, p: &Proposal) -> Point {
        let cells: Vec<u32> = (p.faces.iter())
            .flat_map(|&f| &area.faces[usize::from(f)].zones)
            .flat_map(|(_, cells)| cells.iter().copied())
            .collect();
        let rect: Rect = if cells.is_empty() {
            (p.streets.iter()).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |r, &i| {
                let road = area.streets[usize::from(i)].road;
                block::union(r, block::shape_rect(road.shape()))
            })
        } else {
            self.cells_rect(&cells)
        };
        ((rect[0] + rect[2]) / 2.0, (rect[1] + rect[3]) / 2.0)
    }
}
