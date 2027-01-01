use super::*;
const LIMIT: usize = 2048;
impl World {
    fn prepare(&self, p: Point) -> Option<Field> {
        if !p.0.is_finite() || !p.1.is_finite() || self.land.off_map(p) {
            return None;
        }
        let old = self
            .farms
            .fields
            .iter()
            .find(|f| poly::contains(&f.plot, p));
        if old.is_some_and(|f| f.ready.is_some()) {
            return None;
        }
        let at = |x: f32| (x / 80.).floor() * 80.;
        let (x, y) = (at(p.0), at(p.1));
        let plot = old.map_or(
            [(x, y), (x + 80., y), (x + 80., y + 80.), (x, y + 80.)],
            |f| f.plot,
        );
        let m = middle(plot);
        let inner = plot.map(|p| lerp(p, m, 0.001));
        if old.is_none()
            && (self.farms.fields.len() >= LIMIT
                || self.farms.fields.iter().any(|f| {
                    (0..4).any(|k| segment_hits_ring(inner[k], inner[(k + 1) % 4], &f.plot))
                        || poly::contains(&inner, middle(f.plot))
                }))
        {
            return None;
        }
        if self.field_taken(plot)
            || self.land.blocked_ring(&plot)
            || plot.into_iter().chain([m]).any(|p| {
                self.land.off_map(p)
                    || self.land.slope(p) > 0.12
                    || self.pollution_at(p.0, p.1).is_none_or(|v| v.ground > 0.1)
            })
        {
            return None;
        }
        let fertility = old.map_or_else(|| self.soil(m), |f| f.fertility);
        let ready =
            Some(self.tick_count() + self.secs_to_ticks(60. + 3. * (100 - fertility) as f32));
        Some(Field {
            plot,
            ready,
            protected: false,
            barn: None,
            fertility,
        })
    }
    fn picked(&self, path: &[Point]) -> Vec<usize> {
        self.farms
            .fields
            .iter()
            .enumerate()
            .filter(|(_, f)| {
                path.first().is_some_and(|&p| poly::contains(&f.plot, p))
                    || path
                        .windows(2)
                        .any(|w| segment_hits_ring(w[0], w[1], &f.plot))
            })
            .map(|(i, _)| i)
            .collect()
    }
    pub(in crate::world) fn protected_field(&self, c: u32) -> bool {
        self.farms
            .fields
            .iter()
            .any(|f| f.protected && poly::contains(&f.plot, self.zones.centre(c)))
    }
    /// A click prepares one plot. Dragging outlines a rectangle of whole plots;
    /// limit a drag to 64 plots rather than walk the whole map.
    fn clearing(&self, path: &[Point]) -> Vec<Field> {
        let Some(&a) = path.first() else {
            return vec![];
        };
        let b = *path.last().unwrap();
        if [a, b]
            .iter()
            .any(|&(x, y)| !x.is_finite() || !y.is_finite() || self.land.off_map((x, y)))
        {
            return vec![];
        }
        let steps = |a: f32, b: f32| ((a / 80.).floor() - (b / 80.).floor()).abs() as usize;
        let (nx, ny) = (steps(a.0, b.0), steps(a.1, b.1));
        if nx >= 64 || ny >= 64 || (nx + 1) * (ny + 1) > 64 {
            return vec![];
        }
        let mut out = Vec::new();
        for i in 0..=nx {
            for j in 0..=ny {
                let p = (a.0.min(b.0) + 80. * i as f32, a.1.min(b.1) + 80. * j as f32);
                if let Some(f) = self.prepare(p)
                    && !out.iter().any(|g: &Field| g.plot == f.plot)
                {
                    out.push(f);
                }
            }
        }
        if self.farms.fields.len() + out.len() > LIMIT {
            return vec![];
        }
        out
    }
    /// Work, prepare, toggle protection or retire. Retiring leaves the soil prepared.
    pub(in crate::world) fn farm(&mut self, action: u8, path: &[Point]) -> bool {
        if path.is_empty()
            || path.len() > 4096
            || path.iter().any(|&(x, y)| !x.is_finite() || !y.is_finite())
        {
            return false;
        }
        if action == 1 {
            let fields = self.clearing(path);
            let cost = fields.iter().map(price).sum();
            if fields.is_empty() || !self.can_afford(cost) {
                return false;
            }
            self.treasury.balance -= cost;
            for field in fields {
                if let Some(old) = self.farms.fields.iter_mut().find(|f| f.plot == field.plot) {
                    *old = field;
                } else {
                    self.farms.fields.push(field);
                }
            }
            return true;
        }
        let mut picked = self.picked(path);
        let mut changed = false;
        loop {
            let before = picked.len();
            picked.retain(|&i| {
                let f = &mut self.farms.fields[i];
                match action {
                    0 if f.ready.is_some_and(|t| t <= self.totals.tick) && f.barn.is_none() => {
                        if !self.open_field(i) {
                            return true;
                        }
                    }
                    2 if f.ready.is_some() => f.protected = !f.protected,
                    3 if !f.protected && f.barn.is_some() => f.barn = None,
                    _ => return false,
                }
                changed = true;
                false
            });
            if picked.is_empty() || before == picked.len() {
                break;
            }
        }
        if changed && action == 3 {
            self.close_empty();
        }
        changed
    }
    /// [cost (-1 refused, -2 unaffordable), fertility, seconds, then 4 corners per field].
    pub fn farm_preview(&self, action: u8, path: &[Point]) -> Vec<f32> {
        let mut out = vec![-1., 0., 0.];
        if action == 1 {
            let fields = self.clearing(path);
            let cost = fields.iter().map(price).sum();
            if !fields.is_empty() {
                out[0] = if self.can_afford(cost) {
                    cost as f32
                } else {
                    -2.
                };
            }
            for f in &fields {
                out[1] += f.fertility as f32 / fields.len() as f32;
                out[2] = f32::max(
                    out[2],
                    (f.ready.unwrap() - self.tick_count()) as f32 * self.cfg.dt,
                );
                out.extend(f.plot.into_iter().flat_map(|p| [p.0, p.1]));
            }
        } else {
            for i in self.picked(path) {
                let f = &self.farms.fields[i];
                if f.ready.is_some()
                    && match action {
                        0 => {
                            f.ready.unwrap() <= self.tick_count()
                                && f.barn.is_none()
                                && (self
                                    .farms
                                    .fields
                                    .iter()
                                    .any(|g| g.barn.is_some() && touches(f.plot, g.plot))
                                    || self.yard(f.plot).is_some())
                        }
                        2 => true,
                        3 => f.barn.is_some() && !f.protected,
                        _ => false,
                    }
                {
                    out[0] = 0.;
                }
                out[1] = f.fertility as f32;
                out.extend(f.plot.into_iter().flat_map(|p| [p.0, p.1]));
            }
        }
        out
    }
}
fn price(f: &Field) -> i64 {
    500 + 20 * i64::from(100 - f.fertility)
}
