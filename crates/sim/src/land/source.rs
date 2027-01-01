//! What a map's land is made from, and making it (ADR 0103). A save holds only that, and makes the
//! land again.

use std::sync::{Arc, OnceLock};

use serde::{Deserialize, Serialize};

use super::beyond::{Beyond, map_frame};
use super::terrain::{self, Recipe};
use super::{Climate, Land, MapKind, MapSettings, custom, grid_size, kind};
use crate::block::Rect;
use crate::check::{Check, ensure};
use crate::geometry::Point;

/// The longest side a saved map may have, and how far from the origin it may lie, metres. The game's
/// new maps are 9.96 km a side. Making land takes time by its area, so a save must not ask for any size.
const MOST: f32 = 10_000.0;

/// What the generator is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    Kind { kind: MapKind, seed: u64 },
    Custom { settings: MapSettings, seed: u64 },
}

/// What a save holds of the land.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct SavedLand {
    source: Option<Source>,
    /// Tells land another version of the generator would make differently.
    pub(super) sum: u64,
}

impl SavedLand {
    /// Whether this is land the game could have made over `bounds`; ask before `Land::restore`.
    pub(crate) fn check(&self, bounds: Rect) -> Check {
        let Some(source) = self.source else {
            return Ok(());
        };
        let [x0, y0, x1, y1] = bounds;
        ensure(
            x0.abs() <= MOST && y0.abs() <= MOST && x1 - x0 <= MOST && y1 - y0 <= MOST,
            "map size",
        )?;
        match source {
            Source::Kind { .. } => Ok(()),
            Source::Custom { settings, .. } => {
                ensure(settings == settings.clamped(), "map settings")
            }
        }
    }
}

impl Source {
    fn seed(self) -> u64 {
        match self {
            Self::Kind { seed, .. } | Self::Custom { seed, .. } => seed,
        }
    }

    fn recipe(self) -> Recipe {
        match self {
            Self::Kind { kind, .. } => Recipe::of_kind(kind),
            Self::Custom { settings, .. } => Recipe::of_settings(&settings),
        }
    }
}

impl Land {
    /// The land of a kind of map, over at least `bounds`.
    pub(crate) fn new(kind: MapKind, seed: u64, bounds: Rect) -> Self {
        Self::made(Source::Kind { kind, seed }, bounds, false)
    }

    /// The land of a dynamic custom map (ADR 0102), over at least `bounds`.
    pub(crate) fn custom(settings: MapSettings, seed: u64, bounds: Rect) -> Self {
        let settings = settings.clamped();
        Self::made(Source::Custom { settings, seed }, bounds, false)
    }

    /// The land `source` makes. `rough` is for a picture: the same water, valleys and ridges in a
    /// quarter of the time, without the smaller ones.
    pub(crate) fn made(source: Source, bounds: Rect, rough: bool) -> Self {
        let [cols, rows] = grid_size(bounds);
        let (mut heights, climate) = match source {
            Source::Kind { kind, seed } => (
                kind::heights(kind, seed, bounds, cols, rows),
                Climate::TEMPERATE,
            ),
            Source::Custom { settings, seed } => (
                custom::heights(settings, seed, bounds, cols, rows),
                settings.climate(),
            ),
        };
        let beyond = OnceLock::new();
        let recipe = source.recipe();
        let map = map_frame(bounds[0], bounds[1], cols, rows);
        if !recipe.level {
            let made = terrain::raise(map, &mut heights, source.seed(), &recipe, rough);
            let _ = beyond.set(Arc::new(made));
        }
        let land = if heights.is_empty() {
            Self {
                around: Some(map),
                climate: climate.clamped(),
                ..Self::default()
            }
        } else {
            Self {
                around: Some(map),
                ..Self::of(bounds, cols, rows, heights, climate)
            }
        };
        Self {
            source: Some(source),
            beyond,
            ..land
        }
    }

    /// The land past the map; none if no source made it, as under the streets tests start with.
    fn beyond(&self) -> Option<&Beyond> {
        let (source, map) = self.source.zip(self.around)?;
        let made = self.beyond.get_or_init(|| {
            let mut heights = self.heights.clone();
            heights.resize(map.len(), 0);
            let recipe = source.recipe();
            Arc::new(terrain::raise(
                map,
                &mut heights,
                source.seed(),
                &recipe,
                false,
            ))
        });
        Some(made)
    }

    /// Metres above the plain at any point, on the map or past it, water counted as the plain.
    pub fn height_anywhere(&self, p: Point) -> f32 {
        match self.beyond() {
            Some(beyond) if !self.around.is_some_and(|map| map.holds(p)) => beyond.height(p),
            _ => self.height(p),
        }
    }

    /// Whether a point is in water, or past the map within `near` metres of it. On the map that is
    /// where a road needs a bridge.
    pub fn wet_anywhere(&self, p: Point, near: f32) -> bool {
        match self.beyond() {
            Some(beyond) if !self.around.is_some_and(|map| map.holds(p)) => beyond.wet(p, near),
            _ => self.needs_bridge(p),
        }
    }

    /// The land past the map for the page; see `Beyond::write_frames`. Empty if there is none.
    pub fn write_beyond_frames(&self, out: &mut Vec<f32>) {
        out.clear();
        self.beyond().inspect(|b| b.write_frames(out));
    }

    /// See `Beyond::write_heights`.
    pub fn write_beyond_heights(&self, out: &mut Vec<i16>) {
        out.clear();
        self.beyond().inspect(|b| b.write_heights(out));
    }

    /// See `Beyond::write_water`.
    pub fn write_beyond_water(&self, out: &mut Vec<f32>) {
        out.clear();
        self.beyond().inspect(|b| b.write_water(out));
    }

    /// The streams on the map and past it (ADR 0105), which are only for looks; see
    /// `Beyond::write_streams`.
    pub fn write_streams(&self, out: &mut Vec<f32>) {
        out.clear();
        self.beyond().inspect(|b| b.write_streams(out));
    }

    /// The same as lines, each point with half the width there.
    pub(crate) fn streams(&self) -> impl Iterator<Item = &[(Point, f32)]> {
        self.beyond().into_iter().flat_map(Beyond::streams)
    }

    pub(crate) fn saved(&self) -> SavedLand {
        SavedLand {
            source: self.source,
            sum: self.sum(),
        }
    }

    /// The land `saved` stands for, over a map of `bounds`; nothing if this build's generator makes
    /// it differently. Only for land that passed its `check`: this makes whatever it is asked for.
    pub(crate) fn restore(saved: &SavedLand, bounds: Rect) -> Option<Self> {
        let land = match saved.source {
            Some(source) => Self::made(source, bounds, false),
            None => Self::default(),
        };
        (land.sum() == saved.sum).then_some(land)
    }

    /// FNV-1a over the grid and every height.
    fn sum(&self) -> u64 {
        let mut sum = 0xcbf2_9ce4_8422_2325u64;
        let mut add = |v: u64| sum = (sum ^ v).wrapping_mul(0x0000_0100_0000_01b3);
        add(self.cols.into());
        add(self.rows.into());
        self.hash_into(&mut add);
        sum
    }
}
