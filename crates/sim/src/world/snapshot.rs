//! Snapshots and previews the frontend draws, and the determinism hash.

use super::World;
use crate::agents::{AgentId, AgentState};
use crate::geometry::Shape;
use crate::road::{RoadClass, RoadId};
use crate::snap::{self, Join};

/// Signal heads stand this far right of the road centreline, metres.
const SIGNAL_OFFSET: f32 = 6.0;

/// Floats per agent in `write_agent_snapshot`.
pub const SNAPSHOT_STRIDE: usize = 5;
/// Floats per signalised approach in `write_signal_snapshot`.
pub const SIGNAL_STRIDE: usize = 4;

impl World {
    /// Writes `[x, y, heading, speed_ratio, kind]` per agent, indexed by agent id so the
    /// renderer can interpolate between snapshots. Heading is radians from +x. Kind is 0 = car,
    /// 1 = walker on the sidewalk (ADR 0026), 2 = fire truck (ADR 0053), 3 = child walker
    /// (ADR 0055), 4 = bus, 5 = someone on a bike (ADR 0070), 6 = goods truck (ADR 0106); someone waiting at a stop is a walker standing (ADR 0069). Agents not on a road or sidewalk get
    /// `speed_ratio = -1`.
    pub fn write_agent_snapshot(&self, out: &mut Vec<f32>) {
        let a = &self.agents;
        out.clear();
        out.reserve(a.len() * SNAPSHOT_STRIDE);
        let trucks = self.trucks_in_the_way();
        for i in 0..a.len() {
            let lane = a.lane[i];
            let (limit, kind) = match a.state[i] {
                AgentState::Driving => {
                    let kind = if self.fire.is_truck(i as u32) {
                        2.0
                    } else if self.transit.is_bus(i as u32) {
                        4.0
                    } else if self.is_goods_truck(i as u32) {
                        6.0
                    } else {
                        0.0
                    };
                    (self.roads.lane_speed[lane as usize], kind)
                }
                AgentState::Walking => {
                    let c = a.citizen[i].expect("walkers are citizens") as usize;
                    let kind = if self.citizens.bike_out[c] {
                        5.0
                    } else if self.citizens.child[c] {
                        3.0
                    } else {
                        1.0
                    };
                    (self.own_speed(c as u32, lane), kind)
                }
                AgentState::AtStop => {
                    let c = a.citizen[i].expect("riders are citizens");
                    let [x, y, heading] = self.waiting_pose(c);
                    out.extend([x, y, heading, 0.0, 1.0]);
                    continue;
                }
                AgentState::Dormant if a.citizen[i].is_none() => {
                    match self.standing_truck(i as u32) {
                        Some([x, y, heading]) => out.extend([x, y, heading, 0.0, 6.0]),
                        None => out.extend([0.0, 0.0, 0.0, -1.0, 0.0]),
                    }
                    continue;
                }
                _ => {
                    out.extend([0.0, 0.0, 0.0, -1.0, 0.0]);
                    continue;
                }
            };
            let [mut x, mut y, heading] = self.pose(i as AgentId);
            if a.state[i] == AgentState::Driving && !trucks.is_empty() {
                let over = self.steer_round(&trucks, i as AgentId);
                (x, y) = (x - heading.sin() * over, y + heading.cos() * over);
            }
            out.extend([x, y, heading, a.speed[i] / limit, kind]);
        }
    }

    /// Writes `[ax, ay, bx, by, class]` per active rendered segment (many per curve); class is
    /// 0 = street, 1 = main road, 2 = alley. Packed in road ID order, not indexed by road ID.
    pub fn write_road_segments(&self, out: &mut Vec<f32>) {
        let r = &self.roads;
        out.clear();
        out.reserve(r.road_count() * 5);
        for road in r.active_roads() {
            let class = r.road_class(road).code() as f32;
            for (_, a, _, b) in r.shape(road).segments() {
                out.extend([a.0, a.1, b.0, b.1, class]);
            }
        }
    }

    /// `[at a, at b]` per segment of `write_road_segments`: how far from its ends a junction where a
    /// road wider than a main road meets others begins (`RoadNetwork::mouth`); 0 for none (ADR 0091).
    pub fn write_road_mouths(&self, out: &mut Vec<f32>) {
        let r = &self.roads;
        out.clear();
        for road in r.active_roads() {
            let (a, b) = r.road_ends(road);
            let at = |node, mouth| if r.is_wide_node(node) { mouth } else { 0.0 };
            let first = out.len();
            out.extend(r.shape(road).segments().flat_map(|_| [0.0; 2]));
            out[first] = at(a, r.mouth_before(2 * road));
            *out.last_mut().expect("a road has segments") = at(b, r.mouth(2 * road));
        }
    }

    /// `[until, from, hands]` per segment of `write_road_segments` (ADR 0095): the turn lanes at the
    /// road's first end reach `until` metres along the segment, those at its last begin at `from`,
    /// either outside it when they end or begin on another. `hands` has bits 1 = on the left and
    /// 2 = on the right of cars coming to the last end, 4 and 8 the same for the first; 0 = none.
    pub fn write_road_bays(&self, out: &mut Vec<f32>) {
        let r = &self.roads;
        out.clear();
        for road in r.active_roads() {
            let [on, back] = [2 * road, 2 * road + 1];
            let hands = |lane| {
                let [left, right] = r.bays(lane).map(|b| u8::from(b.is_some()));
                left | right << 1
            };
            let hands = f32::from(hands(on) | hands(back) << 2);
            let len = r.lane_len[on as usize];
            let mut start = 0.0;
            for (_, a, _, b) in r.shape(road).segments() {
                let far = 2.0 * len;
                let until = if r.has_bay(back) {
                    len - r.bay_from(back) - start
                } else {
                    -far
                };
                let from = if r.has_bay(on) {
                    r.bay_from(on) - start
                } else {
                    far
                };
                out.extend([until, from, hands]);
                start += (b.0 - a.0).hypot(b.1 - a.1);
            }
        }
    }

    /// Writes `[x, y]` per centreline sample of the bulldoze target, or nothing on a miss. A
    /// plant's, station's, pump's, tower's, building's or ruin's target is its closed outline,
    /// a line's its two ends; stations, plants, lines, pumps and towers, buildings and then
    /// ruins win over roads (ADR 0045, 0053).
    pub fn write_bulldoze_preview(&self, x: f32, y: f32, out: &mut Vec<f32>) {
        out.clear();
        if self.write_placed_bulldoze(x, y, out) {
            return;
        }
        if let Some(road) = snap::bulldoze_target(&self.roads, x, y) {
            self.write_centreline(road, out);
        }
    }

    /// Buildings and crossings lost with a road, or the crossing selected directly.
    /// As `write_clearance`; empty for anything else. Changes nothing.
    pub fn write_bulldoze_losses(&self, x: f32, y: f32, out: &mut Vec<f32>) {
        out.clear();
        if self.write_placed_bulldoze(x, y, out) {
            out.clear();
            // Bus stops cannot share a site with a crossing (ADR 0088).
            if let Some(p) = self.crosswalk_at(x, y) {
                super::crosswalk::write_loss(out, p);
            }
            return;
        }
        if let Some(road) = snap::bulldoze_target(&self.roads, x, y) {
            let lost = self.losses_without(road);
            self.write_losses(|_| false, |l| lost.contains(&l), out);
            for p in self.lost_on(road) {
                super::crosswalk::write_loss(out, p);
            }
        }
    }

    /// The outline of whatever the bulldozer takes before a road; false for none.
    fn write_placed_bulldoze(&self, x: f32, y: f32, out: &mut Vec<f32>) -> bool {
        if self.write_stop_bulldoze(x, y, out)
            || self.write_crosswalk_bulldoze(x, y, out)
            || self.write_station_bulldoze(x, y, out)
            || self.write_school_bulldoze(x, y, out)
            || self.write_park_bulldoze(x, y, out)
            || self.write_garage_bulldoze(x, y, out)
            || self.write_power_bulldoze(x, y, out)
            || self.write_water_bulldoze(x, y, out)
        {
            return true;
        }
        if let Some(b) = self.building_at(x, y) {
            let ring = self.buildings.footprint(b);
            out.extend(ring.iter().chain(&ring[..1]).flat_map(|p| [p.0, p.1]));
            return true;
        }
        self.write_ruin_bulldoze(x, y, out)
    }

    /// Writes `[x, y]` per centreline sample of the road `SetRoadClass` at this point would
    /// change, as the bulldoze preview does; nothing if it would change nothing (ADR 0050).
    /// Only roads are targets. Changes nothing.
    pub fn write_class_preview(&self, x: f32, y: f32, class: RoadClass, out: &mut Vec<f32>) {
        out.clear();
        if let Some(plan) = self.class_plan(x, y, class) {
            self.write_reclassed(plan.reclass[0], out);
        }
    }

    /// The centreline of a road about to change class; for a one-way street, the way cars will
    /// go, and for a design with two different sides the way it lies.
    fn write_reclassed(&self, (road, class): (RoadId, RoadClass), out: &mut Vec<f32>) {
        let at = out.len();
        self.write_centreline(road, out);
        if class.runs_back() {
            out[at..].reverse();
            for p in out[at..].chunks_exact_mut(2) {
                p.swap(0, 1);
            }
        }
    }

    pub(super) fn write_centreline(&self, road: RoadId, out: &mut Vec<f32>) {
        let shape = self.roads.shape(road);
        out.extend([shape.a.0, shape.a.1]);
        for (_, _, _, p) in shape.segments() {
            out.extend([p.0, p.1]);
        }
    }

    /// Writes `[x, y, join]` for where a road started at `(x, y)` would start, as in
    /// `write_road_preview`. Changes nothing.
    pub fn write_snap_preview(&self, x: f32, y: f32, out: &mut Vec<f32>) {
        out.clear();
        let s = snap::snap_end(&self.roads, x, y);
        out.extend([s.x, s.y, join_code(s.join)]);
    }

    /// Writes `[x, y, join]` per stop of the road `BuildRoad` of `class` would build between
    /// these points, in order; nothing if it would be refused. Join is 0 = new end,
    /// 1 = existing node, 2 = splits an existing road, -1 = interior sample when following an
    /// existing curve. Changes nothing, so the frontend can call it every frame.
    pub fn write_road_preview(
        &self,
        ax: f32,
        ay: f32,
        bx: f32,
        by: f32,
        class: RoadClass,
        out: &mut Vec<f32>,
    ) {
        out.clear();
        self.write_build_preview(
            Shape {
                a: (ax, ay),
                b: (bx, by),
                control: None,
            },
            class,
            out,
        );
    }

    /// Same as road preview, with join -1 for interior curve samples (not junctions).
    #[allow(clippy::too_many_arguments)] // Mirrors the coordinate-only WASM command boundary.
    pub fn write_curve_preview(
        &self,
        ax: f32,
        ay: f32,
        cx: f32,
        cy: f32,
        bx: f32,
        by: f32,
        class: RoadClass,
        out: &mut Vec<f32>,
    ) {
        self.write_build_preview(
            Shape {
                a: (ax, ay),
                b: (bx, by),
                control: Some((cx, cy)),
            },
            class,
            out,
        );
    }

    /// Guides raw `[x, y, snap]` points and an optional trailing snap reach (ADR 0038; see
    /// `World::draft`) and writes `[n, m, length, angle, k, r]`,
    /// then `[x, y]` per guided point, `[x0, y0, x1, y1]` per guide line, `[x, y, rx, ry, dx,
    /// dy]` per angle mark (`guide::Mark`; the start's, then, if `plan`, the end's), then `r`
    /// floats of `[count, x0, y0, …]` per existing road the build would change to `class`
    /// (ADR 0048; its centreline samples, as the class preview), then, if `plan`, the road
    /// preview of the guided points as `class`: one stop for one point (where a road would
    /// start), as `write_road_preview` for two, `write_curve_preview` for three. A class the
    /// era has not unlocked plans nothing (ADR 0059). Changes nothing.
    pub fn write_road_draft(&self, raw: &[f32], plan: bool, class: RoadClass, out: &mut Vec<f32>) {
        out.clear();
        let d = self.draft(raw);
        // Without `plan` the last point is a curve's control point, which joins nothing.
        let marks: Vec<_> = d
            .start_mark
            .into_iter()
            .chain(d.end_mark.filter(|_| plan))
            .collect();
        let shape = match d.points[..] {
            [a, b] => Some(Shape {
                a,
                b,
                control: None,
            }),
            [a, c, b] => Some(Shape {
                a,
                b,
                control: Some(c),
            }),
            _ => None,
        };
        let road_plan = shape
            .filter(|_| plan && self.allows_road(class))
            .and_then(|shape| self.plan_road(shape, class).ok());
        let mut reclass = Vec::new();
        for &road in road_plan.iter().flat_map(|p| &p.reclass) {
            let at = reclass.len();
            reclass.push(0.0);
            self.write_reclassed(road, &mut reclass);
            reclass[at] = ((reclass.len() - at - 1) / 2) as f32;
        }
        out.extend([
            d.points.len() as f32,
            d.lines.len() as f32,
            d.length,
            d.angle,
            marks.len() as f32,
            reclass.len() as f32,
        ]);
        out.extend(d.points.iter().flat_map(|p| [p.0, p.1]));
        out.extend(d.lines.iter().flatten());
        out.extend(marks.iter().flatten());
        out.extend(reclass);
        if !plan {
            return;
        }
        let mut stops = Vec::new();
        match (&d.points[..], road_plan) {
            ([p], _) => self.write_snap_preview(p.0, p.1, &mut stops),
            (_, Some(road_plan)) => write_stops(&road_plan, &mut stops),
            _ => {}
        }
        out.extend(stops);
    }

    fn write_build_preview(&self, shape: Shape, class: RoadClass, out: &mut Vec<f32>) {
        out.clear();
        if let Ok(plan) = self.plan_road(shape, class) {
            write_stops(&plan, out);
        }
    }

    /// Writes `[x, y]` per outline sample of the block containing `(x, y)`, or nothing outside
    /// every block. Changes no world state; it only refreshes the cached block outlines.
    pub fn write_block_preview(&mut self, x: f32, y: f32, out: &mut Vec<f32>) {
        out.clear();
        if !x.is_finite() || !y.is_finite() {
            return;
        }
        self.refresh_blocks();
        if let Some(b) = self.blocks.at((x, y)) {
            out.extend(self.blocks.outline(b).iter().flat_map(|p| [p.0, p.1]));
        }
    }

    /// Writes `[n, x0, y0, …]` per lot: its outline's point count, then its points.
    pub fn write_lot_outlines(&self, out: &mut Vec<f32>) {
        self.lots.write_outlines(out);
    }

    /// Writes `[x, y, heading, state]` per signalised approach, at its stop line. State is
    /// 0 = red, 1 = green, 2 = protected-left green; heading is the approach's travel direction.
    pub fn write_signal_snapshot(&self, out: &mut Vec<f32>) {
        self.junctions
            .write_signal_snapshot(&self.roads, SIGNAL_OFFSET, out);
    }

    /// FNV-1a over the dynamic state. Two worlds with equal hashes are (almost surely) identical.
    pub fn state_hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut mix = |v: u64| {
            h ^= v;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        };
        mix(self.totals.tick);
        mix(self.era as u64);
        mix(self.roads.lane_count() as u64);
        mix(self.roads.road_count() as u64);
        for road in self.roads.active_roads() {
            mix(road as u64);
        }
        let a = &self.agents;
        for i in 0..a.len() {
            mix(a.state[i] as u64);
            mix(a.citizen[i].map_or(u64::MAX, u64::from));
            mix(a.node[i] as u64);
            mix(a.speed[i].to_bits() as u64);
            mix(a.stuck_ticks[i] as u64);
            mix(a.path_idx[i] as u64);
            mix(a.path[i].len() as u64);
            for &lane in &a.path[i] {
                mix(lane as u64);
            }
            mix(a.lane[i] as u64);
            mix(a.pos[i].to_bits() as u64);
            mix(a.dest[i] as u64);
            let driving = a.state[i] == AgentState::Driving;
            let track = if driving { a.on_track[i] } else { 0 };
            let next_track = if driving { a.next_track[i] } else { 0 };
            // One bit each for the first two tracks, as when there were no more, then the rest.
            let (at, to) = (u64::from(track), u64::from(next_track));
            let further = (at >> 1) << 3 | (to >> 1) << 4;
            mix(a.cleared[i] as u64 | (at & 1) << 1 | (to & 1) << 2 | further);
            mix(a.walk_end[i].to_bits() as u64);
        }
        self.hash_residents(&mut mix);
        self.hash_closures(&mut mix);
        mix(self.rng.state());
        mix(self.treasury.balance as u64);
        mix(self.treasury.carry as u64);
        for entry in self.wake.clone().into_sorted_vec() {
            mix(entry.0.0);
            mix(entry.0.1 as u64);
        }
        for &a in &self.path_queue {
            mix(a as u64);
        }
        for &a in &self.entering {
            mix(a as u64);
        }
        mix(self.walking.len() as u64);
        for &a in &self.walking {
            mix(a as u64);
        }
        self.junctions.hash_into(&mut mix);
        self.buildings.hash_into(&mut mix);
        self.power.hash_into(&mut mix);
        self.water.hash_into(&mut mix);
        self.pollution.hash_into(&mut mix);
        self.fire.hash_into(self.cfg.seed, &mut mix);
        self.schools.hash_into(&mut mix);
        self.parks.hash_into(&mut mix);
        self.parking.hash_into(&mut mix);
        self.council.hash_into(&mut mix);
        self.districts.hash_into(&mut mix);
        for road in self.roads.active_roads().filter(|&r| self.roads.is_calm(r)) {
            mix(u64::from(road));
        }
        self.crosswalks.hash(&mut mix);
        self.outside.hash_into(&mut mix);
        self.hash_strolls(&mut mix);
        self.happiness.hash_into(&mut mix);
        self.hash_designs(&mut mix);
        self.transit.hash_into(&mut mix);
        self.land.hash_into(&mut mix);
        for chunk in self.zones.cells.chunks(8) {
            let mut word = [0u8; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            mix(u64::from_le_bytes(word));
        }
        mix(self.lots.len() as u64);
        for lot in self.lots.active_lots() {
            mix(lot as u64);
            // Hash the saved parcel, not its derived clearance mask (ADR 0079).
            for p in self.lots.parcel(lot) {
                mix(((p.0.to_bits() as u64) << 32) | p.1.to_bits() as u64);
            }
        }
        h
    }
}

/// How a preview stop joins the network, as the frontend reads it.
/// `[x, y, join]` per stop and interior curve sample (join -1) of `plan`, in order.
fn write_stops(plan: &snap::Plan, out: &mut Vec<f32>) {
    let first = plan.stops[0];
    out.extend([first.x, first.y, join_code(first.join)]);
    for (i, leg) in plan.legs.iter().enumerate() {
        for (_, _, t, p) in leg.segments() {
            let join = if t == 1.0 {
                join_code(plan.stops[i + 1].join)
            } else {
                -1.0
            };
            out.extend([p.0, p.1, join]);
        }
    }
}

fn join_code(join: Join) -> f32 {
    match join {
        Join::New => 0.0,
        Join::Node(_) => 1.0,
        Join::Split(_) => 2.0,
    }
}
