//! Undo and redo (ADR 0051): apply a step backwards or forwards as a new edit, all or nothing.

use std::collections::BTreeSet;

use super::{Capture, Record, Step, roads, zones};
use crate::block::{Blocks, contains_rect};
use crate::lot::Lots;
use crate::world::World;
use crate::world::zoning::{self, Scope};

impl World {
    /// Takes back the newest undo step, refunding its cost. Refused when there is none or it
    /// no longer fits the map; the lists then stay as they are.
    pub(in crate::world) fn undo(&mut self) -> bool {
        let Some(step) = self.history.undo.last().cloned() else {
            return false;
        };
        let capture = Capture::of(self);
        if !self.replay_step(&step.after, &step.before) {
            return false;
        }
        self.treasury.balance += step.cost;
        let seen = capture.diff(self);
        let h = &mut self.history;
        h.undo.pop();
        // Redo reverses what undo really did, even where a join or alley made it differ,
        // except on the ground: that goes back to what the player zoned.
        h.redo.push(Step {
            kind: step.kind,
            before: [seen.after, zones::only(&step.before).collect()].concat(),
            after: [seen.before, zones::only(&step.after).collect()].concat(),
            cost: step.cost,
        });
        h.chain_open = false;
        h.trim(true);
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
        let capture = Capture::of(self);
        if !self.replay_step(&step.before, &step.after) {
            return false;
        }
        self.treasury.balance -= step.cost;
        let seen = capture.diff(self);
        let h = &mut self.history;
        h.redo.pop();
        h.undo.push(Step {
            kind: step.kind,
            before: [seen.before, zones::only(&step.before).collect()].concat(),
            after: [seen.after, zones::only(&step.after).collect()].concat(),
            cost: step.cost,
        });
        h.chain_open = false;
        h.trim(false);
        true
    }

    /// Whether removing `remove` and restoring `restore` would succeed now. Changes nothing.
    pub(super) fn step_fits(
        &self,
        remove: &[Record],
        restore: &[Record],
        preview: Option<&mut Vec<f32>>,
    ) -> bool {
        let Some(going) = self.find_pieces(remove) else {
            return false;
        };
        let mut net = self.roads.clone();
        if roads::replay(&mut net, &self.land, remove, restore, &mut |_, _| {}).is_none()
            || !self.pieces_fit(&net, &going, restore)
        {
            return false;
        }
        let (width, _) = roads::widths(remove, restore);
        let blockers = roads::sites_covered(self.sites(), remove, restore);
        if !blockers.is_empty() {
            if let Some(out) = preview {
                blockers.write(out);
            }
            return false;
        }
        if let Some(out) = preview {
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
                recut.as_ref(),
                out,
            );
        }
        true
    }

    /// The lots there would be, when roads come and go; None if they are all kept. The step must
    /// fit.
    pub(super) fn lots_after(&self, remove: &[Record], restore: &[Record]) -> Option<Lots> {
        let (_, only_class) = roads::widths(remove, restore);
        let rect = roads::area(remove, restore)?;
        if only_class || self.lots.is_empty() {
            return None;
        }
        let mut net = self.roads.clone();
        net.rebuild_adjacency();
        let old = Blocks::find(&net);
        let mut changed = Vec::new();
        let split = &mut |road, _| changed.push(road);
        let removed = roads::replay(&mut net, &self.land, remove, restore, split)?;
        changed.extend(removed);
        net.rebuild_adjacency();
        let new = Blocks::find(&net);
        let mut lots = self.lots.clone();
        let mut grid = self.zones.clone();
        zones::set(&mut grid, restore);
        let ground = zones::area(&grid, restore).is_some();
        // As when the drag cut its alleys: lots across the street from one stay, and only
        // the block it divides is cut again (`World::after_zoning`).
        let divided: Vec<_> = [(remove, restore, &new), (restore, remove, &old)]
            .into_iter()
            .flat_map(|(cut, rest, blocks)| {
                let at = roads::alone(cut, rest).into_iter();
                at.filter_map(|p| blocks.at(p)).map(|b| blocks.rect(b))
            })
            .collect();
        let mut keep = BTreeSet::new();
        let scope = if ground {
            zoning::follow_splits(&mut lots, &new, &changed);
            // Without its alleys the block's lots would reach further back. Buildings on a street
            // that stays keep the lot they have, and only those on the alleys go at once.
            let undivided = !roads::alone(remove, restore).is_empty();
            for &whole in divided.iter().filter(|_| undivided) {
                for lot in lots.active_in(|r| contains_rect(whole, r, 0.5)) {
                    if self.buildings.on_lot(lot).is_some()
                        && net.is_road_active(lots.road[lot as usize])
                    {
                        lots.set_block(lot, whole);
                        keep.insert(lot);
                    }
                }
            }
            Scope::Whole(&divided, &keep)
        } else {
            Scope::Near(rect)
        };
        zoning::recut(
            &mut lots,
            &new,
            &grid,
            &self.land,
            self.cfg.seed,
            scope,
            true,
        );
        Some(lots)
    }

    /// Removes `remove` and restores `restore`, then tidies up as the edits that placed them
    /// do. Refused, changing nothing, unless `step_fits`.
    fn replay_step(&mut self, remove: &[Record], restore: &[Record]) -> bool {
        if !self.step_fits(remove, restore, None) {
            return false;
        }
        let pieces = self.find_pieces(remove).expect("checked by step_fits");
        let zoning = zones::area(&self.zones, restore);
        let lots = zoning.and_then(|_| self.lots_after(remove, restore));
        // Zoning never cuts new alleys here: the ones it cut are road records.
        zones::set(&mut self.zones, restore);
        if let Some(rect) = roads::area(remove, restore) {
            let (width, only_class) = roads::widths(remove, restore);
            width.clear(self);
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
            } else if zoning.is_none() {
                self.update_lots(Scope::Near(rect), true);
            }
        }
        if let Some(lots) = lots {
            self.lots = lots;
            self.lots.version = self.lots.version.wrapping_add(1);
        }
        if let Some(rect) = zoning {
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
