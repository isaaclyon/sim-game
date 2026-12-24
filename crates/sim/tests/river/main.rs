//! A river to build beside (ADR 0074): bridges, and everything else keeping off it.
mod bank;
mod bridges;
mod keeps_off;
mod kinds;
mod pieces;
mod riverside;
mod saves;

use sim::road::RoadClass;
use sim::{Command, Config, World};

type P = (f32, f32);

/// A city beside a river, and the way across it: the river's near edge is `at(0, 0)`, its far
/// edge `at(width, 0)`, and the second number runs along the bank.
pub struct Site {
    pub w: World,
    pub edge: P,
    pub way: P,
    pub width: f32,
}

impl Site {
    pub fn new(seed: u64) -> Self {
        let w = World::river(
            Config {
                seed,
                ignore_demand: true,
                ..Config::default()
            },
            60,
            60,
        );
        let b = w.bounds();
        let c = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
        let along = |way: P, d: f32| (c.0 + way.0 * d, c.1 + way.1 * d);
        // The nearest bank of the four ways from the middle.
        let (near, way) = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)]
            .into_iter()
            .filter_map(|way| {
                let near = (0..7000).find(|&d| w.land.in_river(along(way, d as f32 / 10.0)))?;
                Some((near, way))
            })
            .min_by_key(|&(near, _)| near)
            .expect("a river near the middle");
        let far = (near..)
            .find(|&d| !w.land.in_river(along(way, d as f32 / 10.0)))
            .unwrap();
        Self {
            edge: along(way, near as f32 / 10.0),
            way,
            width: (far - near) as f32 / 10.0,
            w,
        }
    }

    /// The same, as a town with money for anything.
    pub fn rich(seed: u64) -> Self {
        let mut s = Self::new(seed);
        assert!(s.w.apply(Command::UnlockAll));
        s
    }

    pub fn at(&self, across: f32, along: f32) -> P {
        let (x, y) = self.way;
        (
            self.edge.0 + x * across - y * along,
            self.edge.1 + y * across + x * along,
        )
    }

    pub fn line(&self, a: P, b: P, class: RoadClass) -> Command {
        let (a, b) = (self.at(a.0, a.1), self.at(b.0, b.1));
        Command::BuildRoad {
            ax: a.0,
            ay: a.1,
            bx: b.0,
            by: b.1,
            class,
        }
    }

    pub fn road(&mut self, a: P, b: P, class: RoadClass) -> bool {
        self.w.apply(self.line(a, b, class))
    }

    /// Metres of bridge standing, and how many bridges.
    pub fn bridges(&self) -> (f32, usize) {
        let mut out = Vec::new();
        self.w.write_bridges(&mut out);
        let spans = out.chunks(sim::world::BRIDGE_STRIDE);
        (
            spans
                .clone()
                .map(|s| (s[2] - s[0]).hypot(s[3] - s[1]))
                .sum(),
            spans.len(),
        )
    }

    /// Why the land refuses a draft through these points: `Refusal`'s number, 0 for nothing.
    pub fn refusal(&self, points: &[P]) -> f32 {
        let raw: Vec<f32> = points
            .iter()
            .flat_map(|&(a, b)| {
                let p = self.at(a, b);
                [p.0, p.1, 0.0]
            })
            .collect();
        let mut out = Vec::new();
        self.w
            .write_draft_bridges(&raw, RoadClass::Street, &mut out);
        out[0]
    }
}
