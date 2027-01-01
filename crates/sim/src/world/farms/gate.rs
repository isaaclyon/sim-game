use super::*;
use crate::{block::LotPlan, frontage::frontage, power::Footprint};
impl World {
    pub(super) fn yard(&self, q: Plot) -> Option<[LotPlan; 2]> {
        let m = middle(q);
        for i in 0..4 {
            for t in [0.5, 0.18, 0.82] {
                let p = lerp(q[i], q[(i + 1) % 4], t);
                let Some(f) = frontage(&self.roads, p, 65.) else {
                    continue;
                };
                if matches!(
                    self.roads.road_class(f.road),
                    RoadClass::Outside | RoadClass::Pedestrian
                ) {
                    continue;
                }
                let f = f.facing(m);
                let plan = |side: f32| {
                    let c = f.out(f.kerb + 15.);
                    let centre = (c.0 + side * f.front.1, c.1 - side * f.front.0);
                    let at = Footprint {
                        centre,
                        half: 11.,
                        front: f.front,
                    };
                    if !self.spot_fits(at, true)
                        || self
                            .buildings
                            .active_buildings()
                            .any(|b| at.hits_ring(self.buildings.footprint(b)))
                    {
                        return None;
                    }
                    let cells = self.cells_under(at);
                    if cells.is_empty()
                        || cells.iter().any(|&c| {
                            self.zones.zone(c) != Zone::None || self.lots.owner(c).is_some()
                        })
                    {
                        return None;
                    }
                    let road = self.roads.shape(f.road);
                    let front = road.point(road.nearest(centre));
                    Some(LotPlan {
                        road: f.road,
                        front,
                        facing: f.front,
                        frontage: 22.,
                        outline: at.ring().to_vec(),
                        cells,
                    })
                };
                if let (Some(a), Some(b)) = (plan(-12.), plan(12.)) {
                    return Some([a, b]);
                }
            }
        }
        None
    }
    pub(super) fn open_field(&mut self, i: usize) -> bool {
        let q = self.farms.fields[i].plot;
        if let Some(b) = self
            .farms
            .fields
            .iter()
            .find_map(|f| f.barn.filter(|_| touches(q, f.plot)))
        {
            self.farms.fields[i].barn = Some(b);
            return true;
        }
        let Some(plans) = self.yard(q) else {
            return false;
        };
        let first = self.lots.len() as u32;
        let uses = [Zone::IndustrialLow, Zone::ResidentialLow];
        let build = |i: usize, scale: f32, height, roof| {
            let q = &plans[i].outline;
            let c = lerp(q[0], q[2], 0.5);
            crate::building::Plan {
                zone: uses[i],
                lot: first + i as u32,
                ring: q.iter().map(|&p| lerp(c, p, scale)).collect(),
                height,
                roof,
            }
        };
        let barn = build(0, 0.64, 7., 4);
        let home = build(1, 0.46, 3., 0);
        for plan in plans {
            let rect = poly::bounds(&poly::ring(plan.outline.iter().copied()));
            assert!(self.lots.push(plan, rect));
        }
        self.lots.fit(&self.roads);
        self.lots.version = self.lots.version.wrapping_add(1);
        for (k, z) in uses.into_iter().enumerate() {
            self.zones.set(self.lots.cells(first + k as u32), z);
        }
        self.reconcile_buildings();
        let b = self.buildings.active.len() as u32;
        for plan in [barn, home] {
            self.buildings.commit(plan, self.era);
            self.break_ground();
        }
        self.farms.fields[i].barn = Some(b);
        self.farms.yards.insert(b, b + 1);
        self.register_buildings();
        true
    }
}
