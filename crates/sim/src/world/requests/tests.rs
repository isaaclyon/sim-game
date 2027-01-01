use super::*;
use crate::road::RoadClass;
use crate::{Command, Config, Zone};

const SPACING: f32 = 120.0;

/// A town of `size` by `size` blocks of homes, every other lot row of it left open, `days` old.
fn town(size: u32, days: u32) -> World {
    let mut w = World::empty(
        Config {
            seed: 3,
            ignore_demand: true,
            ..Config::default()
        },
        40,
        40,
    );
    w.apply(Command::UnlockAll);
    let side = size as f32 * SPACING;
    for k in 0..=size {
        let at = k as f32 * SPACING;
        for (a, b) in [((0.0, at), (side, at)), ((at, 0.0), (at, side))] {
            w.apply(Command::BuildRoad {
                ax: a.0,
                ay: a.1,
                bx: b.0,
                by: b.1,
                class: RoadClass::Street,
            });
        }
    }
    for (x, y) in (0..size).flat_map(|x| (0..size).map(move |y| (x, y))) {
        // One block in nine stays open.
        if x % 3 == 1 && y % 3 == 1 {
            continue;
        }
        w.apply(Command::FillBlock {
            x: (x as f32 + 0.5) * SPACING,
            y: (y as f32 + 0.5) * SPACING,
            zone: Zone::ResidentialLow,
        });
    }
    hours(&mut w, days * 24);
    w
}

fn hours(w: &mut World, hours: u32) {
    for _ in 0..w.hours_to_ticks(u64::from(hours)) {
        w.tick();
    }
}

fn wishes(w: &World) -> Vec<Request> {
    (w.requests.open.iter().filter(|r| r.ask.is_wish()).cloned()).collect()
}

fn build(w: &mut World, r: &Request) -> bool {
    let (x, y) = r.spot.expect("a spot");
    w.apply(match r.piece() {
        Piece::Park(kind) => Command::PlacePark { kind, x, y },
        Piece::School(kind) => Command::PlaceSchool { kind, x, y },
    })
}

#[test]
fn people_ask_for_a_park_where_there_is_room_and_say_later_who_went() {
    let mut w = town(6, 2);
    let r = wishes(&w).first().cloned().expect("a wish");
    assert!(r.helped >= MIN_WISH, "{r:?}");
    let at = r.spot.and_then(|p| w.piece_site(r.piece(), p)).unwrap();
    assert_eq!(w.buildings_under(at), 0);
    let before = w.seekers(Ask::Park).len();
    assert!(build(&mut w, &r));
    assert!(wishes(&w).iter().all(|o| o.id != r.id));
    let b = *w.parks.building.last().unwrap();
    let (asked, been) = w.asked_for(b).unwrap();
    assert_eq!((asked, been), (r.helped, 0));
    assert_eq!(w.seekers(Ask::Park).len(), before - asked as usize);
    assert!(w.request_news().is_empty());
    hours(&mut w, TOLD_FROM_H as u32 + 1);
    let (asked, been) = w.asked_for(b).unwrap();
    assert!(been > 0 && been <= asked, "{been} of {asked}");
    assert_eq!(w.request_news(), [b, Ask::Park as u32, asked, been]);
    hours(&mut w, 24);
    assert!(w.request_news().is_empty());
    assert!(w.asked_for(b).is_some());
}

#[test]
fn only_two_wishes_wait_at_once_and_they_come_one_at_a_time() {
    let mut w = town(9, 1);
    let mut most = 0;
    for _ in 0..96 {
        let before = wishes(&w).len();
        hours(&mut w, 1);
        let now = wishes(&w).len();
        assert!(now <= before + 1);
        most = most.max(now);
    }
    assert_eq!(most, MOST_WISHES);
}

#[test]
fn a_wish_turned_down_is_not_repeated_but_a_shortage_is() {
    let mut w = town(5, 2);
    let wish = wishes(&w).first().cloned().expect("a wish");
    let others: Vec<u32> = w.requests.open.iter().map(|r| r.id).collect();
    assert!(w.apply(Command::NotNow { request: wish.id }));
    assert!(!w.apply(Command::NotNow { request: wish.id }));
    hours(&mut w, 72);
    for r in wishes(&w).iter().filter(|r| !others.contains(&r.id)) {
        let near = dist(r.spot.unwrap(), wish.spot.unwrap()) < NEARBY_M;
        assert!(
            !near || r.helped >= wish.helped * AGAIN,
            "{r:?} after {wish:?}"
        );
    }
    let schools = |w: &World| {
        (w.requests
            .open
            .iter()
            .filter(|r| r.ask == Ask::PrimarySchool)
            .cloned())
        .next()
    };
    let short = schools(&w).expect("children without a seat");
    assert!(short.count >= MIN_CHILDREN && short.helped <= short.count);
    assert!(w.apply(Command::NotNow { request: short.id }));
    hours(&mut w, SHORTAGE_AGAIN_H as u32 - 1);
    assert!(schools(&w).is_none());
    hours(&mut w, 2);
    assert!(schools(&w).is_some());
}

#[test]
fn a_school_built_anywhere_that_helps_answers_the_request() {
    let mut w = town(5, 2);
    let r = (w
        .requests
        .open
        .iter()
        .find(|r| r.ask == Ask::PrimarySchool)
        .cloned())
    .unwrap();
    let (x, y) = r.spot.unwrap();
    assert!(w.apply(Command::PlaceSchool {
        kind: SchoolKind::Primary,
        x: x + 60.0,
        y,
    }));
    assert!(w.requests.open.iter().all(|o| o.id != r.id));
    hours(&mut w, 2);
    let b = *w.schools.building.last().unwrap();
    let (asked, seated) = w.asked_for(b).unwrap();
    assert!(seated * 10 >= asked * 9, "{seated} of {asked}");
    assert!(w.requests.open.iter().all(|o| o.ask != Ask::PrimarySchool));
}

#[test]
fn requests_are_saved_and_asking_about_them_changes_nothing() {
    let mut w = town(5, 2);
    let r = wishes(&w).first().cloned().unwrap();
    build(&mut w, &r);
    hours(&mut w, 24);
    let hash = w.state_hash();
    let mut out = Vec::new();
    w.write_requests(&mut out);
    assert_eq!(out.len(), w.requests.open.len() * REQUEST_STRIDE);
    w.write_help(r.piece(), 60.0, 10.0, &mut out);
    assert!(out.len() > 2);
    for r in &w.requests.open {
        assert!(!w.request_people(r.id, 5).is_empty());
    }
    assert_eq!(w.state_hash(), hash);
    let mut loaded = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(loaded.requests.open, w.requests.open);
    hours(&mut w, 6);
    hours(&mut loaded, 6);
    assert_eq!(loaded.state_hash(), w.state_hash());
}

/// `cargo test -p sim --release --lib requests -- --ignored --nocapture`
#[test]
#[ignore = "prints how long a look takes"]
fn how_long_a_look_takes() {
    let mut w = town(18, 2);
    let n = w.stats().population;
    for _ in 0..5 {
        w.requests.next_look = 0;
        #[allow(clippy::disallowed_methods)] // Printed only.
        let t = std::time::Instant::now();
        w.tick_requests();
        println!(
            "{n} people, {} open: {:?}",
            w.requests.open.len(),
            t.elapsed()
        );
    }
}

#[test]
fn a_park_answers_only_the_wish_of_those_it_reaches() {
    let mut w = town(9, 4);
    let [first, second] = <[Request; 2]>::try_from(wishes(&w)).expect("two wishes");
    assert!(build(&mut w, &first));
    let left = wishes(&w);
    assert_eq!(left.len(), 1, "{left:?}");
    assert_eq!(left[0].id, second.id);
    hours(&mut w, 2);
    assert_eq!(wishes(&w)[0].id, second.id);
}
