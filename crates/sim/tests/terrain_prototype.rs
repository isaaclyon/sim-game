//! The terrain prototype (docs/explorations/realistic-terrain.md): not used by the game.
use sim::land::prototype::{Made, Recipe, raise};
use sim::land::{CLIFF_GRADE, Land, MapKind, MapSettings};
use sim::{Config, World};

const SIZE: u32 = 60;

fn made(recipe: &Recipe, seed: u64) -> (Land, Made) {
    let cfg = Config {
        seed,
        ..Config::default()
    };
    let world = if recipe.name == "alpine" {
        let settings = MapSettings {
            water: 35,
            shoreline: 0,
            lakes: 60,
            relief: 90,
            cliffs: 70,
            forest: 85,
            warmth: 12,
            lushness: 70,
        };
        World::on_custom(settings, cfg, SIZE, SIZE)
    } else {
        World::on_map(MapKind::Hills, cfg, SIZE, SIZE)
    };
    let out = raise(&world.land, seed, recipe, 5);
    (world.land, out)
}

fn hash(heights: &[i16]) -> u64 {
    heights.iter().fold(0xcbf2_9ce4_8422_2325, |h, &v| {
        (h ^ u64::from(v as u16)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Saves could hold a seed instead of heights only if every build makes the same land. The number
/// is the same in native test, native release and WASM builds.
#[test]
fn every_build_makes_the_same_land() {
    let (_, alpine) = made(&Recipe::ALPINE, 3);
    assert_eq!(
        hash(alpine.wide(5000.0).heights()),
        2_647_479_561_248_878_083,
        "the recipe changed, or this build rounds differently"
    );
}

#[test]
fn worn_land_keeps_its_water_a_level_start_and_no_pits() {
    let (old, new) = made(&Recipe::ROLLING, 7);
    let (a, b) = (old.heights(), new.land.heights());
    assert!((0..a.len()).all(|k| (a[k] < 0) == (b[k] < 0) && (a[k] >= 0 || a[k] == b[k])));
    let e = new.land.edges();
    let middle = ((e[0] + e[2]) / 2.0, (e[1] + e[3]) / 2.0);
    for d in [-200.0, 0.0, 200.0] {
        let p = (middle.0 + d, middle.1 - d);
        assert!(!new.land.in_river(p) && new.land.slope(p) < 0.02);
    }
    let w = ((e[2] - e[0]) / 16.0) as usize + 1;
    let pits = (w + 1..b.len() - w - 1)
        .filter(|k| (1..w - 1).contains(&(k % w)) && b[*k] > 0)
        .filter(|&k| {
            [1, w - 1, w, w + 1]
                .iter()
                .all(|d| b[k - d] > b[k] && b[k + d] > b[k])
        })
        .count();
    assert_eq!(pits, 0);
}

#[test]
fn land_carries_on_across_the_edge_of_the_map() {
    let (_, new) = made(&Recipe::ALPINE, 3);
    let e = new.land.edges();
    for k in 0..500 {
        let y = e[1] + 16.0 * k as f32;
        let step = (new.land.height((e[2], y)) - new.height((e[2] + 16.0, y))).abs();
        assert!(
            new.land.in_river((e[2], y)) || step < 16.0 * 2.0 * CLIFF_GRADE,
            "{step} m at {y}"
        );
    }
}
