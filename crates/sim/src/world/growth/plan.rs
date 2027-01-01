//! A quarter's plan as streets and blocks that can be built one at a time.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::super::history::RoadRecord;
use super::World;
use crate::block::Blocks;
use crate::geometry::Point;
use crate::quarter::{QuarterKind, QuarterRefusal};
use crate::snap;

/// A planned street from one junction to the next.
#[derive(Serialize, Deserialize)]
pub(super) struct Street {
    pub road: RoadRecord,
    pub built: bool,
}

/// A planned block. It is zoned once every street round it stands, so that no later one cuts its lots.
#[derive(Serialize, Deserialize)]
pub(super) struct Face {
    /// The planned streets round it and into it.
    pub streets: Vec<u16>,
    /// Zone code and cells.
    pub zones: Vec<(u8, Vec<u32>)>,
    pub zoned: bool,
}

type Planned = (Vec<Street>, Vec<Face>);

impl World {
    /// The plan of `outline`. Refused where no street of it would join one that stands.
    pub(super) fn plan_area(
        &self,
        kind: QuarterKind,
        outline: &[Point],
        seed: u32,
    ) -> Result<Planned, QuarterRefusal> {
        let (plan, _) = self.plan_quarter(kind, outline, seed)?;
        let mut net = self.roads.clone();
        // Whether each road is a planned one. Roads only split by the plan are not.
        let mut planned = vec![false; net.road_slots()];
        for (p, class) in &plan.roads {
            let mut splits = Vec::new();
            snap::apply(&mut net, p, *class, |road, rest| splits.push((road, rest)));
            planned.resize(net.road_slots(), true);
            for (road, rest) in splits {
                planned[rest as usize] = planned[road as usize];
            }
        }
        net.rebuild_adjacency();
        let mut index = BTreeMap::new();
        let mut streets = Vec::new();
        for r in net.active_roads().filter(|&r| planned[r as usize]) {
            index.insert(r, streets.len() as u16);
            let shape = net.shape(r);
            streets.push(Street {
                road: RoadRecord {
                    a: shape.a,
                    b: shape.b,
                    control: shape.control,
                    class: net.road_class(r),
                },
                built: false,
            });
        }
        let zone_of: BTreeMap<u32, u8> = (plan.zones.iter())
            .flat_map(|(zone, cells)| cells.iter().map(|&c| (c, *zone as u8)))
            .collect();
        let blocks = Blocks::find(&net);
        let mut faces = Vec::new();
        for b in 0..blocks.len() {
            let mut around: Vec<u16> = (blocks.ring_lanes(b).iter())
                .filter_map(|l| index.get(&(l / 2)).copied())
                .collect();
            around.sort_unstable();
            around.dedup();
            let mut zones: BTreeMap<u8, Vec<u32>> = BTreeMap::new();
            for cell in blocks.cells(b, &self.zones) {
                if let Some(&zone) = zone_of.get(&cell.index) {
                    zones.entry(zone).or_default().push(cell.index);
                }
            }
            if !around.is_empty() || !zones.is_empty() {
                faces.push(Face {
                    streets: around,
                    zones: zones.into_iter().collect(),
                    zoned: false,
                });
            }
        }
        if !streets.is_empty() && !self.live_ends(&streets).contains(&true) {
            return Err(QuarterRefusal::Apart);
        }
        Ok((streets, faces))
    }
}
