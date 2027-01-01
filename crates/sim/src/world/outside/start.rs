//! What a new town starts with: the road from outside, the land's past and its railway.

use super::*;

/// The farms and lanes of this land, and its railway.
fn what_was_here(
    land: &Land,
    bounds: [f32; 4],
    seed: u64,
    road: &OutsideRoad,
    agriculture: Option<u8>,
) -> (Past, Rail) {
    let Some(street) = first_street(land, bounds, road.legs.iter().copied()) else {
        return Default::default();
    };
    let line = road.line();
    (
        Past::lay(land, bounds, seed, &line, street, agriculture),
        lay_track(land, bounds, seed, (&road.legs, &line), street),
    )
}

impl World {
    /// Lays the road from outside a new town starts with, over its land. Homes then fill only
    /// once a road joins them to it.
    pub fn with_outside_road(self) -> Self {
        self.with_countryside(None)
    }
    pub fn with_countryside(mut self, agriculture: Option<u8>) -> Self {
        let Some(road) = lay(&self.land, self.bounds(), self.cfg.seed) else {
            return self;
        };
        let mut last = self.roads.add_node(road.legs[0].a.0, road.legs[0].a.1);
        for leg in &road.legs {
            let next = self.roads.add_node(leg.b.0, leg.b.1);
            (self.roads).add_shape(last, next, leg.control, RoadClass::Outside);
            last = next;
        }
        (self.land.past, self.land.rail) =
            what_was_here(&self.land, self.bounds(), self.cfg.seed, &road, agriculture);
        self.outside = Outside {
            gates: road.gates,
            tails: road.tails,
            rng: Some(Rng::new(self.cfg.seed ^ 0x6f75_7473)),
            ..Outside::default()
        };
        self.sync_roads();
        self.ensure_power();
        self.ensure_water();
        self.sync_roadside();
        self.sync_rail();
        self.refresh_upkeep();
        self.fill_outside_road();
        if agriculture.is_some() {
            self.start_farms();
        }
        self
    }

    /// What a town of `seed` on `land` would start with, before there is one: `[x, y]` along the road from
    /// outside, the land's past (ADR 0113) and its railway (ADR 0115).
    pub fn start_on(land: &Land, bounds: [f32; 4], seed: u64) -> (Vec<f32>, Past, Rail) {
        Self::start_with_fields(land, bounds, seed, None)
    }
    pub fn start_with_fields(
        land: &Land,
        bounds: [f32; 4],
        seed: u64,
        agriculture: Option<u8>,
    ) -> (Vec<f32>, Past, Rail) {
        let Some(road) = lay(land, bounds, seed) else {
            return Default::default();
        };
        let (past, rail) = what_was_here(land, bounds, seed, &road, agriculture);
        let line = road.line().into_iter().flat_map(|p| [p.0, p.1]).collect();
        (line, past, rail)
    }
}
