//! Street grids made from nothing, for tests and benchmarks.

use super::{RoadClass, RoadNetwork};
use crate::rng::Rng;

impl RoadNetwork {
    /// A perfect `cols` × `rows` lattice of junctions `spacing` apart: every street present,
    /// no jitter, no avenues. The cleanest case for traffic and lots.
    pub fn generate_lattice(cols: u32, rows: u32, spacing: f32) -> Self {
        let mut net = Self::default();
        for r in 0..rows {
            for c in 0..cols {
                net.add_node(c as f32 * spacing, r as f32 * spacing);
            }
        }
        for r in 0..rows {
            for c in 0..cols {
                let id = r * cols + c;
                if c + 1 < cols {
                    net.add_road(id, id + 1, RoadClass::Street);
                }
                if r + 1 < rows {
                    net.add_road(id, id + cols, RoadClass::Street);
                }
            }
        }
        net.rebuild_adjacency();
        net
    }

    /// Jittered grid with some streets removed, so it reads as a town rather than a lattice.
    /// Every fifth row and column is a main road (an avenue), which long trips ride.
    pub fn generate_grid(cols: u32, rows: u32, spacing: f32, rng: &mut Rng) -> Self {
        const DROP_CHANCE: f32 = 0.12;
        let mut net = Self::default();
        let jitter = spacing * 0.25;
        for r in 0..rows {
            for c in 0..cols {
                let x = c as f32 * spacing + rng.range(-jitter, jitter);
                let y = r as f32 * spacing + rng.range(-jitter, jitter);
                net.add_node(x, y);
            }
        }
        let id = |c: u32, r: u32| r * cols + c;
        let is_avenue = |i: u32| i.is_multiple_of(5);
        let class = |i: u32| {
            if is_avenue(i) {
                RoadClass::Main
            } else {
                RoadClass::Street
            }
        };
        for r in 0..rows {
            for c in 0..cols {
                if c + 1 < cols && (is_avenue(r) || rng.unit() > DROP_CHANCE) {
                    net.add_road(id(c, r), id(c + 1, r), class(r));
                }
                if r + 1 < rows && (is_avenue(c) || rng.unit() > DROP_CHANCE) {
                    net.add_road(id(c, r), id(c, r + 1), class(c));
                }
            }
        }
        net.rebuild_adjacency();
        net
    }
}
