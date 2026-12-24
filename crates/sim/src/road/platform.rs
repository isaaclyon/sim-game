//! What a road's strips mean for people crossing it (ADR 0094): places to wait half way over, the
//! stages between them, and platforms beside inner bus lanes.

use super::StripKind;
use super::design::Layout;

/// The narrowest median people wait on, decimetres.
const REFUGE_DM: u8 = 12;

/// The part of a road that people cross in one go, from kerb or island to island or kerb.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage {
    /// Metres right of the road's middle.
    pub lo: f32,
    pub hi: f32,
    /// The tracks on it, one bit each, of the lane along the road and of the one back.
    pub tracks: [u8; 2],
}

impl Stage {
    /// A road without islands, `half` metres from its middle to the edge of its asphalt.
    pub fn whole(half: f32) -> Self {
        Self {
            lo: -half,
            hi: half,
            tracks: [u8::MAX; 2],
        }
    }

    /// The same seen the other way along the road.
    pub fn turned(self) -> Self {
        let [with, against] = self.tracks;
        Self {
            lo: -self.hi,
            hi: -self.lo,
            tracks: [against, with],
        }
    }
}

/// How people get over a road.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WayOver {
    /// From left to right.
    pub stages: Vec<Stage>,
    /// Something stands between its lanes, so people cross only at a crossing.
    pub walled: bool,
}

impl Layout {
    /// Of `way`, the lanes one way from the road's middle out, the first if it is for buses and has a
    /// platform on its right.
    pub(super) fn platform_beside(&self, way: &[usize]) -> Option<usize> {
        let &b = way.first()?;
        let bus = self.strips[b];
        let beside = if bus.back { b.checked_sub(1)? } else { b + 1 };
        let platform = self.strips.get(beside)?.kind == StripKind::Platform;
        (bus.kind == StripKind::Bus && platform).then_some(b)
    }

    /// The lanes one way, from the road's middle out.
    fn lanes(&self, back: bool) -> Vec<usize> {
        let mut way: Vec<usize> = (0..self.strips.len())
            .filter(|&i| !self.strips[i].kind.divides() && self.strips[i].back == back)
            .collect();
        if back {
            way.reverse();
        }
        way
    }

    /// The first platform that serves no bus lane.
    pub(super) fn stray_platform(&self) -> Option<usize> {
        let serves = [false, true].map(|back| {
            let b = self.platform_beside(&self.lanes(back))?;
            Some(if back { b - 1 } else { b + 1 })
        });
        (0..self.strips.len())
            .find(|&i| self.strips[i].kind == StripKind::Platform && !serves.contains(&Some(i)))
    }

    /// `way_over` where the road ends at a junction with turn lanes, per way that they are for: one
    /// on the left, one on the right, both.
    pub(crate) fn mouths_over(&self) -> [[WayOver; 3]; 2] {
        [false, true].map(|back| {
            let lanes = self.section().sides[usize::from(back)].tracks().len();
            [[true, false], [false, true], [true; 2]].map(|bays| {
                let there = self.bay_strips(back).map(|s| s.is_some());
                let bays = [bays[0] && there[0], bays[1] && there[1]];
                let mut over = self.at_mouth(back, bays).way_over();
                if bays[1] {
                    // The outermost lane there, but numbered last.
                    let last = lanes + usize::from(bays[0]);
                    for s in &mut over.stages {
                        let t = &mut s.tracks[usize::from(back)];
                        *t = *t >> 1 | (*t & 1) << last;
                    }
                }
                over
            })
        })
    }

    /// Of a layout that `check` passes, which must not run against the road.
    pub(crate) fn way_over(&self) -> WayOver {
        let section = self.section();
        let tracks = section.sides.map(|s| s.tracks().len());
        let mut stages = vec![Stage {
            tracks: [0; 2],
            ..Stage::whole(section.half_m())
        }];
        let (mut seen, mut walled, mut lanes) = ([0; 2], false, false);
        let mut wall = false;
        // The island after the lanes so far, if more lanes follow.
        let mut island: Option<(f32, f32)> = None;
        for (s, left) in self.lying() {
            let (lo, hi) = (
                f32::from(left) / 10.0,
                f32::from(left + i16::from(s.width)) / 10.0,
            );
            if s.kind == StripKind::Sidewalk {
                continue;
            }
            if s.kind.divides() {
                wall |= lanes;
                let waits = matches!(s.kind, StripKind::Median | StripKind::Platform);
                if lanes
                    && waits
                    && s.width >= REFUGE_DM
                    && island.is_none_or(|(a, b)| b - a < hi - lo)
                {
                    island = Some((lo, hi));
                }
                continue;
            }
            if let Some((a, b)) = island.take() {
                let last = stages.last_mut().expect("it starts with one");
                let end = std::mem::replace(&mut last.hi, a);
                stages.push(Stage {
                    lo: b,
                    hi: end,
                    tracks: [0; 2],
                });
            }
            (walled, lanes) = (walled || wall, true);
            if s.kind == StripKind::Bike {
                continue;
            }
            // Numbered from each way's kerb, so back lanes count up from the left.
            let way = usize::from(s.back);
            let index = if s.back {
                seen[1]
            } else {
                tracks[0] - 1 - seen[0]
            };
            seen[way] += 1;
            stages.last_mut().expect("it starts with one").tracks[way] |= 1 << index;
        }
        WayOver { stages, walled }
    }
}
