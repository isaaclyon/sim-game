//! The roads near the outline with the plan's own among them, and the rules every new road keeps.
//! Works on a small copy, whose numbers are translated to the city's.

use std::rc::Rc;

use super::Site;
use super::ground::{lived_in, overlap};
use super::ring::{Loop, nearest};
use super::streams::Streams;
use crate::block::{Blocks, Rect, intersects, shape_rect};
use crate::geometry::{Point, Shape, dist, lerp};
use crate::road::{NodeId, RoadClass, RoadId, RoadNetwork};
use crate::snap::{self, Join, Plan, Stop};

/// Steepest street planned, metres of climb a metre.
const STEEP: f32 = 0.2;
/// Two streets keep this far apart but near where they meet, metres: room for a row of lots.
pub(super) const APART: f32 = 34.0;
/// Near a junction they are apart by this share of the way to it: they meet at 37° or more.
const SPREAD: f32 = 0.6;
/// The most a street may run beside a stream, metres: enough to cross it at a slant.
const ALONG_STREAM: f32 = 48.0;

#[derive(Clone)]
pub(super) struct Draft<'a> {
    pub site: &'a Site<'a>,
    pub net: RoadNetwork,
    /// The city's numbers for the first nodes and roads here. Those added get the next ones there.
    nodes: Vec<NodeId>,
    roads: Vec<RoadId>,
    /// Which separate network each of those nodes was part of, and which were dead ends.
    pub parts: Vec<u32>,
    pub tips: Vec<NodeId>,
    pub laid: Vec<(Plan, RoadClass)>,
    pub streams: Rc<Streams>,
    /// Whether roads may run along those.
    pub along_streams: bool,
}

/// A block, or ground yet to be cut into some.
pub(super) struct Face {
    pub ring: Vec<Point>,
    pub rect: Rect,
    /// Something stands there.
    pub lived_in: bool,
    /// Not to be divided.
    pub whole: bool,
}

/// What a road may do.
#[derive(Clone, Copy)]
pub(super) struct Rule {
    /// Meet other roads on its way, not only at its ends.
    pub over: bool,
    pub apart: f32,
}

pub(super) const STREET: Rule = Rule {
    over: false,
    apart: APART,
};

impl<'a> Draft<'a> {
    pub fn new(site: &'a Site<'a>, outline: &[Point], margin: f32) -> Self {
        let far = margin + 60.0;
        let [x0, y0, x1, y1]: Rect = outline
            .iter()
            .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |r, p| {
                [r[0].min(p.0), r[1].min(p.1), r[2].max(p.0), r[3].max(p.1)]
            });
        let near = [x0 - far, y0 - far, x1 + far, y1 + far];
        let parts = site.net.walk_components();
        let mut d = Self {
            site,
            net: RoadNetwork::default(),
            nodes: Vec::new(),
            roads: Vec::new(),
            parts: Vec::new(),
            tips: Vec::new(),
            laid: Vec::new(),
            streams: Rc::new(Streams::near(site.land, near)),
            along_streams: false,
        };
        let roads: Vec<RoadId> = (site.net.active_roads())
            .filter(|&r| intersects(shape_rect(site.net.shape(r)), near))
            .collect();
        for &r in &roads {
            let (a, b) = site.net.road_ends(r);
            d.nodes.extend([a, b]);
        }
        d.nodes.sort_unstable();
        d.nodes.dedup();
        for &n in &d.nodes {
            let k = n as usize;
            let here = d.net.add_node(site.net.node_x[k], site.net.node_y[k]);
            d.parts.push(parts[k]);
            if site.net.out_lanes(n).len() == 1 {
                d.tips.push(here);
            }
        }
        for r in roads {
            let ends = site.net.road_ends(r);
            let [a, b] = [ends.0, ends.1]
                .map(|n| d.nodes.binary_search(&n).expect("collected above") as NodeId);
            let shape = site.net.shape(r);
            if d.net.add_shape(a, b, shape.control, site.net.road_class(r)) {
                d.roads.push(r);
            }
        }
        d.net.rebuild_adjacency();
        d
    }

    pub fn node(&self, n: NodeId) -> Point {
        (self.net.node_x[n as usize], self.net.node_y[n as usize])
    }

    /// How many nodes and roads were there before the plan.
    pub fn old(&self) -> (usize, usize) {
        (self.nodes.len(), self.roads.len())
    }

    /// Whether a road of the plan leads nowhere.
    pub fn dangles(&self) -> bool {
        (self.nodes.len()..self.net.node_count())
            .any(|n| self.net.out_lanes(n as NodeId).len() == 1)
    }

    /// Road numbers up to here are taken.
    pub fn roads_here(&self) -> RoadId {
        self.net.road_slots() as RoadId
    }

    /// Every road as a line of points.
    pub fn line(&self, r: RoadId) -> Vec<Point> {
        let shape = self.net.shape(r);
        std::iter::once(shape.a)
            .chain(shape.segments().map(|(_, _, _, q)| q))
            .collect()
    }

    /// Lays `pieces`, one after another, all or nothing. False if one breaks a rule.
    pub fn lay(&mut self, pieces: &[Shape], class: RoadClass, rule: Rule) -> bool {
        self.lay_as(pieces, class, rule, false)
    }

    /// The same for pieces that turn back on each other: only the roads before them count.
    pub fn lay_loop(&mut self, pieces: &[Shape], class: RoadClass, rule: Rule) -> bool {
        self.lay_as(pieces, class, rule, true)
    }

    fn lay_as(&mut self, pieces: &[Shape], class: RoadClass, rule: Rule, whole: bool) -> bool {
        let mut plans = Vec::new();
        let mut net = self.net.clone();
        for &piece in pieces {
            let Some(plan) = snap::plan(&net, piece, None) else {
                return false;
            };
            let others = if whole { &self.net } else { &net };
            if !self.allows(&net, others, &plan, class, rule) {
                return false;
            }
            snap::apply(&mut net, &plan, class, |_, _| {});
            plans.push((self.for_city(plan), class));
        }
        net.rebuild_adjacency();
        self.net = net;
        self.laid.extend(plans);
        true
    }

    fn allows(
        &self,
        net: &RoadNetwork,
        others: &RoadNetwork,
        plan: &Plan,
        class: RoadClass,
        rule: Rule,
    ) -> bool {
        let land = self.site.land;
        if !rule.over && plan.stops.len() != 2 {
            return false;
        }
        let most = if rule.over { 2.0 } else { 1.0 } * ALONG_STREAM;
        if !self.along_streams
            && (plan.new_legs(net)).any(|(leg, _)| self.streams.under(leg) > most)
        {
            return false;
        }
        if land.refuses(net, plan).is_some() || land.bridged(net, plan) {
            return false;
        }
        let near: Vec<(Rect, Vec<Point>)> = (others.active_roads())
            .map(|r| {
                let shape = others.shape(r);
                let line = std::iter::once(shape.a).chain(shape.segments().map(|(_, _, _, q)| q));
                (shape_rect(shape), line.collect())
            })
            .collect();
        plan.new_legs(net).all(|(leg, joins)| {
            let len = leg.lengths().last().copied().unwrap_or(0.0);
            let (up, down) = land.climb(leg);
            up + down <= STEEP * len
                && apart(&near, leg, len, joins.map(|j| j != Join::New), rule.apart)
                && (self.site.clear)(leg, class)
        })
    }

    /// `plan` with the city's numbers.
    fn for_city(&self, mut plan: Plan) -> Plan {
        let city = self.site.net;
        for stop in &mut plan.stops {
            stop.join = match stop.join {
                Join::New => Join::New,
                Join::Node(n) => Join::Node(match self.nodes.get(n as usize) {
                    Some(&n) => n,
                    None => (city.node_count() + n as usize - self.nodes.len()) as NodeId,
                }),
                Join::Split(r) => Join::Split(match self.roads.get(r as usize) {
                    Some(&r) => r,
                    None => (city.road_slots() + r as usize - self.roads.len()) as RoadId,
                }),
            };
        }
        plan
    }

    /// Where a road ending at `p` would really end, if that is no farther than a stray step.
    pub fn settled(&self, p: Point) -> Option<(Point, Join)> {
        let Stop { x, y, join } = snap::snap_end(&self.net, p.0, p.1);
        let smooth = |n: NodeId| self.turn(n) > 0.9;
        match join {
            Join::Node(n) if dist((x, y), p) > 0.5 && !smooth(n) => None,
            _ => Some(((x, y), join)),
        }
    }

    /// The cosine of the bend where two roads join into one line; -1 at any other node.
    fn turn(&self, n: NodeId) -> f32 {
        let [a, b] = *self.net.out_lanes(n) else {
            return -1.0;
        };
        let away = |lane: u32| {
            let shape = self.net.shape(lane / 2);
            let t = if lane.is_multiple_of(2) {
                shape.tangent(0.0)
            } else {
                let t = shape.tangent(1.0);
                (-t.0, -t.1)
            };
            super::ring::unit(t)
        };
        -super::ring::dot(away(a), away(b))
    }

    /// Nodes where at least `arms` roads meet, or with 2 where a road only turns a corner, or ends.
    pub fn joints(&self, arms: usize) -> Vec<Point> {
        (0..self.net.node_count() as NodeId)
            .filter(|&n| {
                let out = self.net.out_lanes(n).len();
                out >= 3 || arms < 3 && (out == 1 || out == 2 && self.turn(n) < 0.88)
            })
            .map(|n| self.node(n))
            .collect()
    }

    /// How many roads meet at the node nearest `p`.
    pub fn arms(&self, p: Point) -> usize {
        self.net
            .nearest_junction(p.0, p.1, 1.0)
            .map_or(0, |n| self.net.out_lanes(n).len())
    }

    /// Whether one of the roads there before the plan ends at `p`.
    pub fn was_there(&self, p: Point) -> bool {
        (0..self.nodes.len() as NodeId).any(|n| dist(self.node(n), p) < 1.0)
    }

    /// The blocks that are mostly inside `region`, largest first.
    pub fn faces(&self, region: &[Point]) -> Vec<Face> {
        let blocks = Blocks::find(&self.net);
        let mut out: Vec<Face> = (0..blocks.len())
            .filter(|&b| overlap(blocks.outline(b), region) >= 0.5)
            .map(|b| Face {
                ring: blocks.outline(b).to_vec(),
                rect: blocks.rect(b),
                lived_in: lived_in(&blocks, b, self.site.fronts),
                whole: lived_in(&blocks, b, self.site.whole),
            })
            .collect();
        out.sort_by(|a, b| {
            let size = |f: &Face| Loop::new(&f.ring).area();
            size(b).total_cmp(&size(a))
        });
        out
    }
}

/// Whether `leg`, `len` metres long, keeps clear of every line, but for the ends that `join` one.
fn apart(near: &[(Rect, Vec<Point>)], leg: Shape, len: f32, join: [bool; 2], least: f32) -> bool {
    let [x0, y0, x1, y1] = shape_rect(leg);
    let around = [x0 - least, y0 - least, x1 + least, y1 + least];
    let near: Vec<&Vec<Point>> = (near.iter())
        .filter(|(rect, _)| intersects(*rect, around))
        .map(|(_, line)| line)
        .collect();
    let mut from = 0.0;
    leg.segments().all(|(_, a, _, b)| {
        let step = dist(a, b);
        let n = (step / 6.0).ceil().max(1.0) as u32;
        let fine = (1..=n).all(|k| {
            let s = from + step * k as f32 / n as f32;
            let ramp = |on: bool, s: f32| if on { SPREAD * s - 1.0 } else { least };
            let need = least.min(ramp(join[0], s)).min(ramp(join[1], len - s));
            let p = lerp(a, b, k as f32 / n as f32);
            need <= 0.0 || near.iter().all(|line| nearest(line, p).0 >= need)
        });
        from += step;
        fine
    })
}
