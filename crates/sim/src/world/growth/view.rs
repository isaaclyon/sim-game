//! What the page is told of growth areas. Read-only.

use super::phase::{Proposal, Reason};
use super::{Area, Built, Wait, World};
use crate::geometry::Point;
use crate::zone::{ZONE_CELL, Zone};

/// Ground a house takes, square metres, about: lots are only cut once the land is zoned.
const M2_PER_HOUSE: f32 = 800.0;

/// An area as the page draws it.
#[derive(Clone, Debug)]
pub struct AreaView {
    pub id: u32,
    pub kind: u8,
    pub phase: u32,
    /// Why there is no proposal (`Wait`).
    pub wait: Wait,
    pub outline: Vec<Point>,
    /// Blocks done, and all of them.
    pub done: u32,
    pub blocks: u32,
    /// `[class, n, x0, y0, …]` per street not built yet, without the proposed ones.
    pub roads: Vec<f32>,
    pub proposal: Option<ProposalView>,
    /// What it built by itself today and yesterday; `None` for an area that asks about everything.
    pub steady: Option<[Built; 2]>,
}

#[derive(Clone, Debug)]
pub struct ProposalView {
    pub reason: Reason,
    /// People or jobs the town wants of what would stand there.
    pub wanted: u32,
    /// Lots for houses, about.
    pub lots: u32,
    pub cost: i64,
    pub affordable: bool,
    /// Metres of street.
    pub length: f32,
    /// `Strain` bits.
    pub strain: u8,
    /// Whether the town keeps what steady areas are to leave it.
    pub leaves_reserve: bool,
    /// Its middle.
    pub at: Point,
    pub roads: Vec<f32>,
    /// `[x0, y0, x1, y1, zone]` per run of cells.
    pub zones: Vec<f32>,
}

impl World {
    pub fn growth_areas(&self) -> Vec<AreaView> {
        self.growth
            .areas
            .iter()
            .map(|a| self.area_view(a))
            .collect()
    }

    fn area_view(&self, area: &Area) -> AreaView {
        let asked = area.proposal.as_ref().map_or(&[][..], |p| &p.streets);
        let left = (0..area.streets.len() as u16)
            .filter(|i| !area.streets[usize::from(*i)].built && !asked.contains(i));
        AreaView {
            id: area.id,
            kind: area.kind,
            phase: area.phase,
            wait: area.wait,
            outline: area.outline.clone(),
            done: area.faces.iter().filter(|f| f.zoned).count() as u32,
            blocks: area.faces.len() as u32,
            roads: lines(area, left),
            proposal: area.proposal.as_ref().map(|p| self.proposal_view(area, p)),
            steady: self.built_lately(area.id),
        }
    }

    fn proposal_view(&self, area: &Area, p: &Proposal) -> ProposalView {
        let mut zones = Vec::new();
        let mut homes = 0.0;
        for (zone, of) in p
            .faces
            .iter()
            .flat_map(|&f| &area.faces[usize::from(f)].zones)
        {
            let runs = self.zones.runs(of);
            for r in runs.as_chunks::<5>().0 {
                zones.extend([r[0], r[1], r[2], r[3], f32::from(*zone)]);
            }
            if Zone::from_u8(*zone).is_some_and(Zone::is_home) {
                homes += of.len() as f32 * ZONE_CELL * ZONE_CELL;
            }
        }
        let road = |i: &u16| area.streets[usize::from(*i)].road;
        let at = self.middle_of(area, p);
        let lots = (homes / M2_PER_HOUSE).ceil() as u32;
        ProposalView {
            reason: p.reason,
            wanted: self.wanted(p.reason) as u32,
            lots,
            cost: p.cost,
            affordable: self.can_afford(p.cost),
            length: (p.streets.iter())
                .map(|i| road(i).shape().lengths().last().copied().unwrap_or(0.0))
                .sum(),
            strain: self.strain(area, p),
            leaves_reserve: self.leaves_reserve(p.cost),
            at,
            roads: lines(area, p.streets.iter().copied()),
            zones,
        }
    }
}

fn lines(area: &Area, streets: impl Iterator<Item = u16>) -> Vec<f32> {
    let mut out = Vec::new();
    for i in streets {
        let road = area.streets[usize::from(i)].road;
        let line: Vec<Point> = std::iter::once(road.a)
            .chain(road.shape().segments().map(|(_, _, _, q)| q))
            .collect();
        out.extend([f32::from(road.class.code() as u16), line.len() as f32]);
        out.extend(line.iter().flat_map(|&(x, y)| [x, y]));
    }
    out
}
