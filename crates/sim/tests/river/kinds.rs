//! Playing on every kind of map (ADR 0080).
use sim::land::MapKind;
use sim::road::RoadClass::Street;
use sim::{Command, Config, World};

use crate::P;

pub const STEP: f32 = 20.0;

pub fn city(kind: MapKind, seed: u64) -> World {
    let cfg = Config {
        seed,
        ..Config::default()
    };
    World::on_map(kind, cfg, 60, 60)
}

/// The map in steps: which piece of land each place is on, `usize::MAX` for the river.
pub struct Pieces {
    pub n: usize,
    from: P,
    pub of: Vec<usize>,
    pub count: usize,
}

impl Pieces {
    pub fn new(w: &World) -> Self {
        let b = w.bounds();
        let n = ((b[2] - b[0]) / STEP) as usize;
        let mut me = Self {
            n,
            from: (b[0], b[1]),
            of: vec![usize::MAX; n * n],
            count: 0,
        };
        let dry: Vec<bool> = (0..n * n).map(|k| !w.land.in_river(me.at(k))).collect();
        for first in 0..n * n {
            if !dry[first] || me.of[first] != usize::MAX {
                continue;
            }
            let mut open = vec![first];
            while let Some(k) = open.pop() {
                if !dry[k] || me.of[k] != usize::MAX {
                    continue;
                }
                me.of[k] = me.count;
                let (i, j) = (k % n, k / n);
                open.extend((i > 0).then(|| k - 1));
                open.extend((i + 1 < n).then_some(k + 1));
                open.extend((j > 0).then(|| k - n));
                open.extend((j + 1 < n).then_some(k + n));
            }
            me.count += 1;
        }
        me
    }

    pub fn at(&self, k: usize) -> P {
        (
            self.from.0 + ((k % self.n) as f32 + 0.5) * STEP,
            self.from.1 + ((k / self.n) as f32 + 0.5) * STEP,
        )
    }

    /// The shortest straight way along the grid from each piece to another, two steps of land
    /// at each end: `(metres of water, from, to, a, b)`.
    pub fn crossings(&self) -> Vec<(usize, usize, usize, P, P)> {
        let mut best: Vec<(usize, usize, usize, P, P)> = Vec::new();
        for (over, along) in [(1, self.n), (self.n, 1)] {
            for line in 0..self.n {
                let at = |k: usize| line * along + k * over;
                let mut last: Option<usize> = None;
                for k in 0..self.n {
                    let here = self.of[at(k)];
                    if here == usize::MAX {
                        continue;
                    }
                    if let Some(l) = last
                        && self.of[at(l)] != here
                        && l >= 2
                        && k + 2 < self.n
                        && self.of[at(l - 2)] == self.of[at(l)]
                        && self.of[at(k + 2)] == here
                    {
                        let (a, b) = (self.of[at(l)], here);
                        let pair = (a.min(b), a.max(b));
                        let found = (
                            k - l,
                            pair.0,
                            pair.1,
                            self.at(at(l - 2)),
                            self.at(at(k + 2)),
                        );
                        match best.iter_mut().find(|c| (c.1, c.2) == pair) {
                            Some(c) if c.0 <= found.0 => {}
                            Some(c) => *c = found,
                            None => best.push(found),
                        }
                    }
                    last = Some(k);
                }
            }
        }
        best.sort_by_key(|c| c.0);
        best
    }
}

fn street((ax, ay): P, (bx, by): P) -> Command {
    Command::BuildRoad {
        ax,
        ay,
        bx,
        by,
        class: Street,
    }
}

#[test]
fn a_street_bridge_reaches_every_piece_of_land() {
    for (kind, pieces) in [
        (MapKind::WideRiver, 2..=2),
        (MapKind::Delta, 6..=6),
        (MapKind::Confluence, 3..=3),
        (MapKind::RiverBend, 3..=4),
    ] {
        for seed in 0..4 {
            let mut w = city(kind, seed);
            assert!(w.apply(Command::UnlockAll));
            let land = Pieces::new(&w);
            assert!(
                pieces.contains(&land.count),
                "{kind:?} {seed}: {}",
                land.count
            );
            let mut joined: Vec<usize> = (0..land.count).collect();
            for (_, a, b, from, to) in land.crossings() {
                if joined[a] == joined[b] {
                    continue;
                }
                assert!(
                    w.apply(street(from, to)),
                    "{kind:?} {seed}: {from:?} {to:?}"
                );
                let (old, new) = (joined[a], joined[b]);
                joined
                    .iter_mut()
                    .filter(|j| **j == old)
                    .for_each(|j| *j = new);
            }
            assert!(joined.iter().all(|&j| j == joined[0]), "{kind:?} {seed}");
            let mut bridges = Vec::new();
            w.write_bridges(&mut bridges);
            assert_eq!(bridges.len() / sim::world::BRIDGE_STRIDE, land.count - 1);
        }
    }
}

/// A first bridge leaves money for the town it is for, dearer over a wide river.
#[test]
fn a_village_can_afford_a_first_bridge_on_every_map() {
    for (kind, price) in [
        (MapKind::WideRiver, 90_000..125_000),
        (MapKind::Delta, 30_000..75_000),
        (MapKind::Confluence, 35_000..80_000),
        (MapKind::RiverBend, 30_000..80_000),
    ] {
        for seed in 0..6 {
            let mut w = city(kind, seed);
            let land = Pieces::new(&w);
            let start = land.of[land.n / 2 * land.n + land.n / 2];
            let (.., from, to) = *land
                .crossings()
                .iter()
                .find(|c| c.1 == start || c.2 == start)
                .unwrap();
            let cost = w.road_cost(from.0, from.1, to.0, to.1, Street).unwrap();
            assert!(price.contains(&cost), "{kind:?} {seed}: ${cost}");
            assert!(w.apply(street(from, to)));
        }
    }
}

/// Rivers and islands of any shape come back from a save as they were, in today's format.
#[test]
fn every_kind_of_map_survives_a_save() {
    for kind in MapKind::ALL {
        let w = city(kind, 2);
        let back = World::load(&w.save().unwrap()).unwrap();
        let river = |w: &World| {
            let mut out = Vec::new();
            w.land.write_river(&mut out);
            out
        };
        assert_eq!(river(&w), river(&back));
        assert_eq!(river(&w).is_empty(), kind == MapKind::Flat);
        assert_eq!(
            (w.state_hash(), w.land.edges()),
            (back.state_hash(), back.land.edges())
        );
    }
}
