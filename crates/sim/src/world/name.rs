//! The town's name (ADR 0061). Display only: never hashed, never a command, but saved and
//! shared with the city.

use super::World;

/// Longest name, in characters.
pub const NAME_MAX: usize = 28;

const NAMES: [&str; 40] = [
    "Alder Cross",
    "Ashbourne",
    "Barrow Green",
    "Birchfield",
    "Brackenford",
    "Bramley",
    "Cedar Bend",
    "Clearwater",
    "Copper Hill",
    "Dunmere",
    "Eastmoor",
    "Elmstead",
    "Fairhaven",
    "Fernhill",
    "Foxley",
    "Glenmore",
    "Greywick",
    "Harrowdale",
    "Hazelbrook",
    "Heathfield",
    "Highmarsh",
    "Holloway",
    "Juniper Flats",
    "Kestrel Bay",
    "Kingsmere",
    "Larkfield",
    "Linden Vale",
    "Maplewood",
    "Millbrook",
    "Northgate",
    "Oakhurst",
    "Pinecrest",
    "Quarry Bank",
    "Redfern",
    "Rowan Heath",
    "Silverford",
    "Stonebridge",
    "Thornbury",
    "Westerly",
    "Willowmere",
];

/// The suggested name for any `roll`, such as a random number.
pub fn suggested_name(roll: u32) -> &'static str {
    NAMES[roll as usize % NAMES.len()]
}

/// `name` without control characters and runs of spaces, at most `most` characters long.
pub(super) fn tidy(name: &str, most: usize) -> String {
    let printable: String = name.chars().filter(|c| !c.is_control()).collect();
    let words: Vec<&str> = printable.split_whitespace().collect();
    let cut: String = words.join(" ").chars().take(most).collect();
    cut.trim_end().to_owned()
}

impl World {
    /// The town's name; a city that was never named has one from its seed.
    pub fn town_name(&self) -> &str {
        if self.name.is_empty() {
            suggested_name(self.cfg.seed as u32)
        } else {
            &self.name
        }
    }

    /// Renames the town: control characters go, runs of spaces close up, and it is cut to
    /// `NAME_MAX`. False, changing nothing, when nothing is left or it is the name already.
    pub fn set_town_name(&mut self, name: &str) -> bool {
        let name = tidy(name, NAME_MAX);
        if name.is_empty() || name == self.name {
            return false;
        }
        self.name = name;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Config;

    #[test]
    fn a_name_is_tidied_saved_and_leaves_the_state_hash_alone() {
        let mut w = World::empty(Config::default(), 10, 10);
        let (hash, before) = (w.state_hash(), w.town_name().to_owned());
        assert!(!before.is_empty(), "never blank");
        assert!(!w.set_town_name(" \n\t "));
        assert_eq!(w.town_name(), before);
        assert!(w.set_town_name("  Port\u{7}   Älmö  "));
        assert_eq!(w.town_name(), "Port Älmö");
        assert!(!w.set_town_name("Port Älmö"), "the same name");
        assert_eq!(w.state_hash(), hash);
        let loaded = World::load(&w.save().unwrap()).unwrap();
        assert_eq!(loaded.town_name(), "Port Älmö");
        assert!(w.set_town_name(&"x".repeat(99)));
        assert_eq!(w.town_name().chars().count(), NAME_MAX);
    }
}
