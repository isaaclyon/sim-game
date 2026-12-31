//! The land past the map's edge (ADR 0103): what the generator made there in the same run as the map.
//! Nobody builds on it, but it is the sim's, so a road may one day be laid over it.

use super::LAND_CELL;
use super::canvas::dist;
use super::river::ease;
use super::terrain::{Frame, Path, Sea, Stream};
use crate::geometry::{Point, lerp, project};

/// Heights over the map and some way round it.
pub(crate) struct Layer {
    pub frame: Frame,
    /// Decimetres above the plain, water as the plain itself. A layer comes evenly down to the one
    /// round it at its edge, so the finest layer that holds a point has the whole answer.
    pub heights: Vec<i16>,
}

pub(crate) struct Beyond {
    /// From the widest and coarsest to the finest.
    layers: Vec<Layer>,
    rivers: Vec<Path>,
    seas: Vec<Sea>,
    /// On the map and past it.
    streams: Vec<Stream>,
}

/// Cells over which a layer comes down to the one round it.
const EVEN: f32 = 60.0;

impl Beyond {
    /// `layers` as they were made, in metres, each inside the one before.
    pub(super) fn new(
        map: &Frame,
        made: Vec<(Frame, Vec<f32>)>,
        rivers: Vec<Path>,
        seas: Vec<Sea>,
        streams: Vec<Stream>,
    ) -> Self {
        let mut done: Vec<(Frame, Vec<f32>)> = Vec::new();
        for (f, mut heights) in made {
            if let Some((wide, outer)) = done.last() {
                let far = f.far();
                let margin = (map.x0 - f.x0).min(EVEN * f.cell);
                for (k, h) in heights.iter_mut().enumerate() {
                    let p = f.at(k);
                    let within = (p.0 - f.x0)
                        .min(far.0 - p.0)
                        .min(p.1 - f.y0)
                        .min(far.1 - p.1);
                    if within < margin {
                        // Straight lines would carry the steps of a narrow valley on the wide grid over.
                        let round = wide.smooth(outer, p);
                        *h = round + (*h - round) * ease(within, 0.0, margin);
                    }
                }
            }
            done.push((f, heights));
        }
        let layers = (done.into_iter())
            .map(|(frame, heights)| Layer {
                frame,
                heights: (heights.iter())
                    .map(|h| (h * 10.0).round().clamp(0.0, 32_000.0) as i16)
                    .collect(),
            })
            .collect();
        Self {
            layers,
            rivers,
            seas,
            streams,
        }
    }

    /// Metres above the plain at a point past the map; 0 over water, and past the last layer the
    /// height at its edge. Evened out, but for the finest grid, whose points are the map's: a valley that
    /// crosses a wider one at a slant would have steps in its sides.
    pub fn height(&self, p: Point) -> f32 {
        let last = self.layers.len() - 1;
        let n = (self.layers.iter())
            .rposition(|l| l.frame.holds(p))
            .unwrap_or(0);
        let Layer { frame, heights } = &self.layers[n];
        let high = if n == last {
            frame.sample(heights, p)
        } else {
            frame.smooth(heights, p)
        };
        high / 10.0
    }

    /// Whether a point past the map is within `near` metres of a river or the sea, or in it.
    pub fn wet(&self, p: Point, near: f32) -> bool {
        let close = |line: &[Point], within: f32| {
            line.windows(2)
                .any(|w| dist(lerp(w[0], w[1], project(w[0], w[1], p)), p) <= within)
        };
        self.rivers.iter().any(|r| close(&r.line, r.half + near))
            || self.seas.iter().any(|s| {
                crate::poly::contains(&s.ring, p) || s.shores.iter().any(|line| close(line, near))
            })
    }

    /// `[x0, y0, cell, cols, rows]` per layer, the widest first.
    pub fn write_frames(&self, out: &mut Vec<f32>) {
        for Layer { frame: f, .. } in &self.layers {
            out.extend([f.x0, f.y0, f.cell, f.cols as f32, f.rows as f32]);
        }
    }

    /// Every height, layer by layer and row by row, in decimetres.
    pub fn write_heights(&self, out: &mut Vec<i16>) {
        for layer in &self.layers {
            out.extend(&layer.heights);
        }
    }

    pub fn streams(&self) -> impl Iterator<Item = &[(Point, f32)]> {
        self.streams.iter().map(|s| &s.line[..])
    }

    /// `[n, x0, y0, half0, …]` per stream from its source down: points, and half its width at each.
    pub fn write_streams(&self, out: &mut Vec<f32>) {
        for stream in &self.streams {
            out.push(stream.line.len() as f32);
            out.extend(stream.line.iter().flat_map(|&(p, half)| [p.0, p.1, half]));
        }
    }

    /// The water past the map: `[half, n, x0, y0, …]` per river, its middle from the map's edge
    /// outwards and half its width; then for each sea `[-1, n, …]` with the ring round it, and
    /// `[-2, n, …]` twice with its shores from the map's edge outwards, the first with the sea on
    /// its left.
    pub fn write_water(&self, out: &mut Vec<f32>) {
        let mut line = |tag: f32, points: &[Point]| {
            out.extend([tag, points.len() as f32]);
            out.extend(points.iter().flat_map(|p| [p.0, p.1]));
        };
        for river in &self.rivers {
            line(river.half, &river.line);
        }
        for sea in &self.seas {
            line(-1.0, &sea.ring);
            line(-2.0, &sea.shores[0]);
            line(-2.0, &sea.shores[1]);
        }
    }
}

/// The map's own grid.
pub(super) fn map_frame(x0: f32, y0: f32, cols: u32, rows: u32) -> Frame {
    Frame {
        x0,
        y0,
        cell: LAND_CELL,
        cols: cols as usize,
        rows: rows as usize,
    }
}
