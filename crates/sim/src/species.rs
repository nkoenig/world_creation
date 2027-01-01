//! What a kind of creature is made of. The game turns this into a shape (TDD-03 section 5).

use serde::{Deserialize, Serialize};

macro_rules! kind {
    ($(#[$doc:meta])* $name:ident { $($option:ident),* }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
        pub enum $name { $($option),* }

        impl $name {
            pub const ALL: &[Self] = &[$(Self::$option),*];
        }
    };
}

// Saved worlds store the position in these lists, so add new parts at the end.
kind!(
    /// The body plan. It decides where everything else attaches.
    Body { TwoLegs, FourLegs, Slider }
);
kind!(Head { LongEars, Snout, Horns, Beak });
kind!(
    /// Sliders have none, whatever this says.
    Legs { Paws, Hooves, Webbed, Stilts }
);
kind!(Tail { Beads, Plume, Stub, Spikes });
kind!(Pattern { Belly, Plain, Stripes, Spots, Socks });

/// Everything that decides how one species looks. Colors are sRGB hex values from the palette in `docs/ART.md`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Species {
    pub body: Body,
    pub head: Head,
    pub legs: Legs,
    pub tail: Tail,
    pub pattern: Pattern,
    pub skin: u32,
    pub belly: u32,
    pub accent: u32,
}

impl Species {
    /// The creature from the approved prototype pictures.
    pub const STARTER: Self = Self {
        body: Body::TwoLegs,
        head: Head::LongEars,
        legs: Legs::Paws,
        tail: Tail::Beads,
        pattern: Pattern::Belly,
        skin: 0x54b8b0,
        belly: 0xf6ecc8,
        accent: 0xf28c5a,
    };
}

impl Default for Species {
    fn default() -> Self {
        Self::STARTER
    }
}
