//! A piece unzones the ground it stands on; undoing it gives that back (ADR 0051, amended).
use super::zoning::{HOUSES, SHOPS, as_shown, block, grow, sweep};
use super::*;
use sim::Pick;
use sim::power::PlantKind;
use sim::water::WaterKind;
use sim::world::{ParkKind, SchoolKind};

#[test]
fn a_piece_gives_back_the_zoning_it_took_and_takes_it_again() {
    let (x, y) = (60., 16.);
    let pieces = [
        Command::PlaceStation { x, y },
        Command::PlacePlant {
            kind: PlantKind::Wind,
            x,
            y: 40.,
        },
        Command::PlaceWater {
            kind: WaterKind::Tower,
            x,
            y,
        },
        Command::PlaceSchool {
            kind: SchoolKind::Primary,
            x,
            y,
        },
        Command::PlacePark {
            kind: ParkKind::Park,
            x,
            y,
        },
    ];
    for piece in pieces {
        let mut w = World::empty(Config::default(), 30, 30);
        assert!(w.apply(Command::UnlockAll));
        block(&mut w, 0., 0., 160., 100.);
        assert!(sweep(&mut w, Pick::Block, &[(60., 50.)], HOUSES));
        grow(&mut w, 1500);
        let before = w.zones.cells.clone();
        assert!(w.apply(piece.clone()), "{piece:?}");
        let after = w.zones.cells.clone();
        assert_ne!(before, after, "{piece:?} stands on zoned ground");
        for _ in 0..2 {
            w = World::load(&w.save().unwrap()).unwrap();
            as_shown(&mut w, true);
            assert_eq!(w.zones.cells, before, "{piece:?}");
            grow(&mut w, 600);
            as_shown(&mut w, false);
            assert_eq!(w.zones.cells, after, "{piece:?}");
        }
        // Ground zoned since keeps its new zone; the rest gets back the old one.
        let taken = |c: &usize| before[*c] != after[*c];
        let shops = |w: &mut World| {
            let paint = Command::PaintZone {
                ax: 0.,
                ay: 0.,
                bx: 60.,
                by: 100.,
                zone: SHOPS,
            };
            assert!(w.apply(paint));
        };
        let left = |w: &World, c: usize| w.zones.centre(c as u32).0 <= 60.;
        shops(&mut w);
        for _ in 0..2 {
            as_shown(&mut w, true);
            for c in (0..before.len()).filter(taken) {
                let zone = if left(&w, c) { SHOPS } else { HOUSES };
                assert_eq!(w.zones.cells[c], zone as u8, "{piece:?}");
            }
            as_shown(&mut w, false);
            assert!(
                (0..before.len())
                    .filter(taken)
                    .all(|c| w.zones.cells[c] == 0)
            );
        }
    }
}
