//! The same seed gives the same land natively and in WASM. `pinned.txt` has a hash per map that
//! both check: this test, and `web/tests/same-land.test.mjs` for the WASM build. After an intended
//! change to what seeds make, refresh it with `BLESS_LAND=1 cargo test -p sim --test land`.

use sim::land::{MapKind, MapSettings};
use sim::{Config, World};

const PINNED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/land/pinned.txt");

/// FNV-1a over the bytes of the outline, the heights, then the heights and the water past the map
/// and the streams, as the page is sent them.
fn hash(world: &World) -> u32 {
    let mut outline = Vec::new();
    world.land.write_river(&mut outline);
    let outline = outline.iter().flat_map(|v| v.to_le_bytes());
    let heights = world.land.heights().iter().flat_map(|v| v.to_le_bytes());
    let (mut far, mut water, mut streams) = (Vec::new(), Vec::new(), Vec::new());
    world.land.write_beyond_heights(&mut far);
    world.land.write_beyond_water(&mut water);
    world.land.write_streams(&mut streams);
    let far = far.iter().flat_map(|v| v.to_le_bytes());
    let water = water.iter().flat_map(|v| v.to_le_bytes());
    let streams = streams.iter().flat_map(|v| v.to_le_bytes());
    (outline
        .chain(heights)
        .chain(far)
        .chain(water)
        .chain(streams))
    .fold(0x811c_9dc5, |h, byte| {
        (h ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

/// The map a line names: `kind <MapKind> <seed>`, or `custom <settings, eight numbers> <seed>`.
fn make(line: &[&str]) -> World {
    let n: Vec<u8> = (line[1].split(',')).map(|v| v.parse().unwrap()).collect();
    let cfg = Config {
        seed: line[2].parse().unwrap(),
        ..Config::default()
    };
    if line[0] == "kind" {
        return World::on_map(MapKind::from_u8(n[0]).unwrap(), cfg, 60, 60);
    }
    let settings = MapSettings {
        water: n[0],
        shoreline: n[1],
        lakes: n[2],
        relief: n[3],
        cliffs: n[4],
        forest: n[5],
        warmth: n[6],
        lushness: n[7],
    };
    World::on_custom(settings, cfg, 60, 60)
}

#[test]
fn seeds_make_the_pinned_land() {
    let bless = std::env::var_os("BLESS_LAND").is_some();
    let (mut out, mut wrong) = (String::new(), Vec::new());
    for line in std::fs::read_to_string(PINNED).unwrap().lines() {
        let words: Vec<&str> = line.split(' ').collect();
        let found = format!("{:08x}", hash(&make(&words)));
        if words.get(3) != Some(&found.as_str()) {
            wrong.push(format!("{line}: found {found}"));
        }
        out += &format!("{} {found}\n", words[..3].join(" "));
    }
    if bless {
        std::fs::write(PINNED, out).unwrap();
        return;
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
