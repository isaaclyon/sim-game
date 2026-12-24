//! What the undo and redo buttons show (ADR 0051): read-only, not hashed.

use super::{Record, StepKind, pieces};
use crate::world::World;

/// The steps undo and redo would take, and what they would cost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HistoryView {
    pub undo: Option<StepKind>,
    pub redo: Option<StepKind>,
    /// Dollars undo would give back; None with nothing to undo.
    pub undo_refund: Option<i64>,
    /// Dollars redo would charge; None with nothing to redo.
    pub redo_cost: Option<i64>,
    /// False when the city cannot pay for the redo, which would then be refused.
    pub redo_affordable: bool,
}

impl World {
    pub fn history_view(&self) -> HistoryView {
        let (undo, redo) = (self.history.undo_step(), self.history.redo_step());
        HistoryView {
            undo: undo.map(|s| s.kind),
            redo: redo.map(|s| s.kind),
            undo_refund: undo.map(|s| s.cost),
            redo_cost: redo.map(|s| s.cost),
            redo_affordable: redo.is_some_and(|s| self.can_afford(s.cost)),
        }
    }

    /// Writes `[n, x0, y0, …]` per record that undo (or `redo`) would remove and restore: a
    /// road's centreline samples, a plant's, pump's, tower's or station's closed outline, or a
    /// line's two ends. `clearance` gives current losses as in `write_clearance` (0079).
    /// Returns whether it would succeed now. Changes nothing.
    pub fn write_history_preview(
        &self,
        redo: bool,
        remove: &mut Vec<f32>,
        restore: &mut Vec<f32>,
        clearance: &mut Vec<f32>,
    ) -> bool {
        clearance.clear();
        remove.clear();
        restore.clear();
        let Some((gone, back)) = self.next_step(redo) else {
            return false;
        };
        // Zoning is shown by `write_zone_history_preview`; here only its alleys, not the streets
        // they split.
        let zoning = |list: &[Record]| list.iter().any(|r| matches!(r, Record::Zone { .. }));
        let zoning = zoning(gone) || zoning(back);
        for (list, others, out) in [(gone, back, &mut *remove), (back, gone, &mut *restore)] {
            for &r in list {
                let shown = match r {
                    Record::Zone { .. } => false,
                    Record::Road(_) => !zoning || !super::roads::alone(&[r], others).is_empty(),
                    _ => true,
                };
                if shown {
                    write_record(r, out);
                }
            }
        }
        let ok = (!redo || self.history_view().redo_affordable)
            && self.step_fits(gone, back, redo, Some(clearance)).is_some();
        if ok {
            for &r in gone {
                if let Record::Crosswalk(p) = r {
                    crate::world::crosswalk::write_loss(clearance, p);
                }
            }
        }
        ok
    }
}

impl World {
    /// The records undo (or `redo`) would remove and restore, if there is a step.
    pub(super) fn next_step(&self, redo: bool) -> Option<(&[Record], &[Record])> {
        if redo {
            self.history
                .redo_step()
                .map(|s| (&s.before[..], &s.after[..]))
        } else {
            self.history
                .undo_step()
                .map(|s| (&s.after[..], &s.before[..]))
        }
    }
}

fn write_record(record: Record, out: &mut Vec<f32>) {
    let at = out.len();
    out.push(0.0);
    match record {
        Record::Road(r) => {
            let shape = r.shape();
            out.extend([shape.a.0, shape.a.1]);
            for (_, _, _, p) in shape.segments() {
                out.extend([p.0, p.1]);
            }
        }
        Record::Crosswalk((x, y)) => out.extend([
            x - 2.,
            y - 2.,
            x + 2.,
            y - 2.,
            x + 2.,
            y + 2.,
            x - 2.,
            y + 2.,
            x - 2.,
            y - 2.,
        ]),
        Record::Via { on, .. } => crate::world::transit::write_via(on, out),
        Record::LoopStop { on, front, .. }
        | Record::Platform { on, front, .. }
        | Record::Stop { on, front, .. } => {
            crate::world::transit::write_stop_record(on, front, out);
        }
        Record::Line { a, b } => out.extend([a.0, a.1, b.0, b.1]),
        _ => {
            let ring = pieces::footprint(record).expect("a piece").ring();
            out.extend(ring.iter().chain(&ring[..1]).flat_map(|p| [p.0, p.1]));
        }
    }
    out[at] = ((out.len() - at - 1) / 2) as f32;
}
