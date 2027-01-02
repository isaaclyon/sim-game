//! What a new town starts with: the road from outside, the land's past and its railway.

use super::*;

/// What joins a new town to the rest of the world (ADR 0123). There is always one of the two.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Connections {
    #[default]
    Both = 0,
    Highway = 1,
    Railway = 2,
}

impl Connections {
    pub const ALL: [Self; 3] = [Self::Both, Self::Highway, Self::Railway];

    pub fn from_u8(v: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|&c| c as u8 == v)
    }
}

#[derive(Default)]
struct Start {
    road: Option<OutsideRoad>,
    past: Past,
    rail: Rail,
}

/// The ways into this land, and its farms and lanes. Land without room for the railway asked for gets the
/// highway instead. The railway lies in the same place with the highway or without.
fn what_was_here(
    land: &Land,
    bounds: [f32; 4],
    seed: u64,
    agriculture: Option<u8>,
    connections: Connections,
) -> Start {
    let Some(road) = lay(land, bounds, seed) else {
        return Start::default();
    };
    let Some(street) = first_street(land, bounds, road.legs.iter().copied()) else {
        return Start {
            road: Some(road),
            ..Start::default()
        };
    };
    let line = road.line();
    let rail = match connections {
        Connections::Highway => Rail::default(),
        _ => lay_track(land, bounds, seed, (&road.legs, &line), street),
    };
    if connections == Connections::Railway
        && let Some(street) = street_from_station(&rail)
    {
        return Start {
            road: None,
            past: Past::lay(land, bounds, seed, &street, street, agriculture),
            rail,
        };
    }
    Start {
        past: Past::lay(land, bounds, seed, &line, street, agriculture),
        road: Some(road),
        rail,
    }
}

impl World {
    /// Lays the road from outside a new town starts with, over its land. Homes then fill only
    /// once a road joins them to it.
    pub fn with_outside_road(self) -> Self {
        self.with_countryside(None)
    }
    pub fn with_countryside(self, agriculture: Option<u8>) -> Self {
        self.with_connections(agriculture, Connections::Both)
    }
    /// The same with only some of the ways in.
    pub fn with_connections(mut self, agriculture: Option<u8>, connections: Connections) -> Self {
        let seed = self.cfg.seed;
        let Start { road, past, rail } =
            what_was_here(&self.land, self.bounds(), seed, agriculture, connections);
        if road.is_none() && rail.is_empty() {
            return self;
        }
        let road = road.unwrap_or_default();
        if let Some(first) = road.legs.first() {
            let mut last = self.roads.add_node(first.a.0, first.a.1);
            for leg in &road.legs {
                let next = self.roads.add_node(leg.b.0, leg.b.1);
                (self.roads).add_shape(last, next, leg.control, RoadClass::Outside);
                last = next;
            }
        }
        (self.land.past, self.land.rail) = (past, rail);
        self.outside = Outside {
            gates: road.gates,
            tails: road.tails,
            rng: Some(Rng::new(seed ^ 0x6f75_7473)),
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
    /// outside, the land's past (ADR 0113) and its railway (ADR 0118).
    pub fn start_with_fields(
        land: &Land,
        bounds: [f32; 4],
        seed: u64,
        agriculture: Option<u8>,
        connections: Connections,
    ) -> (Vec<f32>, Past, Rail) {
        let start = what_was_here(land, bounds, seed, agriculture, connections);
        let line = start.road.iter().flat_map(OutsideRoad::line);
        let line = line.flat_map(|p| [p.0, p.1]).collect();
        (line, start.past, start.rail)
    }
}
