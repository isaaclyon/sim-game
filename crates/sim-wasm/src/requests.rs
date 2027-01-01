//! What residents ask for (ADR 0116): type conversion only.

use sim::Command;
use sim::world::{ParkKind, Piece, SchoolKind};
use wasm_bindgen::prelude::*;

use crate::Sim;

/// `ask` as `Ask`; `park` counts for a park only.
fn piece(ask: u8, park: u8) -> Option<Piece> {
    match ask {
        0 => ParkKind::from_u8(park).map(Piece::Park),
        kind => SchoolKind::from_u8(kind - 1).map(Piece::School),
    }
}

#[wasm_bindgen]
impl Sim {
    /// See `World::write_requests`.
    pub fn requests(&mut self) -> Vec<f32> {
        self.world.write_requests(&mut self.buf);
        self.buf.clone()
    }

    /// See `World::request_news`.
    pub fn request_news(&self) -> Vec<u32> {
        self.world.request_news()
    }

    /// `[asked, been]` for a building that went up because people asked; empty for any other.
    pub fn asked_for(&self, building: u32) -> Vec<u32> {
        (self.world.asked_for(building)).map_or_else(Vec::new, |(asked, been)| vec![asked, been])
    }

    pub fn request_people(&self, id: u32, most: u32) -> Vec<u32> {
        self.world.request_people(id, most as usize)
    }

    /// See `World::write_help`.
    pub fn request_help(&mut self, ask: u8, park: u8, x: f32, y: f32) -> Vec<f32> {
        self.buf.clear();
        if let Some(piece) = piece(ask, park) {
            self.world.write_help(piece, x, y, &mut self.buf);
        }
        self.buf.clone()
    }

    pub fn not_now(&mut self, request: u32) -> bool {
        self.apply(Command::NotNow { request })
    }
}
