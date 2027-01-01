//! Everything about a world that is saved.

use crate::{events::Reason, land::Land, random::Streams, rules::Effect, species::Species};
use serde::{Deserialize, Serialize};

pub type VillageId = u32;
pub type WishId = u32;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub seed: u32,
    pub tick: u64,
    pub belief: f32,
    /// In the order they were founded.
    pub villages: Vec<Village>,
    pub wishes: Vec<Wish>,
    /// Progress toward the next invention.
    pub ideas: f32,
    pub inventions: Vec<String>,
    pub land: Land,
    pub reading: Option<WishId>,
    pub(crate) pending: Vec<Pending>,
    pub(crate) recent_wishes: Vec<String>,
    pub(crate) random: Streams,
    pub(crate) next_id: u32,
    /// The creatures that live here. Saved after everything else, because the first worlds did not have it.
    #[serde(skip)]
    pub species: Species,
}

/// Four sides of a village's character, each 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Personality {
    pub bold: f32,
    pub curious: f32,
    pub stubborn: f32,
    pub friendly: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    Build,
    Gather,
    /// Some of them leave to start a new village.
    Settle,
    Move,
    Festival,
    /// Spoiled villages do nothing else.
    Lounge,
}

impl Action {
    /// What a village can decide, and what a whisper can suggest.
    pub const CHOICES: [Action; 5] = [Action::Build, Action::Gather, Action::Settle, Action::Move, Action::Festival];

    /// What a contrary village does instead.
    pub fn opposite(self) -> Action {
        match self {
            Action::Build | Action::Lounge => Action::Move,
            Action::Gather => Action::Festival,
            Action::Settle | Action::Move => Action::Build,
            Action::Festival => Action::Gather,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Village {
    pub id: VillageId,
    pub name: String,
    pub tile: u32,
    pub population: f32,
    /// Years of food stored.
    pub food: f32,
    pub shelter: f32,
    pub joy: f32,
    pub safety: f32,
    pub wellbeing: f32,
    pub grit: f32,
    pub spoiled: bool,
    /// How much they notice you.
    pub awe: f32,
    pub wells: f32,
    pub dikes: f32,
    pub personality: Personality,
    pub doing: Action,
    pub why: [Reason; 2],
    pub founded: u64,
    /// Powers seen here lately.
    pub(crate) seen: Vec<Seen>,
    pub(crate) trials: Vec<Trial>,
    /// When the present natural hardship began, and whether the player has helped since.
    pub(crate) hardship: Option<u64>,
    pub(crate) helped: bool,
    /// When this village last survived a hardship by itself.
    pub(crate) survived: Vec<u64>,
    pub(crate) asked: Vec<(u64, String)>,
}

impl Village {
    /// When the player last used a power here, within the memory of the village.
    pub fn last_seen(&self) -> Option<u64> {
        self.seen.last().map(|s| s.tick)
    }

    /// When the player last gave a gift here, within the memory of the village.
    pub fn last_gift(&self) -> Option<u64> {
        self.seen.iter().rev().find(|s| s.gift).map(|s| s.tick)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Seen {
    pub tick: u64,
    pub power: String,
    pub gift: bool,
}

/// A disaster sent by the player that the village has yet to live through.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trial {
    pub until: u64,
    pub population: f32,
    pub reward: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wish {
    pub id: WishId,
    pub village: VillageId,
    pub kind: String,
    /// Ticks until the village stops waiting.
    pub left: u64,
    /// The player used a power on the village since it asked.
    pub helped: bool,
}

/// A side effect that is on its way.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pending {
    pub at: u64,
    pub power: String,
    pub tile: u32,
    pub radius: u32,
    pub effect: Effect,
}

impl State {
    pub fn year(&self) -> f32 {
        self.tick as f32 / crate::clock::TICKS_PER_YEAR as f32
    }

    pub fn village(&self, id: VillageId) -> Option<&Village> {
        self.villages.iter().find(|v| v.id == id)
    }

    pub fn population(&self) -> f32 {
        self.villages.iter().map(|v| v.population).sum()
    }
}
