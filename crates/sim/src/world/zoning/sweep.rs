//! Zoning by whole blocks, street sides or lots, along the path of a click or drag (ADR 0083).
//! The preview and the command pick with the same `World::swept`, so what is highlighted is
//! what changes.

use std::collections::{BTreeMap, BTreeSet};

use super::{Scope, World, alleys};
use crate::block::{Blocks, CutSite, Front, Rect, union};
use crate::building::{BuildingId, NO_LOT};
use crate::geometry::{Point, dist, lerp};
use crate::lot::Lots;
use crate::lot::clearance::Streets;
use crate::poly;
use crate::zone::{Pick, Zone};

/// Metres between the points of a path that are looked at: half a zone cell, so nothing wide
/// enough to zone is skipped however fast the drag.
const STEP: f32 = 4.0;
/// Points looked at on one stretch of a path at most; no map is wider.
const MOST_STEPS: f32 = 10_000.0;

/// What a path picks.
#[derive(Default)]
struct Swept {
    /// Bounds of the blocks it is in.
    rect: Option<Rect>,
    /// Zone cells, ascending.
    cells: Vec<u32>,
    outlines: Vec<Vec<Point>>,
}

impl World {
    /// `Command::ZoneSweep`.
    pub(in crate::world) fn zone_sweep(&mut self, pick: Pick, path: &[Point], zone: Zone) -> bool {
        let mut swept = self.swept(pick, path);
        swept.cells.retain(|c| !self.protected_field(*c));
        let now = |c: &u32| self.zones.zone(*c);
        let mut to: BTreeMap<Zone, Vec<u32>> = BTreeMap::new();
        for c in &swept.cells {
            to.entry(now(c).after(zone)).or_default().push(*c);
        }
        let mut changed: Vec<u32> = (to.iter())
            .flat_map(|(&zone, cells)| self.zones.set(cells, zone))
            .collect();
        changed.sort_unstable();
        let (Some(rect), false) = (swept.rect, changed.is_empty()) else {
            return false;
        };
        self.after_zoning(rect, &changed);
        true
    }

    /// The blocks a click or drag along `path` passes over, as `Pick::Block` picks them.
    pub(in crate::world) fn blocks_along(&mut self, path: &[Point]) -> BTreeSet<usize> {
        if path.iter().any(|p| !p.0.is_finite() || !p.1.is_finite()) {
            return BTreeSet::new();
        }
        self.refresh_blocks();
        let streets = Streets::near(&self.roads, bounds(path));
        (along(path).enumerate())
            .filter(|&(k, p)| k == 0 || !streets.cover(p))
            .filter_map(|(_, p)| self.blocks.at(p))
            .collect()
    }

    fn swept(&mut self, pick: Pick, path: &[Point]) -> Swept {
        let mut out = Swept::default();
        if path.iter().any(|p| !p.0.is_finite() || !p.1.is_finite()) {
            return out;
        }
        if pick == Pick::Area {
            if let (Some(a), Some(b)) = (path.first(), path.last()) {
                let rect = [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)];
                out.rect = Some(rect);
                (out.cells).extend(self.zones.cells_in(rect));
                (out.cells).retain(|&c| !self.land.unbuildable(self.zones.centre(c)));
                let [x0, y0, x1, y1] = rect;
                out.outlines
                    .push(vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)]);
            }
            return out;
        }
        self.refresh_blocks();
        let streets = Streets::near(&self.roads, bounds(path));
        // The picks in each block: none in particular for whole blocks, else its units.
        let mut picked: BTreeMap<usize, (Vec<Unit>, BTreeSet<usize>)> = BTreeMap::new();
        for (k, p) in along(path).enumerate() {
            let Some(b) = self.blocks.at(p) else {
                continue;
            };
            // A click on the road picks what is beside it. A drag passes over roads: following
            // one must not pick both its sides.
            let first = k == 0;
            if !first && streets.cover(p) {
                continue;
            }
            if pick == Pick::Block {
                picked.entry(b).or_default();
                continue;
            }
            let site = CutSite {
                zones: &self.zones,
                land: &self.land,
                lots: &self.lots,
                seed: self.cfg.seed,
            };
            self.blocks.survey(b, site);
            let Some(front) = self.blocks.ground(b).front_at(p, first) else {
                continue;
            };
            let (units, chosen) = picked
                .entry(b)
                .or_insert_with(|| (units(&self.blocks, b, &self.lots), BTreeSet::new()));
            let Some(at) = units.iter().position(|u| u.fronts.contains(&front)) else {
                continue;
            };
            if pick == Pick::Lot {
                chosen.insert(at);
            } else if !chosen.contains(&at) {
                let side = units[at].side;
                chosen.extend((0..units.len()).filter(|&u| units[u].side == side));
            }
        }
        for (&b, (units, chosen)) in &picked {
            let br = self.blocks.rect(b);
            out.rect = Some(out.rect.map_or(br, |r| union(r, br)));
            if pick == Pick::Block {
                let site = CutSite {
                    zones: &self.zones,
                    land: &self.land,
                    lots: &self.lots,
                    seed: self.cfg.seed,
                };
                self.blocks.survey(b, site);
                (out.cells).extend(self.blocks.ground(b).cells.iter().map(|c| c.index));
                out.outlines.push(self.blocks.outline(b).to_vec());
            }
            // One outline round a whole side, or round each lot.
            let mut shapes: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
            for &u in chosen {
                let unit = &units[u];
                out.cells.extend(&unit.cells);
                if pick == Pick::Side {
                    out.cells.extend(&unit.beyond);
                }
                let shape = if pick == Pick::Side {
                    unit.side as usize
                } else {
                    u
                };
                shapes.entry(shape).or_default().extend(&unit.fronts);
            }
            let fronts = &self.blocks.ground(b).fronts;
            out.outlines
                .extend(shapes.values().flat_map(|of| outlines(fronts, of)));
        }
        out.cells.sort_unstable();
        out.cells.dedup();
        out
    }

    /// Writes what `Command::ZoneSweep` would do now, changing nothing: five counts, then five
    /// lists of that many floats. Outlines `[n, x0, y0, …]` of what is picked; the ground in
    /// sight that changes, `[x0, y0, x1, y1, zone]` per run of cells with the zone it has now; footprints
    /// `[height, n, x0, y0, …]` of buildings that would empty and close (ADR 0023); footprints of
    /// buildings that an alley cut through the block would demolish at once; and those alleys,
    /// `[ax, ay, bx, by]` each. All empty for a zone the era has not unlocked.
    pub fn write_zone_preview(
        &mut self,
        pick: Pick,
        path: &[Point],
        zone: Zone,
        out: &mut Vec<f32>,
    ) {
        out.clear();
        out.extend([0.0; 5]);
        if !self.allows_zone(zone) {
            return;
        }
        let mut swept = self.swept(pick, path);
        swept.cells.retain(|c| !self.protected_field(*c));
        let mut changed = swept.cells;
        changed.retain(|&c| self.zones.zone(c) != self.zones.zone(c).after(zone));
        let mut put = |k: usize, list: Vec<f32>| {
            out[k] = list.len() as f32;
            out.extend(list);
        };
        let rings = |rings: &mut dyn Iterator<Item = &[Point]>| {
            let mut list = Vec::new();
            for ring in rings {
                list.push(ring.len() as f32);
                list.extend(ring.iter().flat_map(|p| [p.0, p.1]));
            }
            list
        };
        // Paint under a road counts once the road narrows, but is not seen (ADR 0079).
        let streets = Streets::near(&self.roads, swept.rect.unwrap_or_default());
        let outlines = if pick != Pick::Area {
            swept
                .outlines
                .iter()
                .flat_map(|o| streets.clip(o))
                .collect()
        } else {
            swept.outlines
        };
        put(0, rings(&mut outlines.iter().map(Vec::as_slice)));
        let mut seen = changed.clone();
        seen.retain(|&c| !streets.cover(self.zones.centre(c)));
        put(1, self.zones.runs(&seen));
        let (gone, roads) = match swept.rect {
            Some(rect) if !changed.is_empty() => self.foresee_alleys(rect, &changed, zone),
            _ => Default::default(),
        };
        let mut closing = self.would_close(&changed, |c| self.zones.zone(c).after(zone));
        closing.retain(|b| !gone.contains(b));
        for (k, list) in [closing, gone].into_iter().enumerate() {
            let mut out = Vec::new();
            for b in list {
                out.push(self.buildings.height[b as usize]);
                out.extend(rings(&mut [self.buildings.footprint(b)].into_iter()));
            }
            put(2 + k, out);
        }
        put(4, roads);
    }

    /// Buildings that start closing once each of `cells`, ascending, has the zone `to` gives it.
    pub(in crate::world) fn would_close(
        &self,
        cells: &[u32],
        to: impl Fn(u32) -> Zone,
    ) -> Vec<BuildingId> {
        let lots: BTreeSet<_> = cells.iter().filter_map(|&c| self.lots.owner(c)).collect();
        let mut out: Vec<BuildingId> = lots
            .into_iter()
            .filter_map(|lot| Some((lot, self.buildings.on_lot(lot)?)))
            .filter(|&(lot, b)| {
                let now = |c| match cells.binary_search(&c) {
                    Ok(_) => to(c),
                    Err(_) => self.zones.zone(c),
                };
                let zone = self.lots.zone_by(lot, now);
                !zone.keeps(self.buildings.zone[b as usize])
                    && !self.building_closing(b)
                    && !self.buildings.switches_tower(b, zone)
            })
            .map(|(_, b)| b)
            .collect();
        out.sort_unstable();
        out
    }

    /// The buildings that go at once and the roads that come, `[ax, ay, bx, by]` each, if
    /// making `changed` cells `zone` has a block cut open. Works on copies, only when a block
    /// has zoned ground out of reach, which is rare.
    fn foresee_alleys(
        &self,
        rect: Rect,
        changed: &[u32],
        zone: Zone,
    ) -> (Vec<BuildingId>, Vec<f32>) {
        let mut zones = self.zones.clone();
        zones.set(changed, zone);
        let mut roads = self.roads.clone();
        let mut blocks = Blocks::find(&roads);
        let mut split = Vec::new();
        let hears = |road, _| split.push(road);
        let cuts = alleys::cut(
            &mut roads,
            &mut blocks,
            &zones,
            (&self.land, &self.sites(), &self.crosswalks),
            rect,
            changed,
            hears,
        );
        let lines = (cuts.roads.iter())
            .flat_map(|s| [s.a.0, s.a.1, s.b.0, s.b.1])
            .collect();
        if cuts.divided.is_empty() || self.lots.is_empty() {
            return (Vec::new(), lines);
        }
        let mut lots: Lots = self.lots.clone();
        super::follow_splits(&mut lots, &blocks, &split);
        let seed = self.cfg.seed;
        let scope = Scope::Inside(&cuts.divided);
        let built = self.buildings.clear_of(&roads);
        super::recut(
            &mut lots,
            &blocks,
            &zones,
            &self.land,
            seed,
            scope,
            Some(&built),
        );
        let gone = (self.buildings.active_buildings()).filter(|&b| {
            let lot = self.buildings.lot[b as usize];
            lot != NO_LOT && !lots.active[lot as usize]
        });
        (gone.collect(), lines)
    }
}

fn bounds(path: &[Point]) -> Rect {
    path.iter()
        .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, &(x, y)| {
            [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)]
        })
}

/// The path's first point, then points at most `STEP` apart to its end.
fn along(path: &[Point]) -> impl Iterator<Item = Point> + '_ {
    let steps = path.windows(2).flat_map(|w| {
        let n = (dist(w[0], w[1]) / STEP).ceil().min(MOST_STEPS) as u32;
        (1..=n).map(move |k| lerp(w[0], w[1], k as f32 / n as f32))
    });
    path.first().copied().into_iter().chain(steps)
}

/// Strips zoned together, because a standing lot spans them, with every cell of those lots.
struct Unit {
    side: u32,
    fronts: Vec<usize>,
    cells: Vec<u32>,
    /// See `Front::beyond`.
    beyond: Vec<u32>,
}

/// The edges of the strips `of`, taken together.
fn outlines(fronts: &[Front], of: &[usize]) -> Vec<Vec<Point>> {
    if let [one] = of {
        return vec![fronts[*one].outline.clone()];
    }
    let rings: Vec<_> = (of.iter())
        .map(|&f| poly::ring(fronts[f].outline.iter().copied()))
        .collect();
    poly::union(&rings, &[])
        .into_iter()
        .filter_map(|area| Some(area.first()?.iter().map(|&p| poly::to_point(p)).collect()))
        .collect()
}

/// Block `b`'s strips, in order, those sharing a lot in one unit.
fn units(blocks: &Blocks, b: usize, lots: &Lots) -> Vec<Unit> {
    let fronts = &blocks.ground(b).fronts;
    let mut unit_of: Vec<usize> = (0..fronts.len()).collect();
    let mut first: BTreeMap<u32, usize> = BTreeMap::new();
    for (f, front) in fronts.iter().enumerate() {
        for lot in front.cells.iter().filter_map(|&c| lots.owner(c)) {
            let (to, from) = (unit_of[*first.entry(lot).or_insert(f)], unit_of[f]);
            if to != from {
                let (low, high) = (to.min(from), to.max(from));
                unit_of
                    .iter_mut()
                    .filter(|u| **u == high)
                    .for_each(|u| *u = low);
            }
        }
    }
    let mut units: BTreeMap<usize, Unit> = BTreeMap::new();
    for (f, front) in fronts.iter().enumerate() {
        let unit = units.entry(unit_of[f]).or_insert_with(|| Unit {
            side: front.side,
            fronts: Vec::new(),
            cells: Vec::new(),
            beyond: Vec::new(),
        });
        unit.fronts.push(f);
        unit.cells.extend(&front.cells);
        unit.beyond.extend(&front.beyond);
    }
    for (&lot, &f) in &first {
        if let Some(unit) = units.get_mut(&unit_of[f]) {
            unit.cells.extend(lots.cells(lot));
        }
    }
    units.into_values().collect()
}
