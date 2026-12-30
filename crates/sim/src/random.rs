//! Named random streams (TDD-01 section 4). They are saved with the world, so a loaded world continues exactly.

use rand_chacha::{
    ChaCha8Rng,
    rand_core::{Rng, SeedableRng},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stream(ChaCha8Rng);

impl Stream {
    fn new(seed: u32, stream: u64) -> Self {
        let mut rng = ChaCha8Rng::seed_from_u64(u64::from(seed));
        rng.set_stream(stream);
        Self(rng)
    }

    /// 0 up to but not including 1.
    pub fn unit(&mut self) -> f32 {
        (self.0.next_u32() >> 8) as f32 / (1u32 << 24) as f32
    }

    pub fn range(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * self.unit()
    }

    pub fn chance(&mut self, chance: f32) -> bool {
        self.unit() < chance
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[(self.unit() * items.len() as f32) as usize]
    }
}

/// One stream for each system, so that a change in one does not reshuffle the others.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Streams {
    pub climate: Stream,
    pub free_will: Stream,
    pub wishes: Stream,
    pub powers: Stream,
}

impl Streams {
    pub fn new(seed: u32) -> Self {
        Self { climate: Stream::new(seed, 1), free_will: Stream::new(seed, 2), wishes: Stream::new(seed, 3), powers: Stream::new(seed, 4) }
    }
}
