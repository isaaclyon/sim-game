use super::{Buildings, NO_LOT};
use std::cmp::Reverse;

impl Buildings {
    /// Internal consistency of loaded buildings (ADR 0033).
    pub(crate) fn check(&self, lots: usize) -> crate::check::Check {
        use crate::check::{below, csr, ensure, lens};
        let n = self.active.len();
        let fields = [
            self.lot.len(),
            self.zone.len(),
            self.height.len(),
            self.roof.len(),
            self.era.len(),
        ];
        lens(&fields, n, "building fields")?;
        self.check_care()?;
        csr(
            &self.outline_start,
            n,
            self.outline.len(),
            "building outlines",
        )?;
        below(
            self.lot.iter().filter(|&&l| l != NO_LOT),
            lots,
            "building lots",
        )?;
        ensure(
            self.owner.len() <= lots && self.due.len() == self.owner.len(),
            "lot schedules",
        )?;
        below(self.owner.iter().flatten(), n, "lot owners")?;
        below(
            self.pending.iter().map(|Reverse((_, lot))| lot),
            self.due.len(),
            "pending lots",
        )
    }

    /// Whether a lot is still to get a building. An empty one that no building fits on is not.
    pub(crate) fn to_come(&self, lot: crate::lot::LotId) -> bool {
        self.due.get(lot as usize).is_some_and(Option::is_some)
    }
}
