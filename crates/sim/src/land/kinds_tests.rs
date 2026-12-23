//! Every kind of map over many seeds (ADR 0080).
use super::kind::{TRIES, attempt};
use super::*;

const MAP: Rect = [-480.0, -480.0, 7560.0, 7560.0];
const MADE: [MapKind; 3] = [MapKind::Delta, MapKind::Confluence, MapKind::RiverBend];

/// `cargo test -p sim --release land::kinds_tests::pictures -- --ignored` writes /tmp/maps/*.pgm.
#[test]
#[ignore = "draws pictures to look at"]
fn pictures() {
    std::fs::create_dir_all("/tmp/maps").unwrap();
    for kind in MapKind::ALL.into_iter().skip(1) {
        let (mut most, mut all) = (0, 0);
        let start = 0;
        for seed in start..start + 300u64 {
            let [cols, rows] = grid_size(MAP);
            if MADE.contains(&kind) {
                let k = (0..TRIES)
                    .find(|&k| {
                        let (h, n) = attempt(kind, seed, k, MAP, cols, rows);
                        let why = check::playable(&h, cols, rows, n);
                        if let Err(why) = why {
                            println!("{kind:?} {seed} try {k}: {why}");
                        }
                        why.is_ok()
                    })
                    .unwrap();
                most = most.max(k);
                all += k;
            }
            if seed < 12 {
                let land = Land::new(kind, seed, MAP);
                let mut out = format!("P5 {cols} {rows} 255\n").into_bytes();
                for j in (0..rows).rev() {
                    for i in 0..cols {
                        let h = land.heights[(j * cols + i) as usize];
                        let mid = i.abs_diff(cols / 2) < 3 && j.abs_diff(rows / 2) < 3;
                        out.push(if mid {
                            0
                        } else if h < EDGE {
                            90
                        } else {
                            220
                        });
                    }
                }
                std::fs::write(format!("/tmp/maps/{kind:?}-{seed:02}.pgm"), out).unwrap();
            }
        }
        println!("{kind:?}: most {most}, total {all}");
    }
}
