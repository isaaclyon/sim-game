//! A save says what land to make and how large, so a short one could ask for hours of work. These
//! are signed as real ones are; `Invalid` rather than `OtherLand` shows no land was made for them.
use super::*;
use crate::land::{MapKind, MapSettings, Source};

/// A town on hills whose map is `cols` × `rows` zone cells.
fn sized(cols: u32, rows: u32) -> World {
    let mut w = World::on_map(MapKind::Hills, Config::default(), 1, 1);
    w.zones.cols = cols;
    w.zones.rows = rows;
    w.zones.cells = vec![0; cols as usize * rows as usize];
    w.pollution = crate::pollution::Pollution::covering(&w.zones);
    w
}

#[test]
fn a_map_larger_than_any_real_one_is_refused_before_its_land_is_made() {
    for (cols, rows) in [(2, 100_000), (100_000, 2), (2, 5_000_000), (1_251, 1)] {
        let w = sized(cols, rows);
        assert_eq!(refused(&w), SaveError::Invalid("map size"), "{cols} {rows}");
    }
}

#[test]
fn a_map_far_from_the_origin_is_refused() {
    for (x, y) in [(1e5, 0.0), (0.0, -1e9), (1e30, 0.0), (0.0, f32::MAX)] {
        let mut w = sized(100, 100);
        (w.zones.x0, w.zones.y0) = (x, y);
        w.pollution = crate::pollution::Pollution::covering(&w.zones);
        assert_eq!(refused(&w), SaveError::Invalid("map size"), "{x} {y}");
    }
}

#[test]
fn settings_past_their_scale_are_refused() {
    let settings = MapSettings {
        relief: 101,
        ..MapSettings::default()
    };
    let mut w = World::on_custom(settings, Config::default(), 1, 1);
    let source = Source::Custom { settings, seed: 1 };
    w.land = Land::made(source, w.bounds(), false);
    assert_eq!(refused(&w), SaveError::Invalid("map settings"));
}

#[test]
fn the_games_own_maps_are_within_the_limit() {
    let w = World::on_map(MapKind::Hills, Config::default(), 76, 76);
    assert_eq!(w.bounds(), [-480., -480., 9480., 9480.]);
    assert!(World::load(&w.save().unwrap()).is_ok());
}
