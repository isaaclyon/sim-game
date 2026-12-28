//! Snapshots and stats for parking garages, curb strips and off-street lots (ADR 0097).
use serde::{Deserialize, Serialize};

use crate::world::World;

/// `[kind, x, y, half, front_x, front_y, stalls, id]` per active lot or garage.
pub const GARAGE_STRIDE: usize = 8;
/// `[ax, ay, bx, by, road, right_offset, left_offset, right_stalls, left_stalls]` per segment.
pub const CURB_STRIDE: usize = 9;
/// `[x, y, heading, paint_seed]` per car visible along a kerb.
pub const PARKED_STRIDE: usize = 4;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParkingStats {
    pub curb_stalls: u32,
    pub curb_used: u32,
    pub off_street_stalls: u32,
    pub off_street_used: u32,
    pub garage_stalls: u32,
    pub garage_used: u32,
    pub cruising: u32,
    /// Dollars per clock hour from curb and garage fees.
    pub fee_income: i32,
}

impl World {
    /// Summary parking statistics for the HUD and Parking panel.
    pub fn parking_stats(&self) -> ParkingStats {
        let mut curb_stalls = 0u32;
        let mut curb_used = 0u32;
        for (s, u) in self.parking.curb_stalls.iter().zip(&self.parking.curb_used) {
            curb_stalls += u32::from(s[0]) + u32::from(s[1]);
            curb_used += u32::from(u[0]) + u32::from(u[1]);
        }
        let mut off_street_stalls = 0u32;
        let mut off_street_used = 0u32;
        for (b, &on) in self.buildings.active.iter().enumerate() {
            if !on {
                continue;
            }
            off_street_stalls +=
                u32::from(self.parking.building_stalls.get(b).copied().unwrap_or(0));
            off_street_used += u32::from(self.parking.building_used.get(b).copied().unwrap_or(0));
        }
        let mut garage_stalls = 0u32;
        let mut garage_used = 0u32;
        for g in self.parking.active_garages() {
            garage_stalls += u32::from(self.parking.garage_kind[g].stalls());
            garage_used += u32::from(self.parking.garage_used.get(g).copied().unwrap_or(0));
        }
        let cruising = self.parking.cruising.iter().filter(|&&c| c > 0).count() as u32;
        ParkingStats {
            curb_stalls,
            curb_used,
            off_street_stalls,
            off_street_used,
            garage_stalls,
            garage_used,
            cruising,
            fee_income: (self.parking.fee_cents_hour / 100) as i32,
        }
    }

    /// Static public sites. Occupancy follows separately, indexed by garage ID.
    pub fn write_garage_snapshot(&self, out: &mut Vec<f32>) {
        out.clear();
        for g in self.parking.active_garages() {
            let kind = self.parking.garage_kind[g];
            let (x, y) = self.parking.garage_centre[g];
            let (fx, fy) = self.parking.garage_front[g];
            out.extend_from_slice(&[
                kind as u8 as f32,
                x,
                y,
                kind.half(),
                fx,
                fy,
                f32::from(kind.stalls()),
                g as f32,
            ]);
        }
    }

    /// Both sides share each chord, trimmed at the junctions. Include roads without stalls:
    /// they may show pressure when drivers cruise for parking there.
    pub fn write_curb_parking_snapshot(&self, out: &mut Vec<f32>) {
        use crate::geometry::{dist, lerp};
        out.clear();
        let net = &self.roads;
        out.reserve(net.road_count() * CURB_STRIDE);
        for road in net.active_roads() {
            let lane = road * 2;
            let stalls = self.parking.curb_stalls[road as usize];
            let offsets = [lane, lane + 1].map(|l| net.side(l).parking_m().unwrap_or(3.1));
            let start = net.mouth_before(lane);
            let end = net.lane_len[lane as usize] - net.mouth(lane);
            let mut at = 0.0;
            for (_, a, _, b) in net.shape(road).segments() {
                let len = dist(a, b);
                let from = (start - at).max(0.0);
                let to = (end - at).min(len);
                at += len;
                if from >= to {
                    continue;
                }
                let p = lerp(a, b, from / len);
                let q = lerp(a, b, to / len);
                out.extend([
                    p.0,
                    p.1,
                    q.0,
                    q.1,
                    road as f32,
                    offsets[0],
                    offsets[1],
                    f32::from(stalls[0]),
                    f32::from(stalls[1]),
                ]);
            }
        }
    }

    /// Lay cars out along each lane once, not once per segment. Use the same offsets and
    /// clearance as the capacity calculation. A leftover fraction of a stall on either side
    /// of a crossing need not fit a whole model, so never draw into the junction to fill it.
    pub fn write_parked_cars(&self, out: &mut Vec<f32>) {
        use super::curbs::STALL_M;
        out.clear();
        let p = &self.parking;
        let net = &self.roads;
        for (i, &used) in p.curb_used.as_flattened().iter().enumerate() {
            if used == 0 {
                continue;
            }
            let lane = i as crate::road::LaneId;
            let Some(offset) = net.side(lane).parking_m() else {
                continue;
            };
            let mut at = net.mouth_before(lane).max(STALL_M);
            let end = net.lane_len[i] - net.mouth(lane).max(STALL_M);
            let mut gaps = p.gaps.get(&lane).into_iter().flatten().peekable();
            for k in 0..used {
                while let Some(&&(start, length)) = gaps.peek()
                    && start < at + STALL_M
                {
                    at = at.max(start + length);
                    gaps.next();
                }
                if at + STALL_M > end {
                    break;
                }
                let mid = at + 0.5 * STALL_M;
                let (x, y) = net.lane_point(lane, mid, offset);
                let seed = 31 * (i / 2) + 17 * (i % 2) + 13 * usize::from(k);
                out.extend([x, y, net.lane_heading(lane, mid), seed as f32]);
                at += STALL_M;
            }
        }
    }

    /// Writes `[stalls, id, zone, bx, by, fx, fy, bw, n, x0, y0, ...]` per active building with
    /// off-street stalls, where `(bx, by)` is the building's front-edge midpoint, `(fx, fy)` is
    /// its outward unit front direction, `bw` is its front-edge width, and `(x0, y0, ...)` is its
    /// lot outline (or building footprint if no lot).
    pub fn write_lot_parking_snapshot(&self, out: &mut Vec<f32>) {
        out.clear();
        for b in self.buildings.active_buildings() {
            let i = b as usize;
            let stalls = self.parking.building_stalls.get(i).copied().unwrap_or(0);
            if stalls == 0 {
                continue;
            }
            let lot = self.buildings.lot[i];
            let fp = self.buildings.footprint(b);
            let ring = if lot != crate::building::NO_LOT && self.lots.active[lot as usize] {
                self.lots.outline(lot)
            } else {
                fp
            };
            if ring.len() < 3 || fp.len() < 3 {
                continue;
            }
            let k = self.buildings.front(b, &self.lots);
            let (x0, y0) = fp[k];
            let (x1, y1) = fp[(k + 1) % fp.len()];
            let len = (x1 - x0).hypot(y1 - y0);
            if len <= 0.0 {
                continue;
            }
            out.extend_from_slice(&[
                f32::from(stalls),
                b as f32,
                self.buildings.zone[i] as u8 as f32,
                (x0 + x1) * 0.5,
                (y0 + y1) * 0.5,
                (y1 - y0) / len,
                (x0 - x1) / len,
                len,
                ring.len() as f32,
            ]);
            for &(x, y) in ring {
                out.push(x);
                out.push(y);
            }
        }
    }
}
