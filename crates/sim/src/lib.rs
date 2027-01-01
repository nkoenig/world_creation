//! The world, with no graphics.
//!
//! This crate must not depend on Bevy, wall clocks, files or global random numbers,
//! so that thousands of world years can run without drawing anything (TDD-01).

pub mod clock;
pub mod events;
pub mod grid;
pub mod land;
mod life;
pub mod noise;
mod powers;
pub mod random;
pub mod rules;
pub mod species;
pub mod state;
pub mod terrain;
pub mod village;
mod will;
pub mod wishes;
pub mod world;

pub use clock::{Speed, WorldClock};
pub use events::{Command, Event, Reason, Refusal, WishEnding};
pub use grid::TileGrid;
pub use rules::Rules;
pub use species::Species;
pub use state::{Action, State, Village, Wish};
pub use terrain::{RADIUS, Site, Terrain};
pub use village::VillageLayout;
pub use world::World;
