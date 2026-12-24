#![allow(clippy::disallowed_methods, clippy::print_stdout)]
use sim::{Command, World, road::RoadClass};
use std::time::Instant;
fn main() {
    let bytes = std::fs::read("/tmp/vb-m-grid-fix-2.city").unwrap();
    let mut w = World::load(&bytes).unwrap();
    w.apply(Command::UnlockAll);
    let [x0, y0, x1, y1] = w.roads.bounds();
    let k = 13u32;
    let f = |m: u32| ((k * m + 7) % 41) as f32 / 41.0;
    let (x, y) = (x0 + (x1 - x0) * f(13), y0 + (y1 - y0) * f(29));
    println!("{x} {y} bounds {x0} {y0} {x1} {y1} roads {} agents {}", w.roads.road_count(), w.agent_count());
    let raw = [x, y, 0.0, x + 90.0, y + 55.0, 0.0];
    println!("{:?}", w.draft_command(&raw, RoadClass::Street));
    for _ in 0..30 {
        let t = Instant::now();
        w.apply(Command::BuildRoad { ax: x, ay: y, bx: x + 90.0, by: y + 55.0, class: RoadClass::Street });
        print!("{:.0} ", t.elapsed().as_secs_f64() * 1000.0);
        w.apply(Command::Undo);
    }
    println!();
}
