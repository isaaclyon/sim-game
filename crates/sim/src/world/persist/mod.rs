//! Full-state saves (ADR 0033): a versioned envelope around the complete world.
//!
//! Layout, integers little-endian: the format tag `MAGIC`, the schema version (`u32`), the
//! payload length (`u64`), an FNV-1a checksum of the payload (`u64`), then the payload. The
//! payload encoding is private to this module; only derived caches and scratch are left out.

mod tracks;
mod validate;

use std::fmt;

use self::tracks::Tracks;
use super::World;
use crate::check::ensure;
use crate::citizen::CitizenId;
use crate::land::{Land, SavedLand};
use crate::past::Past;
use crate::rail::SavedRail;

const MAGIC: &[u8; 8] = b"CITYSAVE";
/// Bump on any change to what the payload holds or how it is laid out. Older than the twelve
/// before is refused: towns saved before version 38 have nobody commuting in and no freight (ADR 0106).
pub const SAVE_VERSION: u32 = 52;
/// Saves from before homes grew denser by themselves (ADR 0109): the same, without `Density`.
const BEFORE_DENSITY: u32 = 38;
/// And from before work did too (ADR 0110): without `Pace`.
const BEFORE_PACE: u32 = 39;
/// And from before shops looked for busy places (ADR 0112): without `Bustle`.
const BEFORE_BUSTLE: u32 = 40;
/// From before mixed use was something land allows (ADR 0111): the same layout, with land zoned `Mixed`.
const BEFORE_MIXED_USE: u32 = 41;
/// And from before maps had a past (ADR 0113), which those towns go on without.
const BEFORE_PAST: u32 = 42;
/// And from before residents asked for things (ADR 0116): without `Requests`.
const BEFORE_REQUESTS: u32 = 44;
/// And from before buildings took time to build (ADR 0117): all theirs are finished.
const BEFORE_CONSTRUCTION: u32 = 45;
/// And from before there were railways (ADR 0118), which those towns go on without too.
const BEFORE_RAIL: u32 = 46;
/// And from before trains ran often at first: theirs keep to the timetable from the start.
const BEFORE_THINNING: u32 = 47;
/// And from before growth areas (ADR 0119): without `Growth`.
const BEFORE_GROWTH: u32 = 48;
/// And from before the town's own trains (ADR 0120): without `Service`.
const BEFORE_SERVICE: u32 = 49;
/// And from before growth areas could go on by themselves (ADR 0121): theirs all ask.
const BEFORE_STEADY: u32 = 50;
/// And from before the council set taxes (ADR 0122): theirs are normal.
const BEFORE_TAX_RATES: u32 = 51;
const HEADER: usize = 8 + 4 + 8 + 8;

/// Why a save could not be written or read. Loading never yields a partial world.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveError {
    /// The world could not be encoded.
    Encode(String),
    /// The bytes do not start with the save format tag.
    NotASave,
    /// A save of another schema version; this build reads only `SAVE_VERSION`.
    UnsupportedVersion(u32),
    /// The bytes end before the save does.
    Truncated,
    /// The payload does not match its length or checksum.
    Corrupt,
    /// This build's generator does not make the land the town stands on.
    OtherLand,
    /// The payload decodes to inconsistent state; names the first failed check.
    Invalid(&'static str),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Encode(e) => write!(f, "could not encode the city: {e}"),
            Self::NotASave => write!(f, "not a city save"),
            Self::UnsupportedVersion(v) if *v < SAVE_VERSION => write!(
                f,
                "this town is from an older version of the game, which this one cannot open"
            ),
            Self::UnsupportedVersion(_) => write!(
                f,
                "this town is from a newer version of the game; reload the page and try again"
            ),
            Self::OtherLand => write!(
                f,
                "this version of the game makes this town's land differently, so it cannot open the town"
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

/// The next part of a payload.
fn part<'a, T: serde::Deserialize<'a>>(rest: &mut &'a [u8]) -> Result<T, SaveError> {
    let (value, after) = postcard::take_from_bytes(rest)
        .map_err(|_| SaveError::Invalid("payload does not decode"))?;
    *rest = after;
    Ok(value)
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
                &self.outside,
                &self.density,
                &self.pace,
                &self.bustle,
                &self.land.past,
                &self.farms,
                &self.requests,
                &self.construction,
                (
                    self.land.rail.saved(),
                    self.railway.thins_out,
                    &self.growth,
                    &self.railway.service,
                    &self.growth.autopilot,
                    self.tax_rates,
                ),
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
        if !(BEFORE_DENSITY..=SAVE_VERSION).contains(&version) {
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
        let mut rest = payload;
        let mut world: World = part(&mut rest)?;
        // In the order `save` writes them.
        world.name = part(&mut rest)?;
        let tracks: Tracks = part(&mut rest)?;
        let trucks = part(&mut rest)?;
        world.transit = part(&mut rest)?;
        let bikes: Vec<CitizenId> = part(&mut rest)?;
        let land: SavedLand = part(&mut rest)?;
        world.power.plant_level = part(&mut rest)?;
        world.transit.via = part(&mut rest)?;
        world.transit.looping = part(&mut rest)?;
        world.parks = part(&mut rest)?;
        world.designs = part(&mut rest)?;
        world.buildings.care = part(&mut rest)?;
        world.crosswalks = part(&mut rest)?;
        world.transit.inner = part(&mut rest)?;
        world.strolls = part(&mut rest)?;
        let lights = part(&mut rest)?;
        world.parking = part(&mut rest)?;
        world.transit.fare = part(&mut rest)?;
        world.council = part(&mut rest)?;
        world.districts = part(&mut rest)?;
        world.outside = part(&mut rest)?;
        if version > BEFORE_DENSITY {
            world.density = part(&mut rest)?;
        }
        if version > BEFORE_PACE {
            world.pace = part(&mut rest)?;
        }
        if version > BEFORE_BUSTLE {
            world.bustle = part(&mut rest)?;
        }
        let past: Past = if version > BEFORE_PAST {
            part(&mut rest)?
        } else {
            Past::default()
        };
        if version >= 44 {
            world.farms = part(&mut rest)?;
        }
        if version > BEFORE_REQUESTS {
            world.requests = part(&mut rest)?;
        }
        if version > BEFORE_CONSTRUCTION {
            world.construction = part(&mut rest)?;
        } else {
            world.construction.takes_time = true;
        }
        let rail: SavedRail = if version > BEFORE_RAIL {
            part(&mut rest)?
        } else {
            SavedRail::default()
        };
        world.railway.thins_out = if version > BEFORE_THINNING {
            part(&mut rest)?
        } else {
            Some(0)
        };
        if version > BEFORE_GROWTH {
            world.growth = part(&mut rest)?;
        }
        if version > BEFORE_SERVICE {
            world.railway.service = part(&mut rest)?;
        }
        if version > BEFORE_STEADY {
            world.growth.autopilot = part(&mut rest)?;
        }
        if version > BEFORE_TAX_RATES {
            world.tax_rates = part(&mut rest)?;
        }
        if !rest.is_empty() {
            return Err(SaveError::Invalid("payload has trailing bytes"));
        }
        world.resolve_designs().map_err(SaveError::Invalid)?;
        world
            .restore_budgets(Some(trucks))
            .map_err(SaveError::Invalid)?;
        world.restore_tracks(tracks).map_err(SaveError::Invalid)?;
        world.restore_bikes(&bikes).map_err(SaveError::Invalid)?;
        world.validate().map_err(SaveError::Invalid)?;
        world.outside.restore();
        world.roads.measure_mouths_loaded();
        ensure(world.traffic.fits(&world.roads), "turn lanes").map_err(SaveError::Invalid)?;
        land.check(world.bounds()).map_err(SaveError::Invalid)?;
        world.zones.index_chunks();
        world.land = Land::restore(&land, world.bounds()).ok_or(SaveError::OtherLand)?;
        past.check(world.bounds()).map_err(SaveError::Invalid)?;
        world.land.past = past;
        world.land.rail = rail.restore(world.bounds()).map_err(SaveError::Invalid)?;
        world.check_service().map_err(SaveError::Invalid)?;
        world.place_stations();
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
            .restore_owners(false)
            .map_err(SaveError::Invalid)?;
        world.lots.fit(&world.roads);
        if version == 43 {
            world.prepare_old_fields();
            world.check_fields();
        }
        world.restore_farms().map_err(SaveError::Invalid)?;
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
        world.density.find_peak();
        world.sync_rail();
        if version <= BEFORE_MIXED_USE {
            world.open_up_land();
        }
        Ok(world)
    }
}

#[cfg(test)]
mod tests;
