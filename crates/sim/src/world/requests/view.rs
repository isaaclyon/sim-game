//! What the page is told of the requests. Read-only.

use super::{Piece, TOLD_FROM_H, TOLD_UNTIL_H, World};
use crate::building::BuildingId;
use crate::citizen::CitizenId;

/// Floats per request: `[id, ask, park, count, helped, x, y, full]`.
pub const REQUEST_STRIDE: usize = 8;

impl World {
    /// The open requests, shortages and wishes alike, in the order they were made. `x` and `y` are NaN
    /// without a spot, `full` is a building or -1.
    pub fn write_requests(&self, out: &mut Vec<f32>) {
        out.clear();
        for r in &self.requests.open {
            let (x, y) = r.spot.unwrap_or((f32::NAN, f32::NAN));
            out.extend([
                r.id as f32,
                f32::from(r.ask as u8),
                f32::from(r.park as u8),
                r.count as f32,
                r.helped as f32,
                x,
                y,
                r.full.map_or(-1.0, |b| b as f32),
            ]);
        }
    }

    /// `[building, ask, asked, been]` per piece built on request that people have news of.
    pub fn request_news(&self) -> Vec<u32> {
        let now = self.totals.tick;
        let told = self.hours_to_ticks(TOLD_FROM_H)..self.hours_to_ticks(TOLD_UNTIL_H);
        (self.requests.answered.iter())
            .filter(|a| told.contains(&(now - a.at)) && self.buildings.active[a.building as usize])
            .flat_map(|a| {
                let (asked, been) = self.asked_for(a.building).unwrap_or_default();
                [a.building, a.ask as u32, asked, been]
            })
            .collect()
    }

    /// How many people `building` went up for because they asked, and how many of them have been to
    /// it, or have had a seat there. `None` if nobody asked.
    pub fn asked_for(&self, building: BuildingId) -> Option<(u32, u32)> {
        let a = (self.requests.answered.iter()).find(|a| a.building == building)?;
        Some((a.asked.len() as u32, a.been.len() as u32))
    }

    /// Up to `most` of those who made request `id`, for its card. Parents ask for their children.
    pub fn request_people(&self, id: u32, most: usize) -> Vec<CitizenId> {
        let Some(r) = self.requests.open.iter().find(|r| r.id == id) else {
            return Vec::new();
        };
        let seekers = self.seekers(r.ask);
        let all = || (0..seekers.len()).collect();
        let places = (r.spot.and_then(|p| self.piece_site(r.piece(), p)))
            .map_or_else(all, |at| self.helped(r.piece(), at, &seekers));
        let parent = |c: CitizenId| {
            let home = self.citizens.household[c as usize] as usize;
            (self.households.members[home].iter().copied())
                .find(|&m| !self.citizens.child[m as usize])
                .unwrap_or(c)
        };
        let faces = seekers.faces(&places, most);
        if r.ask.is_wish() {
            return faces;
        }
        let mut parents: Vec<CitizenId> = faces.into_iter().map(parent).collect();
        parents.dedup();
        parents
    }

    /// What `piece` at `(x, y)` would do for everyone who lacks one: `[helped, takes]`, people and
    /// buildings, then `[reached, n, x0, y0, …]` per home of theirs, by the ground it stands on.
    pub fn write_help(&self, piece: Piece, x: f32, y: f32, out: &mut Vec<f32>) {
        out.clear();
        let seekers = self.seekers(piece.ask());
        let site = self.piece_site(piece, (x, y));
        let helped = site.map_or_else(Vec::new, |at| self.helped(piece, at, &seekers));
        out.push(helped.len() as f32);
        out.push(site.map_or(0.0, |at| self.buildings_under(at) as f32));
        let reached = seekers.homes(&helped);
        let everyone: Vec<usize> = (0..seekers.len()).collect();
        for home in seekers.homes(&everyone) {
            let ground = self.building_ground(home);
            out.push(f32::from(reached.binary_search(&home).is_ok()));
            out.push(ground.len() as f32);
            out.extend(ground.iter().flat_map(|p| [p.0, p.1]));
        }
    }
}
