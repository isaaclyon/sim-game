//! What a quarter's blocks are zoned for, from what each street side faces.

use std::collections::BTreeMap;

use super::kinds::{Place, Rule};
use super::ring::{Loop, nearest};
use super::split::same;
use super::{Work, closed};
use crate::block::{Blocks, LOT_REACH};
use crate::era::Era;
use crate::geometry::{Point, dist, lerp};
use crate::rng::{Rng, mix};
use crate::road::RoadId;
use crate::zone::Zone;

/// Smaller blocks, such as the middle of a turning circle, stay open.
const LEAST: f32 = 1_900.0;
/// Zoning may pass the outline by this much, metres: as far as a road there may serve as its edge.
const ABOUT: f32 = 40.0;

impl Work<'_> {
    /// One block near the heart is left open, for a park.
    pub(super) fn leave_park(&mut self) {
        let size = self.size / 10_000.0;
        let (from, Some(heart)) = (self.kind.park_from, self.heart) else {
            return;
        };
        if from == 0.0 || size < from {
            return;
        }
        let faces = self.draft.faces(&self.region);
        let mut best: Option<(f32, Point)> = None;
        for f in faces.iter().filter(|f| !f.lived_in) {
            let ground = Loop::new(&f.ring);
            let area = ground.area();
            if !(4_500.0..=13_000.0).contains(&area) {
                continue;
            }
            let at = ground.frame().centre;
            if !crate::poly::contains(&f.ring, at) {
                continue;
            }
            // Near the middle, but the corner there is for shops.
            let away = dist(at, heart);
            let cost = (away - 110.0).abs() + area / 200.0;
            if best.is_none_or(|b| cost < b.0) {
                best = Some((cost, at));
            }
        }
        self.open.extend(best.map(|b| b.1));
    }

    /// Whether `ring` goes round the square.
    pub(super) fn is_square(&self, face: &super::draft::Face) -> bool {
        self.square.as_ref().is_some_and(|s| {
            let rect = s
                .iter()
                .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |r, p| {
                    [r[0].min(p.0), r[1].min(p.1), r[2].max(p.0), r[3].max(p.1)]
                });
            same(rect, face.rect)
        })
    }

    /// Whether `p` is outside the outline and not merely between it and the street that is its edge.
    fn beyond(&self, border: &[Point], p: Point) -> bool {
        !crate::poly::contains(&self.region, p) && nearest(border, p).0 > ABOUT
    }

    pub(super) fn zoning(&mut self) -> Vec<(Zone, Vec<u32>)> {
        let site = self.draft.site;
        let blocks = Blocks::find(&self.draft.net);
        let square = self.square.as_ref().map(|s| closed(s));
        let far = (self.region.iter())
            .map(|&p| self.heart.map_or(0.0, |h| dist(h, p)))
            .fold(1.0, f32::max);
        let mut out: BTreeMap<Zone, Vec<u32>> = BTreeMap::new();
        let border = closed(&self.region);
        let salt = self.rng.next_u64();
        for b in 0..blocks.len() {
            let ring = blocks.outline(b);
            if super::ring::area(ring) < LEAST
                || super::ground::overlap(ring, &self.region) < 0.5
                || self.open.iter().any(|&p| blocks.at(p) == Some(b))
            {
                continue;
            }
            // Of a block the outline cuts through, only what is in it, or about.
            let all = super::ground::overlap(ring, &self.region) > 0.95;
            let mut sides: BTreeMap<RoadId, Option<&Rule>> = BTreeMap::new();
            for cell in blocks.cells(b, site.zones) {
                if cell.dist > LOT_REACH
                    || site.zones.zone(cell.index) != Zone::None
                    || site.land.unbuildable(cell.at)
                    || (site.taken)(cell.at)
                    || self.draft.streams.bank(cell.at)
                    || !all && self.beyond(&border, cell.at)
                {
                    continue;
                }
                let side = *sides.entry(cell.road).or_insert_with(|| {
                    // By where the street side is, so that the draw does not shift the others'.
                    let line = self.draft.line(cell.road);
                    let at = super::shapes::middle_of(&line);
                    let id = (at.0 * 8.0) as i64 as u64 ^ ((at.1 * 8.0) as i64 as u64) << 32;
                    let mut rng = Rng::new(mix(salt ^ id, b as u64));
                    self.side_rule(&line, at, square.as_deref(), far, &mut rng)
                });
                // Corners are looked at cell by cell.
                let corner = self.kind.rules.iter().find(|r| match r.place {
                    Place::Corner(reach) => self.heart.is_some_and(|h| dist(h, cell.at) <= reach),
                    _ => false,
                });
                let zone = (corner.or(side).into_iter())
                    .flat_map(|r| r.zones.iter().copied())
                    .find(|&z| Era::of_zone(z) <= site.era);
                if let Some(zone) = zone {
                    out.entry(zone).or_default().push(cell.index);
                }
            }
        }
        out.into_iter()
            .map(|(zone, mut cells)| {
                cells.sort_unstable();
                cells.dedup();
                (zone, cells)
            })
            .collect()
    }

    /// The kind's first rule that fits the street side along `line`, whose middle is `at`.
    fn side_rule(
        &self,
        line: &[Point],
        at: Point,
        square: Option<&[Point]>,
        far: f32,
        rng: &mut Rng,
    ) -> Option<&'static Rule> {
        let away = self.heart.map_or(0.0, |h| dist(h, at));
        let on = |other: &[Point]| {
            let along = [0.25, 0.5, 0.75].map(|t| {
                let k = ((line.len() - 1) as f32 * t) as usize;
                lerp(line[k], line[(k + 1).min(line.len() - 1)], 0.5)
            });
            along.iter().all(|&p| nearest(other, p).0 < 2.0)
        };
        self.kind.rules.iter().find(|r| {
            let place = match r.place {
                Place::Square => square.is_some_and(on),
                Place::Main(reach) => away <= reach && self.mains.iter().any(|m| on(m)),
                Place::Within(share) => away <= share * far,
                Place::Shore(reach) => super::shore::wet(self.draft.site.land, at, reach),
                Place::Corner(_) => false,
                Place::Rest => true,
            };
            place && rng.below(100) < r.share
        })
    }
}
