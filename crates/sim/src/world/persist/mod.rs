//! Full-state saves (ADR 0033): a versioned envelope around the complete world.
//!
//! Layout, integers little-endian: the format tag `MAGIC`, the schema version (`u32`), the
//! payload length (`u64`), an FNV-1a checksum of the payload (`u64`), then the payload. The
//! payload encoding is private to this module; only derived caches and scratch are left out.

mod tracks;
mod validate;

use std::fmt;

use self::tracks::{Tracks, TwoTracks};
use super::World;
use crate::check::ensure;
use crate::citizen::CitizenId;
use crate::land::{Climate, Land, SavedLand};

const MAGIC: &[u8; 8] = b"CITYSAVE";
/// Bump on any change to what the payload holds or how it is laid out. Older versions are
/// refused, except versions 12–15, which `load` converts. Version 2 added money (ADR 0036);
/// version 3 added pollution (ADR 0037); version 4 added power (ADR 0041); version 5 added water and lots
/// waiting for it (ADR 0052) on one branch and fire (ADR 0053) on another; version 6 has both;
/// version 7 added children, births and grown children moving out (ADR 0054); version 8 added
/// the edit history (ADR 0051); version 9 added happiness and commute times (ADR 0058); version
/// 10 added education levels (ADR 0055); version 11 added the city's era and each building's
/// (ADR 0059); version 12 added schools and enrolment (ADR 0055); version 13 counts the
/// treasury's remainder in cents (ADR 0060); version 14 ends with the town's name (ADR 0061).
/// Version 15 rebuilds the lot owner index instead of storing it for every zone cell (ADR 0063);
/// version 16 adds main roads' inner tracks after the name (ADR 0064); version 17 adds each fire
/// station's trucks after those (ADR 0056); version 18 adds bus lines and riders at the end (ADR
/// 0069); version 19 adds who is out by bike (ADR 0070); version 20 adds the land (ADR 0074);
/// version 21 ends with what batteries hold (ADR 0073).
/// Version 22 appends bus via flags and line modes in ID order (ADR 0078).
/// Version 23 appends roadside public spaces (ADR 0082).
/// Version 24 appends the road designs (ADR 0084).
/// Version 25 appends two bytes of home condition per building ID (ADR 0087).
/// Version 27 appends button signals and walks using them (ADR 0088).
/// Version 28 is laid out like 27; its road designs may have sidewalks, which older builds
/// cannot read (ADR 0089).
/// Version 29 says which of up to three inner tracks a car is on (ADR 0091).
/// Version 30 adds stops inside roads, walks with sides, and crosswalks' further lights (ADR 0094).
/// Version 31 is laid out like 30; its road designs may have turn lanes and arrows, which older
/// builds cannot read (ADR 0095).
/// Version 32 appends parking supply, requirements, garages and parked cars (ADR 0097).
/// Version 33 appends the bus fare and the council's decisions (ADR 0098).
/// Version 34 appends the districts and what was decided for each (ADR 0099).
/// Version 35 appends the map's climate (ADR 0102).
pub const SAVE_VERSION: u32 = 35;
/// Ends with the districts; every city is temperate.
const TEMPERATE_ONLY: u32 = 34;
/// Ends with the council; nobody had drawn a district.
const NO_DISTRICTS: u32 = 33;
/// Ends with the parking; every bus was free, and nobody decided on policy.
const NO_COUNCIL: u32 = 32;
/// Ends with v31's stage lights; no parking state.
const NO_PARKING: u32 = 31;
/// Ends with the crosswalks; people crossed any road in one go.
const ONE_STAGE: u32 = 29;
/// Every car past the kerb's track is on track 1. Dividers were only looks (ADR 0092).
const TWO_TRACKS: u32 = 28;
/// Never shipped: an early crosswalk preview built before home condition.
const CROSSWALK_PREVIEW: u32 = 26;
const NO_CARE: u32 = 24;
/// Ends with the public spaces; no road designs.
const DESIGNLESS: u32 = 23;
const NO_PARKS: u32 = 22;
const NO_VIAS: u32 = 21;
/// Ends with the land; no batteries.
const STORELESS: u32 = 20;
/// Ends with who is out by bike; a flat map.
const LANDLESS: u32 = 19;
/// Ends with the buses; nobody out by bike.
const BIKELESS: u32 = 18;
/// Ends with the trucks; a city without buses.
const BUSLESS: u32 = 17;
/// Ends with the inner tracks; every station with the standard trucks.
const FIXED_TRUCKS: u32 = 16;
/// Ends with the name; every car on its lane's outer track.
const ONE_TRACK: u32 = 15;
/// Last version with the dense lot owner index.
const DENSE_OWNERS: u32 = 14;
/// Without a name after the world; otherwise like version 14.
const NAMELESS: u32 = 13;
/// Laid out like version 13, with the treasury's remainder in dollar-minutes.
const DOLLAR_CARRY: u32 = 12;
const HEADER: usize = 8 + 4 + 8 + 8;

/// Why a save could not be written or read. Loading never yields a partial world.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveError {
    /// The world could not be encoded.
    Encode(String),
    /// The bytes do not start with the save format tag.
    NotASave,
    /// A save of another schema version; this build reads versions 12–`SAVE_VERSION` but 26.
    UnsupportedVersion(u32),
    /// The bytes end before the save does.
    Truncated,
    /// The payload does not match its length or checksum.
    Corrupt,
    /// The payload decodes to inconsistent state; names the first failed check.
    Invalid(&'static str),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Encode(e) => write!(f, "could not encode the city: {e}"),
            Self::NotASave => write!(f, "not a city save"),
            Self::UnsupportedVersion(v) => write!(
                f,
                "unsupported save version {v}; this build reads versions {DOLLAR_CARRY} to {SAVE_VERSION}, except {CROSSWALK_PREVIEW}"
            ),
            Self::Truncated => write!(f, "the save is truncated"),
            Self::Corrupt => write!(f, "the save is corrupt"),
            Self::Invalid(what) => write!(f, "the save is inconsistent: {what}"),
        }
    }
}

impl std::error::Error for SaveError {}

fn checksum(bytes: &[u8]) -> u64 {
    // FNV-1a: every step is a bijection of the state, so any single changed byte is caught.
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

fn le<const N: usize>(bytes: &[u8], at: usize) -> [u8; N] {
    bytes[at..at + N]
        .try_into()
        .expect("caller checked the length")
}

impl World {
    /// The complete simulation state as save bytes. Changes nothing.
    pub fn save(&self) -> Result<Vec<u8>, SaveError> {
        let encode = |e: postcard::Error| SaveError::Encode(e.to_string());
        let payload = (
            self,
            &self.name,
            self.tracks(),
            &self.fire.station_trucks,
            &self.transit,
            self.out_by_bike(),
            self.land.saved(),
            &self.power.plant_level,
            &self.transit.via,
            &self.transit.looping,
            &self.parks,
            &self.designs,
            &self.buildings.care,
            &self.crosswalks,
            // One tuple, since serde stops at 16 parts; the bytes are the same.
            (
                &self.transit.inner,
                &self.strolls,
                self.stage_lights(),
                &self.parking,
                self.transit.fare,
                &self.council,
                &self.districts,
                self.land.climate(),
            ),
        );
        // Measured first so the payload is encoded once, straight into an exact buffer behind
        // the header. Encoding into a growing buffer and copying it here needed about three
        // times the save's size on top of the world, and WASM memory never shrinks back.
        let len = postcard::experimental::serialized_size(&payload).map_err(encode)?;
        let mut out = Vec::with_capacity(HEADER + len);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&SAVE_VERSION.to_le_bytes());
        out.extend_from_slice(&(len as u64).to_le_bytes());
        out.extend_from_slice(&[0; 8]); // The checksum, once the payload is written.
        let mut out = postcard::to_extend(&payload, out).map_err(encode)?;
        debug_assert_eq!(out.len(), HEADER + len);
        let sum = checksum(&out[HEADER..]);
        out[HEADER - 8..HEADER].copy_from_slice(&sum.to_le_bytes());
        Ok(out)
    }

    /// The world `save` wrote. Every check runs before the world exists, so a failure leaves
    /// nothing half-loaded.
    pub fn load(bytes: &[u8]) -> Result<World, SaveError> {
        if bytes.get(..MAGIC.len()) != Some(MAGIC) {
            return Err(SaveError::NotASave);
        }
        if bytes.len() < 12 {
            return Err(SaveError::Truncated);
        }
        let version = u32::from_le_bytes(le(bytes, 8));
        if version == CROSSWALK_PREVIEW || !(DOLLAR_CARRY..=SAVE_VERSION).contains(&version) {
            return Err(SaveError::UnsupportedVersion(version));
        }
        if bytes.len() < HEADER {
            return Err(SaveError::Truncated);
        }
        let len = u64::from_le_bytes(le(bytes, 12));
        let payload = &bytes[HEADER..];
        if (payload.len() as u64) < len {
            return Err(SaveError::Truncated);
        }
        if payload.len() as u64 != len || checksum(payload) != u64::from_le_bytes(le(bytes, 20)) {
            return Err(SaveError::Corrupt);
        }
        let garbled = |_| SaveError::Invalid("payload does not decode");
        let (mut world, mut rest): (World, _) =
            postcard::take_from_bytes(payload).map_err(garbled)?;
        if version > NAMELESS {
            (world.name, rest) = postcard::take_from_bytes(rest).map_err(garbled)?;
        }
        let mut tracks = Tracks::default();
        if version > ONE_TRACK && version <= TWO_TRACKS {
            let (saved, after): (TwoTracks, _) =
                postcard::take_from_bytes(rest).map_err(garbled)?;
            (tracks, rest) = (saved.into(), after);
        } else if version > TWO_TRACKS {
            (tracks, rest) = postcard::take_from_bytes(rest).map_err(garbled)?;
        }
        let mut trucks = None;
        if version > FIXED_TRUCKS {
            let (saved, after) = postcard::take_from_bytes(rest).map_err(garbled)?;
            (trucks, rest) = (Some(saved), after);
        }
        if version > BUSLESS {
            (world.transit, rest) = postcard::take_from_bytes(rest).map_err(garbled)?;
        }
        let mut bikes: Vec<CitizenId> = Vec::new();
        if version > BIKELESS {
            (bikes, rest) = postcard::take_from_bytes(rest).map_err(garbled)?;
        }
        let mut land = SavedLand::default();
        if version > LANDLESS {
            (land, rest) = postcard::take_from_bytes(rest).map_err(garbled)?;
        }
        world.power.plant_level = vec![0; world.power.plant_active.len()];
        if version > STORELESS {
            (world.power.plant_level, rest) = postcard::take_from_bytes(rest).map_err(garbled)?;
        }
        if version > NO_VIAS {
            (world.transit.via, rest) = postcard::take_from_bytes(rest).map_err(garbled)?;
            (world.transit.looping, rest) = postcard::take_from_bytes(rest).map_err(garbled)?;
        } else {
            world.transit.via = vec![false; world.transit.active.len()];
            world.transit.looping = vec![false; world.transit.lines.len()];
        }
        if version > NO_PARKS {
            (world.parks, rest) = postcard::take_from_bytes(rest).map_err(garbled)?;
        }
        if version > DESIGNLESS {
            (world.designs, rest) = postcard::take_from_bytes(rest).map_err(garbled)?;
        }
        if version > NO_CARE {
            (world.buildings.care, rest) = postcard::take_from_bytes(rest).map_err(garbled)?;
        } else {
            world.buildings.care = vec![Default::default(); world.buildings.active.len()];
        }
        if version > CROSSWALK_PREVIEW {
            (world.crosswalks, rest) = postcard::take_from_bytes(rest).map_err(garbled)?;
        }
        world.transit.inner = vec![false; world.transit.active.len()];
        let mut lights = Vec::new();
        if version > ONE_STAGE {
            (world.transit.inner, rest) = postcard::take_from_bytes(rest).map_err(garbled)?;
            (world.strolls, rest) = postcard::take_from_bytes(rest).map_err(garbled)?;
            (lights, rest) = postcard::take_from_bytes(rest).map_err(garbled)?;
        }
        if version > NO_PARKING {
            (world.parking, rest) = postcard::take_from_bytes(rest).map_err(garbled)?;
        } else {
            world.populate_legacy_stalls();
        }
        if version > NO_COUNCIL {
            (world.transit.fare, rest) = postcard::take_from_bytes(rest).map_err(garbled)?;
            (world.council, rest) = postcard::take_from_bytes(rest).map_err(garbled)?;
        }
        if version > NO_DISTRICTS {
            (world.districts, rest) = postcard::take_from_bytes(rest).map_err(garbled)?;
        }
        let mut climate = Climate::TEMPERATE;
        if version > TEMPERATE_ONLY {
            (climate, rest) = postcard::take_from_bytes(rest).map_err(garbled)?;
        }
        if !rest.is_empty() {
            return Err(SaveError::Invalid("payload has trailing bytes"));
        }
        if version == DOLLAR_CARRY {
            world.treasury.carry = world.treasury.carry.saturating_mul(100);
        }
        world.resolve_designs().map_err(SaveError::Invalid)?;
        world.restore_budgets(trucks).map_err(SaveError::Invalid)?;
        world.restore_tracks(tracks).map_err(SaveError::Invalid)?;
        world.restore_bikes(&bikes).map_err(SaveError::Invalid)?;
        world.validate().map_err(SaveError::Invalid)?;
        world.roads.measure_mouths_loaded();
        ensure(world.traffic.fits(&world.roads), "turn lanes").map_err(SaveError::Invalid)?;
        world.land = Land::restore(land, world.bounds(), climate).map_err(SaveError::Invalid)?;
        world
            .restore_stage_lights(lights)
            .map_err(SaveError::Invalid)?;
        world.validate_crosswalks().map_err(SaveError::Invalid)?;
        world.fit_shore();
        world.refit_schools();
        world.recount_offices();
        world.agents.look_ahead_all();
        world
            .lots
            .restore_owners(version <= DENSE_OWNERS)
            .map_err(SaveError::Invalid)?;
        world.lots.fit(&world.roads);
        world.ensure_power();
        world.ensure_water();
        world.refresh_upkeep();
        world.ensure_parks();
        world.ensure_fire();
        world.ensure_schools();
        world.refresh_calm();
        world.sync_roads();
        world.sync_roadside();
        world.junctions.measure_tracks(&world.roads);
        world.junctions.measure_stops(&world.roads);
        world.find_doors();
        world.settle_turns();
        world.guess_came_track();
        world.count_crowds();
        world.dividers_new = version <= TWO_TRACKS && world.has_parted_roads();
        Ok(world)
    }
}

#[cfg(test)]
mod tests;
