//! What may go wrong on the way in or out (ADR 0104): nobody and no home is lost or counted twice.

mod commuters;
mod connections;
pub(super) use commuters::works;

use std::collections::BTreeSet;

use super::{Errand, World, ways_in};
use crate::Config;
use crate::agents::AgentState;
use crate::building::BuildingId;
use crate::land::MapKind;
use crate::power::PlantKind;
use crate::road::RoadClass;
use crate::water::WaterKind;
use crate::world::Command;
use crate::zone::{Pick, Zone};

/// A flat map with a road across it, and one with a road that ends near the middle.
const SEEDS: [u64; 2] = [1, 3];

pub(super) struct Town {
    pub w: World,
    street: [f32; 4],
}

impl Town {
    /// The suggested first street, a grid of `size` blocks each way at its end, and `zone` on all
    /// blocks but every third row, which has shops.
    pub fn new(seed: u64, size: i32, zone: Zone) -> Self {
        let cfg = Config {
            seed,
            ..Config::default()
        };
        let mut w = World::on_map(MapKind::Flat, cfg, 60, 60).with_outside_road();
        w.apply(Command::UnlockAll);
        let mut s = Vec::new();
        w.write_first_street(&mut s);
        let mut town = Self {
            w,
            street: [s[0], s[1], s[2], s[3]],
        };
        assert!(town.link());
        let (ux, uy) = town.ahead();
        assert!(town.w.apply(Command::BuildGrid {
            ox: s[2],
            oy: s[3],
            ux,
            uy,
            cell: 80.0,
            cols: size,
            rows: size,
            class: RoadClass::Street,
            bend: false,
        }));
        for row in 0..size {
            let shops = row % 3 == 1;
            town.paint(row, size, if shops { Zone::CommercialLow } else { zone });
        }
        town
    }

    fn ahead(&self) -> (f32, f32) {
        let [ax, ay, bx, by] = self.street;
        let len = (bx - ax).hypot(by - ay);
        ((bx - ax) / len, (by - ay) / len)
    }

    /// `u` metres on from the end of the first street and `v` to its left.
    pub fn at(&self, u: f32, v: f32) -> (f32, f32) {
        let ((ux, uy), [.., bx, by]) = (self.ahead(), self.street);
        (bx + ux * u - uy * v, by + uy * u + ux * v)
    }

    pub fn paint(&mut self, row: i32, size: i32, zone: Zone) {
        let v = 40.0 + 80.0 * row as f32;
        let path = (0..size).map(|c| self.at(40.0 + 80.0 * c as f32, v));
        let path = path.collect();
        let pick = Pick::Block;
        self.w.apply(Command::ZoneSweep { pick, path, zone });
    }

    pub fn link(&mut self) -> bool {
        let [ax, ay, bx, by] = self.street;
        let class = RoadClass::Street;
        self.w.apply(Command::BuildRoad {
            ax,
            ay,
            bx,
            by,
            class,
        })
    }

    pub fn cut(&mut self) -> bool {
        let [ax, ay, bx, by] = self.street;
        let (x, y) = ((ax + bx) / 2.0, (ay + by) / 2.0);
        self.w.apply(Command::DeleteRoad { x, y })
    }

    /// Runs on, looking at everybody every second and at a copy from a save now and then.
    pub fn run(&mut self, seconds: u32) {
        for s in 0..seconds {
            for _ in 0..10 {
                self.w.tick();
            }
            whole(&self.w);
            if s % 37 == 5 {
                let mut back = World::load(&self.w.save().unwrap()).expect("consistent");
                assert_eq!(back.state_hash(), self.w.state_hash());
                for _ in 0..7 {
                    back.tick();
                    self.w.tick();
                }
                assert_eq!(back.state_hash(), self.w.state_hash());
            }
        }
    }

    fn until_coming(&mut self, n: usize) -> Vec<BuildingId> {
        for _ in 0..600 {
            self.run(1);
            let bound = self.bound();
            if bound.len() >= n {
                return bound;
            }
        }
        panic!("nobody set out");
    }

    /// The buildings families are on their way to.
    fn bound(&self) -> Vec<BuildingId> {
        let homes: BTreeSet<_> = (self.w.outside.expected.iter())
            .map(|&h| self.w.homes.building[h as usize])
            .collect();
        homes.into_iter().collect()
    }

    /// In the end every home that can be lived in is.
    fn fills(&mut self) {
        self.run(1500);
        let w = &self.w;
        let empty = (w.residents.vacant.iter())
            .filter(|&&h| w.building_fills_vacancies(w.homes.building[h as usize]))
            .count();
        assert!(empty * 8 <= w.homes.building.len(), "{empty} stay empty");
        assert!(w.residents.population > 0);
    }

    fn leaving(&self) -> usize {
        self.w.outside.count(Errand::MovingOut)
    }
}

/// Every resident is in one household with one home, and every empty home is asked for once or has
/// one family on its way.
fn whole(w: &World) {
    let mut people = 0;
    let mut homes = BTreeSet::new();
    let mut seen = BTreeSet::new();
    for hh in 0..w.households.active.len() {
        if !w.households.active[hh] {
            continue;
        }
        let home = w.households.home[hh];
        assert!(homes.insert(home), "two households in a home");
        assert_eq!(w.homes.household[home as usize], Some(hh as u32));
        for &c in &w.households.members[hh] {
            assert!(w.citizens.active[c as usize] && seen.insert(c));
            people += 1;
        }
    }
    assert_eq!(people, w.residents.population);
    assert_eq!(
        w.citizens.active.iter().filter(|&&a| a).count(),
        people as usize
    );
    assert!(w.vacancies_hold());
    let kept: Vec<_> = (w.outside.cars.iter())
        .filter_map(|c| super::Outside::bound_for(c.errand))
        .collect();
    let once: BTreeSet<_> = kept.iter().copied().collect();
    assert_eq!(once.len(), kept.len(), "two families for a home");
    assert_eq!(once, w.outside.expected);
    // Each commuter is in one place, with at most one car, and in nobody's way (ADR 0106).
    w.check_outside().expect("commuters");
    let asked: BTreeSet<_> = w.residents.arrivals.iter().map(|r| r.0.1).collect();
    for h in &w.residents.vacant {
        assert!(asked.contains(h) || once.contains(h), "home {h} forgotten");
    }
}

#[test]
fn homes_rezoned_or_closing_on_the_way() {
    for seed in SEEDS {
        let mut t = Town::new(seed, 3, Zone::ResidentialLow);
        t.until_coming(4);
        t.paint(0, 3, Zone::IndustrialLow);
        t.run(60);
        t.until_coming(1);
        t.paint(2, 3, Zone::None);
        t.run(300);
        assert!(t.bound().is_empty());
        t.paint(0, 3, Zone::ResidentialLow);
        t.paint(2, 3, Zone::ResidentialLow);
        t.fills();
    }
}

#[test]
fn undo_and_redo_of_the_street_they_are_on() {
    for seed in SEEDS {
        let mut t = Town::new(seed, 3, Zone::ResidentialLow);
        t.until_coming(4);
        for wait in [0, 3, 11, 26, 7, 2] {
            assert!(t.cut());
            t.run(wait);
            assert!(t.w.apply(Command::Undo));
            t.run(wait + 5);
            assert!(t.w.apply(Command::Redo));
            t.run(wait);
            assert!(t.w.apply(Command::Undo));
            t.run(20);
        }
        t.fills();
    }
}

#[test]
fn homes_on_fire_on_the_way() {
    let mut t = Town::new(SEEDS[0], 3, Zone::ResidentialLow);
    for b in t.until_coming(5) {
        let until = t.w.totals.tick + 100;
        t.w.start_fire(b, until);
    }
    t.run(200);
    t.fills();
}

#[test]
fn power_or_water_lost_on_the_way() {
    let mut t = Town::new(SEEDS[0], 3, Zone::ResidentialHigh);
    let mut place = |u: f32, v: f32, plant: bool| {
        let (x, y) = t.at(u, v);
        let placed = t.w.apply(if plant {
            Command::PlacePlant {
                kind: PlantKind::Coal,
                x,
                y,
            }
        } else {
            Command::PlaceWater {
                kind: WaterKind::Pump,
                x,
                y,
            }
        });
        assert!(placed, "plant {plant}");
        let mut out = Vec::new();
        if plant {
            t.w.write_plant_snapshot(&mut out);
        } else {
            t.w.write_water_pieces(&mut out);
        }
        (out[1], out[2])
    };
    let plant = place(-60.0, 60.0, true);
    let pump = place(-60.0, 200.0, false);
    for (x, y) in [plant, pump] {
        t.until_coming(2);
        assert!(t.w.apply(Command::DeleteRoad { x, y }));
        t.run(250);
        assert!(t.w.apply(Command::Undo));
        t.run(100);
    }
    t.fills();
}

#[test]
fn a_fast_growing_town_on_one_street_does_not_jam() {
    let mut t = Town::new(SEEDS[0], 7, Zone::ResidentialLow);
    // No power plant is needed for a village's first homes only.
    let (x, y) = t.at(-60.0, 100.0);
    assert!(t.w.apply(Command::PlacePlant {
        kind: PlantKind::Coal,
        x,
        y,
    }));
    t.run(1500);
    let s = t.w.stats();
    assert!(s.population > 300, "{}", s.population);
    assert!(s.despawned_stuck < 20, "{} stuck", s.despawned_stuck);
    // And one on a street that nothing gets out of recovers.
    for _ in 0..4 {
        t.cut();
        t.run(4);
        t.link();
        t.run(60);
    }
    t.run(300);
}

#[test]
fn many_households_leave_at_once() {
    for seed in SEEDS {
        let mut t = Town::new(seed, 5, Zone::ResidentialLow);
        t.run(1200);
        let before = t.w.residents.population;
        assert!(before > 80, "{before}");
        for row in 0..5 {
            t.paint(row, 5, Zone::None);
        }
        let mut most = 0;
        for _ in 0..60 {
            t.run(10);
            most = most.max(t.leaving());
        }
        assert!(most > 3 && most <= super::LEAVING, "{most} leaving at once");
        t.run(1500);
        assert_eq!((t.w.residents.population, t.leaving()), (0, 0));
    }
}

/// A save somebody edited may hold any roads. One whose road from outside is no line from gate to
/// gate would lead its cars round for ever.
#[test]
fn a_save_with_a_looping_road_from_outside_is_refused() {
    let cfg = Config::default;
    let line = [(0, 1), (1, 2), (2, 3)];
    let world = |roads: &[(u32, u32)]| {
        let mut net = crate::road::RoadNetwork::default();
        for (x, y) in [(0.0, 0.0), (400.0, 0.0), (800.0, 200.0), (800.0, -200.0)] {
            net.add_node(x, y);
        }
        for &(a, b) in roads {
            net.add_road(a, b, RoadClass::Outside);
        }
        let mut w = World::new(cfg(), net, crate::rng::Rng::new(1));
        w.outside.gates = vec![(0.0, 0.0)];
        w.outside.tails = vec![Vec::new()];
        w.outside.rng = Some(crate::rng::Rng::new(1));
        w
    };
    let opens = |w: &World| World::load(&w.save().unwrap()).is_ok();
    assert!(opens(&world(&line)));
    let mut looping = world(&[(0, 1), (1, 2), (2, 3), (3, 1)]);
    assert!(!opens(&looping), "a loop");
    // Should one get in all the same, the game goes on.
    looping.fill_outside_road();
    for _ in 0..600 {
        looping.tick();
    }
    assert!(!opens(&world(&[(0, 1), (2, 3)])), "a piece of its own");
    assert!(!opens(&world(&[(0, 1), (1, 2), (1, 3)])), "a fork");
    assert!(!opens(&world(&[(1, 2), (2, 3)])), "no road at the gate");
    let mut short = world(&line);
    short.outside.gates.push((800.0, 200.0));
    short.outside.tails.push(Vec::new());
    assert!(!opens(&short), "a second gate on the way");
}

#[test]
fn a_new_town_with_a_road_in_is_never_told_it_has_none() {
    for seed in SEEDS {
        let mut t = Town::new(seed, 3, Zone::ResidentialLow);
        let mut homes = 0;
        for _ in 0..1200 {
            t.w.tick();
            homes = homes.max(t.w.homes.building.len());
            assert_eq!(t.w.homes_without_way_in().len(), 0);
            // As a player does while the first houses go up.
            if t.w.tick_count() == 300 {
                assert!(t.cut() && t.link());
                assert_eq!(t.w.homes_without_way_in().len(), 0);
            }
        }
        assert!(homes > 0);
    }
}

#[test]
fn families_wait_while_cars_stand_on_the_road_in() {
    let mut t = Town::new(SEEDS[0], 5, Zone::ResidentialLow);
    // Until enough cars pass by and the first home stands.
    while t.w.outside.cars.len() < 2 * ways_in::STANDING || t.w.homes.building.is_empty() {
        t.w.tick();
    }
    let on: Vec<usize> = (t.w.outside.cars.iter())
        .map(|c| c.agent as usize)
        .filter(|&a| t.w.agents.state[a] == AgentState::Driving)
        .filter(|&a| t.w.roads.lane_class(t.w.agents.lane[a]) == RoadClass::Outside)
        .collect();
    let stop = |w: &mut World, n| on[..n].iter().for_each(|&a| w.agents.speed[a] = 0.0);
    stop(&mut t.w, ways_in::STANDING - 1);
    assert!(!t.w.way_in_is_full());
    stop(&mut t.w, ways_in::STANDING);
    assert!(t.w.way_in_is_full());
    let before = t.w.outside.cars.len();
    t.w.outside.next_in = 0;
    assert!(t.w.send_for_household(0).is_some_and(|s| s > 0.0));
    assert_eq!(t.w.outside.cars.len(), before);
    assert!(t.w.outside.next_in > 0, "kept back for another reason");
}
