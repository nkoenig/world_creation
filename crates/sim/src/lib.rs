//! The world, with no graphics.
//!
//! This crate must not depend on Bevy, wall clocks, files or global random numbers,
//! so that thousands of world years can run without drawing anything (TDD-01).

pub mod clock;
pub mod grid;
pub mod noise;
pub mod terrain;
pub mod village;

pub use clock::{Speed, WorldClock};
pub use grid::TileGrid;
pub use terrain::{RADIUS, Site, Terrain};
pub use village::VillageLayout;
