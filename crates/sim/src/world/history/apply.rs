//! Undo and redo (ADR 0051): apply a step backwards or forwards as a new edit, all or nothing.

use super::{Capture, Record, Step, roads, zones};
use crate::block::union;
use crate::lot::Lots;
use crate::road::RoadNetwork;
use crate::world::zoning::{self, Scope};
use crate::world::{World, short_blocks};

/// Picks the zone records a reversed step keeps.
type Zoned = fn(&[Record]) -> Vec<Record>;

impl World {
    /// Takes back the newest undo step, refunding its cost. Refused when there is none or it
    /// no longer fits the map; the lists then stay as they are.
    pub(in crate::world) fn undo(&mut self) -> bool {
        let Some(step) = self.history.undo.last().cloned() else {
            return false;
        };
        let (capture, zoned) = self.before_step(&step);
        if !self.replay_step(&step.after, &step.before, false) {
            return false;
        }
        self.treasury.balance += step.cost;
        let seen = capture.diff(self);
        let h = &mut self.history;
        h.undo.pop();
        // Redo reverses what undo really did, even where a join or alley made it differ,
        // except on ground the player zoned: that goes back to what they made it.
        h.redo.push(Step {
            kind: step.kind,
            before: [seen.after, zoned(&step.before)].concat(),
            after: [seen.before, zoned(&step.after)].concat(),
            cost: step.cost,
        });
        h.chain_open = false;
        h.trim(true);
        self.relist_after(&step.after, &step.before);
        true
    }

    /// Makes the newest undone step again, charging its cost. Refused when there is none, it
    /// no longer fits the map, or the city cannot pay.
    pub(in crate::world) fn redo(&mut self) -> bool {
        let Some(step) = self.history.redo.last().cloned() else {
            return false;
        };
        if !self.can_afford(step.cost) {
            return false;
        }
        let (capture, zoned) = self.before_step(&step);
        if !self.replay_step(&step.before, &step.after, true) {
            return false;
        }
        self.treasury.balance -= step.cost;
        let seen = capture.diff(self);
        let h = &mut self.history;
        h.redo.pop();
        h.undo.push(Step {
            kind: step.kind,
            before: [seen.before, zoned(&step.before)].concat(),
            after: [seen.after, zoned(&step.after)].concat(),
            cost: step.cost,
        });
        h.chain_open = false;
        h.trim(false);
        self.relist_after(&step.before, &step.after);
        true
    }

    /// Puts the design that roads got back on the road board, where it left that for the other.
    fn relist_after(&mut self, was: &[Record], now: &[Record]) {
        let class = |records: &[Record]| {
            records.iter().find_map(|r| match r {
                Record::Road(road) => Some(road.class),
                _ => None,
            })
        };
        if let (Some(was), Some(now)) = (class(was), class(now)) {
            self.relist(was, now);
        }
    }

    /// The city before replaying `step`, and which zone records the reversed step keeps: those of
    /// the player's own zoning. What a piece unzones is seen each time instead, since other ground
    /// may have been zoned under it meanwhile.
    fn before_step(&self, step: &Step) -> (Capture, Zoned) {
        let mut capture = Capture::of(self);
        if zones::on_site(&step.before) || zones::on_site(&step.after) {
            capture.with_zones(self);
            return (capture, |_| Vec::new());
        }
        (capture, |list| zones::only(list).collect())
    }

    /// The roads once `remove` has gone and `restore` is back, or None if that would be refused
    /// now. Only a `redo` keeps roads off placed pieces (ADR 0085): undo puts back what stood
    /// there, and every step since is undone, so any piece there now stood there with the road.
    /// Changes nothing.
    pub(super) fn step_fits(
        &self,
        remove: &[Record],
        restore: &[Record],
        redo: bool,
        preview: Option<&mut Vec<f32>>,
    ) -> Option<RoadNetwork> {
        let going = self.find_pieces(remove)?;
        let mut net = self.roads.clone();
        roads::replay(&mut net, &self.land, remove, restore, &mut |_, _| {})?;
        if !self.pieces_fit(&net, &going, restore) {
            return None;
        }
        if redo {
            let blockers = roads::sites_covered(self.sites(), remove, restore)
                .or_short(|| short_blocks::after(&self.roads, &mut net));
            if !blockers.is_empty() {
                if let Some(out) = preview {
                    blockers.write(out);
                }
                return None;
            }
        }
        if let Some(out) = preview {
            let width = roads::cleared(&net, remove, restore);
            let recut = self.lots_after(remove, restore);
            let sites: Vec<_> = restore
                .iter()
                .copied()
                .filter_map(super::pieces::footprint)
                .collect();
            let lines: Vec<_> = restore
                .iter()
                .filter_map(|r| match *r {
                    Record::Line { a, b } => Some((a, b)),
                    _ => None,
                })
                .collect();
            self.write_losses(
                |ring| {
                    width.hits(ring)
                        || sites.iter().any(|site| site.hits_ring(ring))
                        || lines
                            .iter()
                            .any(|&(a, b)| crate::power::segment_hits_ring(a, b, ring))
                },
                |l| recut.as_ref().is_some_and(|lots| !lots.active[l as usize]),
                out,
            );
        }
        Some(net)
    }

    /// The lots there would be, when roads come and go; None if they are all kept. The step must
    /// fit.
    pub(super) fn lots_after(&self, remove: &[Record], restore: &[Record]) -> Option<Lots> {
        let only_class = roads::widths(remove, restore).only_class;
        let rect = roads::area(remove, restore)?;
        if only_class || self.lots.is_empty() {
            return None;
        }
        let zoning = zones::area(&self.zones, restore);
        let rect = zoning.map_or(rect, |r| union(r, rect));
        let mut net = self.roads.clone();
        roads::replay(&mut net, &self.land, remove, restore, &mut |_, _| {})?;
        net.rebuild_adjacency();
        let mut grid = self.zones.clone();
        zones::set(&mut grid, remove, restore);
        let mut lots = self.lots.clone();
        zoning::recut(
            &mut lots,
            &self.edited_blocks(&net, rect),
            &grid,
            &self.land,
            self.cfg.seed,
            Scope::Near(rect),
            Some(&self.buildings.clear_of(&net)),
        );
        Some(lots)
    }

    /// Removes `remove` and restores `restore`, then tidies up as the edits that placed them
    /// do. Refused, changing nothing, unless `step_fits`.
    fn replay_step(&mut self, remove: &[Record], restore: &[Record], redo: bool) -> bool {
        let Some(after) = self.step_fits(remove, restore, redo, None) else {
            return false;
        };
        let pieces = self.find_pieces(remove).expect("checked by step_fits");
        let zoning = zones::area(&self.zones, restore);
        // Zoning never cuts new alleys here: the ones it cut are road records.
        zones::set(&mut self.zones, remove, restore);
        if let Some(rect) = roads::area(remove, restore) {
            let only_class = roads::widths(remove, restore).only_class;
            roads::cleared(&after, remove, restore).clear(self, only_class);
            let before = self.take_blocks();
            let mut changed = Vec::new();
            let junctions = &mut self.junctions;
            let removed = roads::replay(
                &mut self.roads,
                &self.land,
                remove,
                restore,
                &mut |road, rest| {
                    junctions.remap_split(road, rest);
                    changed.push(road);
                },
            )
            .expect("checked by step_fits");
            changed.extend(removed);
            // The records already include joins. Joining again would erase an old
            // two-road node when undoing a side street built there (0079).
            self.sync_roads();
            self.remove_cars_using(&changed);
            if only_class {
                // Undoing a straight join restores two roads with fresh IDs.
                if !changed.is_empty() {
                    self.refresh_blocks();
                    for l in 0..self.lots.len() {
                        if self.lots.active[l]
                            && !self.roads.is_road_active(self.lots.road[l])
                            && let Some(r) = self
                                .blocks
                                .road_at((self.lots.front_x[l], self.lots.front_y[l]))
                        {
                            self.lots.road[l] = r;
                        }
                    }
                }
                self.refit_lots();
            } else {
                self.recut_edited(&before, zoning.map_or(rect, |r| union(r, rect)));
                if let Some(rect) = zoning {
                    self.update_lots(Scope::Near(rect), false);
                }
            }
        } else if let Some(rect) = zoning {
            self.update_lots(Scope::Near(rect), false);
        }
        for piece in pieces {
            self.remove_piece(piece);
        }
        self.drop_lost_stops();
        for &record in restore {
            self.restore_piece(record);
        }
        true
    }
}
