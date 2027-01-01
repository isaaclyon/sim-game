//! Combine residential/industrial strips or reconstruct existing lots (ADR 0019, ADR 0043).
use super::lots::{Piece, tidy};
use crate::lot::{LotId, Lots};
use crate::poly;
use crate::rng::Rng;
use crate::zone::{Zone, ZoneGrid};

/// The widest lot two strips make for homes, metres.
const MOST_HOME: f32 = 42.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    Existing(LotId),
    Vacant(Zone),
    Separate,
}

fn group(p: &Piece, grid: &ZoneGrid, lots: &Lots) -> Group {
    let Some(&first) = p.cells.first() else {
        return Group::Separate;
    };
    if let Some(owner) = lots.owner(first) {
        return if p.cells.iter().all(|&c| lots.owner(c) == Some(owner)) {
            Group::Existing(owner)
        } else {
            Group::Separate
        };
    }
    let zone = grid.zone(first);
    if matches!(
        zone,
        Zone::ResidentialLow
            | Zone::ResidentialHigh
            | Zone::Homes
            | Zone::HomesMixed
            | Zone::IndustrialLow
            | Zone::IndustrialHigh
            | Zone::Industry
    ) && p
        .cells
        .iter()
        .all(|&c| lots.owner(c).is_none() && grid.zone(c) == zone)
    {
        Group::Vacant(zone)
    } else {
        Group::Separate
    }
}

pub(super) fn coalesce(pieces: Vec<Piece>, grid: &ZoneGrid, lots: &Lots) -> Vec<Piece> {
    let mut input = pieces.into_iter().peekable();
    let mut out = Vec::new();
    while let Some(mut p) = input.next() {
        let key = group(&p, grid, lots);
        let count = match key {
            Group::Existing(_) => usize::MAX,
            Group::Vacant(zone) => {
                // By the strip's place, independent of traffic and command order.
                let roll = Rng::new(p.roll).below(10);
                if zone.is_home() {
                    // Standard frontages remain common; wider homes get real side yards.
                    if roll < 6 { 1 } else { 2 }
                } else {
                    match roll {
                        0..=3 => 1,
                        4..=7 => 2,
                        _ => 4,
                    }
                }
            }
            Group::Separate => 1,
        };
        let homes = matches!(
            key,
            Group::Vacant(
                Zone::ResidentialLow | Zone::ResidentialHigh | Zone::Homes | Zone::HomesMixed
            )
        );
        for _ in 1..count {
            let Some(next) = input.peek() else { break };
            // Strips on the right of their road come from its end to its start.
            let after = (next.span.0 - p.span.1).abs() <= 0.01;
            let ahead = (p.span.0 - next.span.1).abs() <= 0.01;
            let span = (p.span.0.min(next.span.0), p.span.1.max(next.span.1));
            if next.road != p.road
                || next.left != p.left
                || next.part != p.part
                || !(after || ahead)
                || homes && span.1 - span.0 > MOST_HOME
                || group(next, grid, lots) != key
            {
                break;
            }
            let mut joined = poly::union(
                std::slice::from_ref(&p.ring),
                std::slice::from_ref(&next.ring),
            );
            // Never bridge a gap, cross a road or wrap another lot in a hole.
            if joined.len() != 1 || joined[0].len() != 1 {
                break;
            }
            let next = input.next().unwrap();
            p.ring = tidy(&joined[0].remove(0));
            p.rect = poly::bounds(&p.ring);
            p.span = span;
            p.cells.extend(next.cells);
        }
        p.cells.sort_unstable();
        out.push(p);
    }
    out
}
