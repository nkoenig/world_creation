//! Every sound of the game, made from scratch, and the mixer that plays them (TDD-05 section 5).
//!
//! Nothing here touches sound hardware, so tests can listen to exactly what a player would hear.

pub mod library;
pub mod mixer;
pub mod music;
pub mod synth;
pub mod voice;

pub use library::{Cue, Library};
pub use mixer::{Mixer, Order, Place, Scene};
pub use music::Tune;
pub use voice::{Feeling, Voice};

/// Samples per second. Every sound is made and played at this rate.
pub const RATE: u32 = 48_000;

/// One recorded sound, in mono.
pub type Clip = std::sync::Arc<[f32]>;
