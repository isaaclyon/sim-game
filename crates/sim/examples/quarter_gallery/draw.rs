//! A quarter as a picture: lots by zone, roads, streams and the outline.
use std::fmt::Write;

use sim::World;
use sim::road::RoadClass;

const ZONES: [&str; 13] = [
    "none", "#9fd08a", "#4f9a48", "#8fb7e8", "#3f6fc0", "#e6d27a", "#c9a227", "", "", "#c58ad8",
    "#6fc7c7", "#5fb98a", "",
];

pub fn picture(w: &World, outline: &[(f32, f32)], x: f32, title: &str, out: &mut String) {
    let size = 640.0;
    let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
    for p in outline {
        lo = (lo.0.min(p.0), lo.1.min(p.1));
        hi = (hi.0.max(p.0), hi.1.max(p.1));
    }
    let span = (hi.0 - lo.0).max(hi.1 - lo.1) + 160.0;
    let k = size / span;
    let mid = ((lo.0 + hi.0) / 2.0, (lo.1 + hi.1) / 2.0);
    let at = |p: (f32, f32)| {
        let sx = (p.0 - mid.0) * k + size / 2.0;
        (x + sx, size / 2.0 - (p.1 - mid.1) * k)
    };
    let points = |line: &[f32]| {
        line.chunks_exact(2).fold(String::new(), |mut s, p| {
            let (x, y) = at((p[0], p[1]));
            write!(s, "{x:.1},{y:.1} ").unwrap();
            s
        })
    };
    writeln!(
        out,
        "<svg x='{x}' y='0' width='{size}' height='{size}' viewBox='{x} 0 {size} {size}'>\
         <rect x='{x}' width='{size}' height='{size}' fill='#f3f0e6'/>"
    )
    .unwrap();
    // The land, in squares of 8 m.
    let n = (span / 8.0) as i32;
    for (r, c) in (0..n).flat_map(|r| (0..n).map(move |c| (r, c))) {
        let p = (
            mid.0 - span / 2.0 + 8.0 * c as f32,
            mid.1 - span / 2.0 + 8.0 * r as f32,
        );
        let land = &w.land;
        let fill = if land.in_river(p) {
            "#9cc4e4".to_owned()
        } else if land.on_cliff(p) {
            "#a08c78".to_owned()
        } else if land.slope(p) > 0.02 {
            let v = 235 - (land.slope(p) * 300.0).min(90.0) as i32;
            format!("rgb({v},{v},{})", v - 20)
        } else {
            continue;
        };
        let (px, py) = at(p);
        let s = 8.0 * k + 0.5;
        writeln!(
            out,
            "<rect x='{px:.1}' y='{:.1}' width='{s:.1}' height='{s:.1}' fill='{fill}'/>",
            py - s
        )
        .unwrap();
    }
    let mut streams = Vec::new();
    let mut data = Vec::new();
    w.land.write_streams(&mut data);
    let mut i = 0;
    while i < data.len() {
        let n = data[i] as usize;
        let line: Vec<f32> = (data[i + 1..i + 1 + 3 * n].chunks_exact(3))
            .flat_map(|p| [p[0], p[1]])
            .collect();
        streams.push(line);
        i += 1 + 3 * n;
    }
    let mut lots = Vec::new();
    w.write_lot_outlines(&mut lots);
    let zones = w.lot_zones();
    let (mut i, mut l) = (0, 0);
    while i < lots.len() {
        let n = lots[i] as usize * 2;
        writeln!(
            out,
            "<polygon points='{}' fill='{}' stroke='#fff' stroke-width='.7'/>",
            points(&lots[i + 1..i + 1 + n]),
            ZONES[zones[l] as usize]
        )
        .unwrap();
        i += n + 1;
        l += 1;
    }
    for line in &streams {
        writeln!(
            out,
            "<polyline points='{}' fill='none' stroke='#4a90c8' stroke-width='{:.1}'/>",
            points(line),
            6.0 * k
        )
        .unwrap();
    }
    let ring: Vec<f32> = outline.iter().flat_map(|p| [p.0, p.1]).collect();
    writeln!(
        out,
        "<polygon points='{}' fill='none' stroke='#d33' stroke-dasharray='6 4'/>",
        points(&ring)
    )
    .unwrap();
    for r in w.roads.active_roads() {
        let len = w.roads.lane_len[2 * r as usize];
        let n = (len / 5.0).ceil() as u32 + 1;
        let line: Vec<f32> = (0..=n)
            .flat_map(|j| {
                let (x, y) = w.roads.lane_point(2 * r, len * j as f32 / n as f32, 0.0);
                [x, y]
            })
            .collect();
        let class = w.roads.road_class(r);
        let (width, colour) = match class {
            RoadClass::Main => (13.0, "#444"),
            RoadClass::TreeLined => (9.0, "#476b46"),
            RoadClass::BusLanes => (13.0, "#8a3b2e"),
            RoadClass::Pedestrian => (9.0, "#cbb89d"),
            _ => (8.0, "#777"),
        };
        writeln!(
            out,
            "<polyline points='{}' fill='none' stroke='{colour}' stroke-width='{:.1}' stroke-linecap='round'/>",
            points(&line),
            width * k
        )
        .unwrap();
    }
    writeln!(
        out,
        "<text x='{}' y='20' font-size='14'>{title}</text></svg>",
        x + 8.0
    )
    .unwrap();
}

/// One picture in a file of its own.
#[allow(dead_code)]
pub fn one(w: &World, outline: &[(f32, f32)], title: &str, file: &str) {
    let mut out = String::from(
        "<svg xmlns='http://www.w3.org/2000/svg' width='640' height='640' font-family='sans-serif'>",
    );
    picture(w, outline, 0.0, title, &mut out);
    out.push_str("</svg>");
    std::fs::write(file, out).expect("a picture");
}
