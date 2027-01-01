//! Only the sources are gathered globally. Spread and decay run on 512 m squares,
//! independent of the camera. A square reads across its edges, but writes only its own cells.
use super::*;

const SIDE: usize = 16;

pub(super) struct Active {
    cols: usize,
    across: usize,
    tiles: Vec<bool>,
}

impl Active {
    pub(super) fn new(cols: usize, rows: usize) -> Self {
        let across = cols.div_ceil(SIDE);
        Self {
            cols,
            across,
            tiles: vec![false; across * rows.div_ceil(SIDE)],
        }
    }

    fn wake(&mut self, cell: usize, radius: usize) {
        let (x, y) = (cell % self.cols, cell / self.cols);
        let last = self.tiles.len() / self.across - 1;
        for row in y.saturating_sub(radius) / SIDE..=((y + radius) / SIDE).min(last) {
            for col in x.saturating_sub(radius) / SIDE..=((x + radius) / SIDE).min(self.across - 1)
            {
                self.tiles[row * self.across + col] = true;
            }
        }
    }
}

impl Sources {
    pub(crate) fn emit(&mut self, cell: usize, air: f32, noise: f32) {
        self.air[cell] += air;
        self.noise[cell] += noise;
        self.active.wake(cell, AIR_RADIUS.max(NOISE_RADIUS));
    }

    pub(crate) fn deposit(&mut self, cell: usize, source: GroundSource) {
        self.ground[cell] = self.ground[cell].max(source);
        self.active.wake(cell, 0);
    }
}

#[derive(Default, Clone)]
pub(super) struct Cache {
    /// Revisit a removed source once to clear it, or longer while the soil recovers.
    revisit: Vec<bool>,
    /// Schools, parks, shops and scenery can change value even where there is no pollution.
    boost: Vec<f32>,
}

fn towards(ground: u16, source: GroundSource) -> u16 {
    let target = match source {
        GroundSource::Under => GROUND_MAX,
        GroundSource::Beside => GROUND_MAX / 2,
        GroundSource::None => 0,
    };
    if ground < target {
        ground.saturating_add(GROUND_RISE).min(target)
    } else {
        ground.saturating_sub(GROUND_FALL).max(target)
    }
}

impl Pollution {
    pub(super) fn refresh(&mut self, src: &Sources, advance: bool) -> bool {
        let mut changed = false;
        let (cols, rows) = (self.cols as usize, self.rows as usize);
        // Only consecutive clock updates can assume we saw every ground change.
        // An explicit derive must also rebuild values from newly supplied ground.
        let rebuild = !advance || self.cache.boost.is_empty();
        self.cache.revisit.resize(src.active.tiles.len(), true);
        for (tile, &active) in src.active.tiles.iter().enumerate() {
            let left = tile % src.active.across * SIDE;
            let top = tile / src.active.across * SIDE;
            let xs = left..(left + SIDE).min(cols);
            let ys = top..(top + SIDE).min(rows);
            if !active
                && !rebuild
                && !self.cache.revisit[tile]
                && ys.clone().all(|y| {
                    let range = y * cols + left..y * cols + xs.end;
                    src.boost[range.clone()] == self.cache.boost[range]
                })
            {
                continue;
            }
            let spread = |values: &[f32], radius| {
                active.then(|| field::window(values, cols, xs.clone(), ys.clone(), radius))
            };
            let air = spread(&src.air, AIR_RADIUS);
            let noise = spread(&src.noise, NOISE_RADIUS);
            let mut revisit = active;
            for y in ys {
                for x in xs.clone() {
                    let c = y * cols + x;
                    let g = &mut self.ground[c];
                    if advance {
                        let next = towards(*g, src.ground[c]);
                        changed |= next >> 8 != *g >> 8;
                        *g = next;
                    }
                    revisit |= *g != 0;
                    let i = (y - top) * xs.len() + x - left;
                    let a = air.as_ref().map_or(0, |v| byte(v[i] / AIR_FULL));
                    let n = noise.as_ref().map_or(0, |v| byte(v[i] / NOISE_FULL));
                    let ground = unit((*g >> 8) as u8);
                    let harm =
                        AIR_WEIGHT * unit(a) + NOISE_WEIGHT * unit(n) + GROUND_WEIGHT * ground;
                    let land = byte(LAND_BASE - harm + src.boost[c]);
                    changed |= a != self.air[c] || n != self.noise[c] || land != self.land[c];
                    self.air[c] = a;
                    self.noise[c] = n;
                    self.land[c] = land;
                }
            }
            self.cache.revisit[tile] = revisit;
        }
        self.cache.boost.clone_from(&src.boost);
        changed
    }
}
