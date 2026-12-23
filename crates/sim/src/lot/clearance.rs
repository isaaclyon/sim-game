//! ADR 0079. Keep the saved parcels for recutting and matching. Derive their usable ground
//! from all nearby road samples, not just frontage roads: even a dead end can reach a yard.
use super::{Lots, Point, Rect, ZoneGrid};
use crate::block::intersects;
use crate::frontage::{kerb, street_band};
use crate::poly::{self, Ring};
use crate::road::RoadNetwork;

#[derive(Clone, Default, PartialEq)]
pub(super) struct Site {
    pub outline: Vec<Point>,
    pub cells: Vec<u32>,
}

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
    pub(crate) fn fit(&mut self, roads: &RoadNetwork, zones: &ZoneGrid) -> bool {
        if self.is_empty() {
            return false;
        }
        let roads: Vec<_> = bands(roads).collect();
        let mut sites = vec![Site::default(); self.len()];
        for l in self.active_lots() {
            let land = poly::ring(self.parcel(l).iter().copied());
            let rect = poly::bounds(&land);
            let nearby: Vec<_> = roads
                .iter()
                .filter(|(b, _)| intersects(rect, *b))
                .map(|(_, r)| r.clone())
                .collect();
            let best = poly::subtract(&[land], &nearby)
                .into_iter()
                .filter(|a| a.len() == 1)
                .max_by(|a, b| poly::area(&a[0]).total_cmp(&poly::area(&b[0])));
            if let Some(mut area) = best {
                let site = &mut sites[l as usize];
                site.outline = area.remove(0).into_iter().map(poly::to_point).collect();
                // Townhouses may be assigned cells from elsewhere in the strip. Only mask
                // the ones taken by roads, without reassigning them to other houses.
                site.cells = self
                    .parcel_cells(l)
                    .iter()
                    .copied()
                    .filter(|&c| {
                        let p = zones.centre(c);
                        !nearby.iter().any(|r| poly::inside_grid(r, p))
                    })
                    .collect();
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
