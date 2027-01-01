//! City simulation core.
//!
//! Engine-agnostic by design: no rendering, no wall-clock reads, no global state, no
//! nondeterministic iteration. `World::tick` turns state N into state N+1, and the same seed
//! plus the same command log always produces the same city.

pub mod agents;
pub mod block;
pub mod building;
mod check;
pub mod citizen;
pub mod clock;
pub mod era;
pub mod frontage;
mod geometry;
pub mod guide;
pub mod junction;
pub mod land;
pub mod lot;
mod organic;
mod outside;
mod past;
pub mod path;
pub mod pollution;
mod poly;
pub mod power;
pub mod quarter;
mod rail;
pub mod replay;
pub mod rng;
pub mod road;
pub mod snap;
pub mod traffic;
pub mod water;
pub mod world;
pub mod zone;

pub use era::{Era, TOWN_POPULATION};
pub use past::Past;
pub use rail::Rail;
pub use replay::CommandLog;
pub use world::{
    Command, Config, FIRE_STRIDE, FireStats, PLANT_STRIDE, PowerStats, STATION_STRIDE, SaveError,
    Stats, WATER_PIECE_STRIDE, WaterStats, World,
};
pub use zone::{Pick, Zone};
