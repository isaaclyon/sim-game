//! ADR 0079. Keep the saved parcels for recutting and matching. Derive their usable ground
//! from all nearby road samples, not just frontage roads: even a dead end can reach a yard.
use super::{Lots, Rect, ZoneGrid};
use crate::block::intersects;
use crate::frontage::{kerb, street_band};
use crate::poly::{self, Ring};
use crate::road::RoadNetwork;

fn bands(roads: &RoadNetwork) -> impl Iterator<Item = (Rect, Ring)> + '_ {
    roads.active_roads().flat_map(|r| {
        let width = kerb(roads.road_class(r));
        roads.shape(r).segments().map(move |(_, a, _, b)| {
            let band = street_band(a, b, width);
            (poly::bounds(&band), band)
        })
    })
}

impl Lots {
    pub(crate) fn fit(&mut self, roads: &RoadNetwork) -> bool {
        if self.is_empty() {
            return false;
        }
        // Index bands by left edge, so a lot need not scan the city's entire network.
        let mut roads: Vec<_> = bands(roads).collect();
        roads.sort_by(|(a, _), (b, _)| a[0].total_cmp(&b[0]));
        let span = roads.iter().map(|(b, _)| b[2] - b[0]).fold(0., f32::max);
        let mut sites = vec![Vec::new(); self.len()];
        for l in self.active_lots() {
            let land = poly::ring(self.parcel(l).iter().copied());
            if land.len() < 3 {
                continue;
            }
            let rect = poly::bounds(&land);
            let start = roads.partition_point(|(b, _)| b[0] + span < rect[0]);
            let end = roads.partition_point(|(b, _)| b[0] <= rect[2]);
            let nearby: Vec<_> = roads[start..end]
                .iter()
                .filter(|(b, _)| intersects(rect, *b))
                .map(|(_, r)| r.clone())
                .collect();
            let best = poly::subtract(&[land], &nearby)
                .into_iter()
                .filter(|a| a.len() == 1)
                .max_by(|a, b| poly::area(&a[0]).total_cmp(&poly::area(&b[0])));
            if let Some(mut area) = best {
                sites[l as usize] = area.remove(0).into_iter().map(poly::to_point).collect();
            }
        }
        let changed = sites != self.usable;
        self.usable = sites;
        changed
    }
}

/// The paint under roads is still there when a class narrows or a road goes away.
pub(crate) fn visible(roads: &RoadNetwork, zones: &ZoneGrid) -> Vec<u8> {
    let mut cells = zones.cells.clone();
    if zones.any_zoned() {
        for (rect, band) in bands(roads) {
            for c in zones.cells_in(rect) {
                if cells[c as usize] != 0 && poly::inside_grid(&band, zones.centre(c)) {
                    cells[c as usize] = 0;
                }
            }
        }
    }
    cells
}
