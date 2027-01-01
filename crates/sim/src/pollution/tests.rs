use super::*;

fn grid(cols: u32, rows: u32) -> Pollution {
    let zones = ZoneGrid::covering([0.0, 0.0, 0.0, 0.0]);
    let mut p = Pollution::covering(&zones);
    p.cols = cols;
    p.rows = rows;
    let n = (cols * rows) as usize;
    p.ground = vec![0; n];
    p.air = vec![0; n];
    p.noise = vec![0; n];
    p.land = vec![LAND_BASE_BYTE; n];
    p
}

#[test]
fn the_grid_lines_up_with_the_zone_grid() {
    let zones = ZoneGrid::covering([0.0, 0.0, 100.0, 50.0]);
    let p = Pollution::covering(&zones);
    assert_eq!((p.x0, p.y0), (zones.x0, zones.y0));
    assert_eq!(p.cols, zones.cols.div_ceil(4));
    // Zone cell (5, 9) sits in pollution cell (1, 2).
    let index = 9 * zones.cols + 5;
    assert_eq!(
        p.cell_of_zone_cell(index, zones.cols),
        2 * p.cols as usize + 1
    );
    let (x, y) = zones.centre(index);
    assert_eq!(p.cell_at(x, y), Some(2 * p.cols as usize + 1));
}

#[test]
fn spreading_falls_off_with_distance_and_stops_at_the_radius() {
    let mut src = vec![0.0; 81];
    src[4 * 9 + 4] = 1.0;
    let out = field::spread(&src, 9, 9, 2);
    assert_eq!(out[4 * 9 + 4], 1.0);
    assert!(out[4 * 9 + 5] < 1.0 && out[4 * 9 + 5] > out[4 * 9 + 6]);
    assert!(out[4 * 9 + 6] > 0.0);
    assert_eq!(out[4 * 9 + 7], 0.0);
    assert_eq!(
        out[4 * 9 + 3],
        out[3 * 9 + 4],
        "the same in every direction"
    );
}

#[test]
fn ground_rises_under_sources_and_fades_slowly_after() {
    let mut p = grid(3, 1);
    let mut src = p.sources();
    src.deposit(0, GroundSource::Under);
    src.deposit(1, GroundSource::Beside);
    let mut rises = 0;
    while p.ground[0] < GROUND_MAX {
        p.update(&src);
        rises += 1;
    }
    assert_eq!(p.ground[1], GROUND_MAX / 2, "beside caps at half");
    assert_eq!(p.ground[2], 0);
    let clean = p.sources();
    let mut falls = 0;
    while p.ground[0] > 0 {
        p.update(&clean);
        falls += 1;
    }
    assert!(
        falls > 4 * rises,
        "fades much slower ({falls}) than it rises ({rises})"
    );
}

#[test]
fn pollution_lowers_land_value_and_bumps_the_version() {
    let mut p = grid(1, 1);
    p.update(&p.sources());
    assert_eq!(
        (p.land[0], p.version),
        (LAND_BASE_BYTE, 0),
        "a clean update changes nothing"
    );
    let mut src = p.sources();
    src.emit(0, AIR_FULL, 0.);
    p.update(&src);
    assert_eq!(p.air[0], 255);
    assert_eq!(p.version, 1);
    assert!(p.land[0] < LAND_BASE_BYTE && p.land[0] > 0);
    src.emit(0, 0., NOISE_FULL * 10.0);
    p.update(&src);
    assert_eq!(p.noise[0], 255, "levels saturate");
    assert_eq!(p.land[0], 0, "air and noise at full together leave nothing");
}

#[test]
fn land_value_of_a_lot_is_the_mean_of_its_cells() {
    let mut p = grid(2, 1);
    p.land = vec![255, 55];
    assert_eq!(p.land_of([0, 1, 1].into_iter()), 121);
    assert_eq!(p.land_of(std::iter::empty()), LAND_BASE_BYTE);
}

#[test]
fn overlapping_sources_cross_seams_without_changing_rounding() {
    let (cols, rows) = (67, 51);
    let mut p = grid(cols, rows);
    p.update(&p.sources());
    for shift in [0, 1, 15, 16, 34] {
        let mut src = p.sources();
        for y in 12..20 {
            for x in 10..22 {
                let i = (y * cols + x + shift) as usize;
                src.emit(i, (i % 13) as f32 / 170., (i % 7) as f32 / 78.);
            }
        }
        src.emit(p.len() - 1, 0.75, 0.2);
        p.update(&src);
        for (values, radius, full, actual) in [
            (&src.air, AIR_RADIUS, AIR_FULL, &p.air),
            (&src.noise, NOISE_RADIUS, NOISE_FULL, &p.noise),
        ] {
            let expected = field::spread(values, cols as usize, rows as usize, radius);
            for (i, v) in expected.into_iter().enumerate() {
                assert_eq!(actual[i], byte(v / full), "cell {i}, shift {shift}");
            }
        }
    }
}

#[test]
fn idle_chunks_wake_for_land_value_and_fade_after_a_save() {
    let mut p = grid(45, 37);
    let mut src = p.sources();
    let edge = p.len() - 1;
    src.emit(0, 1., 1.);
    src.deposit(0, GroundSource::Under);
    for _ in 0..4 {
        p.update(&src);
    }
    let mut clean = p.sources();
    clean.boost[edge] = 0.25;
    p.update(&clean);
    assert_eq!(p.land[edge], byte(LAND_BASE + 0.25));
    assert_eq!((p.air[0], p.noise[0]), (0, 0));
    assert_eq!(p.ground[0], 4 * GROUND_RISE - GROUND_FALL);
    let mut loaded: Pollution = postcard::from_bytes(&postcard::to_allocvec(&p).unwrap()).unwrap();
    clean.boost[edge] = 0.;
    for _ in 0..25 {
        p.update(&clean);
        loaded.update(&clean);
        assert_eq!(loaded.ground, p.ground);
        assert_eq!(loaded.land, p.land);
    }
    assert!(p.ground.iter().all(|&g| g == 0));
    assert!(p.land.iter().all(|&l| l == LAND_BASE_BYTE));
    let version = p.version;
    p.update(&clean);
    assert_eq!(p.version, version);
}
