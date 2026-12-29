//! Road designs in command logs (ADR 0084): `design street <car30 trees14 car30> bike14>` lists
//! the strips from left to right, `<` for those that run back, with their decimetres; `main`
//! for a main road. Roads built to it name its number, `design0` for the first.

use std::fmt::Write;

use crate::road::{Layout, Strip, StripKind};

pub(super) const WORD: &str = "design";
const KINDS: [(StripKind, &str); 9] = [
    (StripKind::Car, "car"),
    (StripKind::Bus, "bus"),
    (StripKind::Bike, "bike"),
    (StripKind::Trees, "trees"),
    (StripKind::Median, "median"),
    (StripKind::Barrier, "barrier"),
    (StripKind::Sidewalk, "sidewalk"),
    (StripKind::Platform, "platform"),
    (StripKind::Parking, "parking"),
];

/// After a colon, the turns drawn on a lane, or the ways a strip gives a turn lane to (ADR 0095).
const TURNS: &[char] = &['l', 's', 'r'];
const WAYS: &[char] = &['>', '<'];

pub(super) fn text(layout: &Layout) -> String {
    let mut out = format!("{WORD} {}", if layout.main { "main" } else { "street" });
    for s in &layout.strips {
        let [before, after] = match (s.kind.divides(), s.back) {
            (true, _) => ["", ""],
            (false, true) => ["<", ""],
            (false, false) => ["", ">"],
        };
        let kind = super::text::name(&KINDS, s.kind);
        write!(out, " {before}{kind}{}{after}", s.width).expect("writing to a String");
        if s.turns == 0 {
            continue;
        }
        out.push(':');
        let marks = if s.kind.divides() { WAYS } else { TURNS };
        out.extend(
            (marks.iter().enumerate()).filter_map(|(k, m)| (s.turns >> k & 1 == 1).then_some(m)),
        );
    }
    out
}

/// One strip as `text` writes it.
pub(super) fn strip(word: &str) -> Option<Strip> {
    let (word, turns) = word.split_once(':').unwrap_or((word, ""));
    let bare = word.trim_start_matches('<').trim_end_matches('>');
    let digits = bare.find(|c: char| c.is_ascii_digit())?;
    let (kind, _) = KINDS.iter().find(|(_, name)| *name == &bare[..digits])?;
    let marks = if kind.divides() { WAYS } else { TURNS };
    let mut bits = 0;
    for m in turns.chars() {
        bits |= 1 << marks.iter().position(|&k| k == m)?;
    }
    let strip = Strip {
        kind: *kind,
        back: word.starts_with('<'),
        width: bare[digits..].parse().ok()?,
        turns: bits,
    };
    Some(strip)
}
