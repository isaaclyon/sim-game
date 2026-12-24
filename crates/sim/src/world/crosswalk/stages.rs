//! Crosswalks over roads with islands: a light for each stage (ADR 0094).

use super::lights::Light;
use super::*;

impl Site {
    /// One light per stage, from the left of lane `2k`.
    pub(super) fn lights(&self) -> impl Iterator<Item = &Light> {
        std::iter::once(&self.light).chain(&self.more)
    }

    pub(super) fn light_mut(&mut self, stage: usize) -> Option<&mut Light> {
        match stage.checked_sub(1) {
            None => Some(&mut self.light),
            Some(k) => self.more.get_mut(k),
        }
    }
}

impl Crosswalks {
    /// The lights of each site past its first, for a save.
    pub(super) fn more(&self) -> Vec<&[Light]> {
        self.sites.iter().map(|s| s.more.as_slice()).collect()
    }

    /// The crosswalks of `road` and how far along it they are.
    pub(in crate::world) fn marks(&self, road: RoadId) -> impl Iterator<Item = (Point, f32)> + '_ {
        (self.sites.iter())
            .filter(move |s| s.road == road)
            .map(|s| (s.on, s.at))
    }

    /// The road of the crosswalk at `on`, and how far along.
    pub(in crate::world) fn place(&self, on: Point) -> Option<(RoadId, f32)> {
        let s = self.sites.iter().find(|s| s.on == on)?;
        Some((s.road, s.at))
    }

    /// Whether someone may start over stage `k` of the crosswalk at `on`; presses the button if not.
    pub(in crate::world) fn ask(&mut self, on: Point, k: usize) -> bool {
        let site = self.sites.iter_mut().find(|s| s.on == on);
        let Some(light) = site.and_then(|s| s.light_mut(k)) else {
            return true; // Gone with an edit.
        };
        let walk = light.walk();
        if !walk {
            light.press();
        }
        walk
    }
}

impl World {
    /// As many lights as the roads have stages, after an edit.
    pub(super) fn fit_stage_lights(&mut self) {
        for i in 0..self.crosswalks.sites.len() {
            let stages = self.stages(2 * self.crosswalks.sites[i].road).len();
            self.crosswalks.sites[i]
                .more
                .resize_with(stages - 1, Light::default);
        }
    }

    pub(in crate::world) fn stage_lights(&self) -> Vec<&[Light]> {
        self.crosswalks.more()
    }

    /// Puts back what `stage_lights` gave; without any, as in older saves, they start afresh.
    pub(in crate::world) fn restore_stage_lights(
        &mut self,
        lights: Vec<Vec<Light>>,
    ) -> crate::check::Check {
        let sites = &mut self.crosswalks.sites;
        crate::check::ensure(
            lights.is_empty() || lights.len() == sites.len(),
            "crosswalk stages",
        )?;
        for (site, more) in sites.iter_mut().zip(lights) {
            site.more = more;
        }
        let known = |s: &Site| self.roads.is_road_active(s.road);
        crate::check::ensure(self.crosswalks.sites.iter().all(known), "crosswalk roads")?;
        let lit = |s: &Site| s.lights().all(Light::valid);
        crate::check::ensure(self.crosswalks.sites.iter().all(lit), "crosswalk lights")?;
        self.fit_stage_lights();
        Ok(())
    }
}
