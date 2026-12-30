//! What the player can do, what the world reports back, and the reasons behind it (TDD-01 section 3).

use crate::state::{Action, VillageId, WishId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// `idea` is only for powers that suggest something, such as a whisper.
    CastPower { power: String, tile: u32, idea: Option<Action> },
    /// Says no to a wish now, instead of letting its time run out.
    DismissWish { wish: WishId },
    /// The wish card the player is reading. Its timer stops until the card closes.
    ReadWish { wish: Option<WishId> },
}

/// Why a command was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    UnknownPower,
    NotEnoughBelief,
    OutsideValley,
    NoVillageHere,
    NeedsIdea,
    WishIsGone,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    PowerCast {
        power: String,
        tile: u32,
        cost: f32,
    },
    /// Something a power set off has happened, such as a flood after rain.
    FlipSide {
        power: String,
        tile: u32,
    },
    /// Only for sudden changes. Slow drift is not reported.
    GritChanged {
        village: VillageId,
        amount: f32,
        reason: Reason,
    },
    Spoiled {
        village: VillageId,
    },
    NoLongerSpoiled {
        village: VillageId,
    },
    WishOpened {
        wish: WishId,
        village: VillageId,
        kind: String,
    },
    WishClosed {
        wish: WishId,
        village: VillageId,
        kind: String,
        ending: WishEnding,
        text: String,
    },
    Decided {
        village: VillageId,
        action: Action,
        reasons: [Reason; 2],
    },
    VillageFounded {
        village: VillageId,
        from: VillageId,
        tile: u32,
    },
    VillageMoved {
        village: VillageId,
        from: u32,
        to: u32,
    },
    VillageGone {
        village: VillageId,
    },
    /// The last village lost nearly everyone, and starts again.
    StartedAgain {
        village: VillageId,
    },
    InventionMade {
        invention: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WishEnding {
    /// The player helped.
    Granted,
    /// The trouble passed by itself.
    Eased,
    /// The village solved it without help.
    Alone,
    /// It went badly.
    Unsolved,
}

macro_rules! reasons {
    ($($name:ident = $key:literal,)*) => {
        /// Every reason has a key that points to a short sentence in `data/text.json`.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        pub enum Reason { $($name,)* }

        impl Reason {
            pub const ALL: &[Reason] = &[$(Reason::$name,)*];

            pub fn key(self) -> &'static str {
                match self { $(Reason::$name => $key,)* }
            }
        }
    };
}

reasons! {
    BeliefSpoiled = "belief.spoiled",
    BeliefUnnoticed = "belief.unnoticed",
    BeliefUnhappy = "belief.unhappy",
    BeliefFew = "belief.few",
    BeliefGood = "belief.good",
    BeliefFull = "belief.full",
    GritGift = "grit.gift",
    GritManyGifts = "grit.many_gifts",
    GritWish = "grit.wish",
    GritSurvived = "grit.survived",
    GritAlone = "grit.alone",
    GritStartAgain = "grit.start_again",
    NeedShelter = "why.shelter",
    NeedFood = "why.food",
    NeedRoom = "why.room",
    NeedSafety = "why.escape",
    NeedFun = "why.fun",
    Bold = "why.bold",
    Careful = "why.careful",
    Curious = "why.curious",
    Friendly = "why.friendly",
    Whisper = "why.whisper",
    Contrary = "why.contrary",
    Spoiled = "why.spoiled",
    Mood = "why.mood",
}
