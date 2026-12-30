//! Everything a designer can tune. The values live in `data/*.json` and are read by the `data` crate.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// All rules and numbers of the game. They never change while a world runs, and are not saved with it.
#[derive(Clone, Debug)]
pub struct Rules {
    pub balance: Balance,
    pub powers: BTreeMap<String, Power>,
    pub wishes: BTreeMap<String, WishKind>,
    /// Halves of made-up village names.
    pub names: Names,
    /// Short sentences for the player, by reason key.
    pub text: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Names {
    pub first: Vec<String>,
    pub last: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Balance {
    pub valley: ValleyRules,
    pub weather: WeatherRules,
    pub village: VillageRules,
    pub belief: BeliefRules,
    pub grit: GritRules,
    pub wish: WishRules,
    pub ideas: IdeaRules,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValleyRules {
    /// Size of the playable valley, in tiles from the first village.
    pub radius: u32,
    pub max_villages: usize,
    /// Villages are at least this many tiles apart.
    pub spacing: u32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeatherRules {
    /// How strongly rainfall changes from season to season.
    pub swing: f32,
    /// Share of the last season's weather that carries over, 0 to 1. Higher means longer droughts.
    pub memory: f32,
    pub limit: f32,
    /// The first dry spell of a new world comes in this year, so something happens early.
    pub first_dry_year: u64,
    pub first_dry_amount: f32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VillageRules {
    pub start_population: f32,
    pub start_shelter: f32,
    pub growth: f32,
    /// People fed by one point of fertility.
    pub food_per_fertility: f32,
    pub max_food: f32,
    /// Largest share of a village lost to hunger in one year.
    pub hunger_loss: f32,
    /// Safety when nothing is wrong.
    pub safety_rest: f32,
    /// Joy when nothing special happens, and how much of their awe adds to it.
    pub joy_rest: f32,
    pub joy_from_awe: f32,
    pub shelter_decay: f32,
    /// Share of wells and flood walls lost each year.
    pub upkeep: f32,
    pub build_gain: f32,
    pub gather_bonus: f32,
    /// Share of the harvest that spoiled villages leave in the fields.
    pub lounge_loss: f32,
    /// The last village never falls below this.
    pub survivors: f32,
    /// Other villages this small give up and leave.
    pub too_small: f32,
    /// Population a village needs before it can split.
    pub split_population: f32,
    pub split_share: f32,
    pub move_range: u32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BeliefRules {
    pub tank: f32,
    pub start: f32,
    pub start_awe: f32,
    pub awe_rest: f32,
    pub awe_fade: f32,
    pub awe_village: f32,
    pub awe_region: f32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GritRules {
    pub start: f32,
    pub rest: f32,
    pub drift: f32,
    pub gift_village: f32,
    pub gift_region: f32,
    pub wish_granted: f32,
    pub survived: f32,
    pub solved_alone: f32,
    /// Gifts and repeats count for this many years.
    pub memory_years: f32,
    /// Extra loss for each recent gift, and the most it can multiply the loss by.
    pub crowding: f32,
    pub crowding_max: f32,
    pub spoiled: f32,
    pub recovered: f32,
    pub hardy: f32,
    pub spoiled_share: f32,
    /// Lowest grit of the few who are left after a collapse.
    pub survivor_grit: f32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WishRules {
    pub max_open: usize,
    pub open_years: f32,
    /// A wish needs at least this score to be made.
    pub threshold: f32,
    pub alone_base: f32,
    pub alone_grit: f32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IdeaRules {
    pub cost: f32,
    /// Share of ideas that come without any awe, and the awe that brings all of them.
    pub without_awe: f32,
    pub full_awe: f32,
    /// Below this much safety, fear gets in the way of ideas.
    pub full_safety: f32,
    pub inventions: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Village,
    Region,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Family {
    Boon,
    Disaster,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Power {
    pub name: String,
    pub level: Level,
    pub family: Family,
    /// Share of a full belief tank.
    pub cost_share: f32,
    /// Tiles from the center. Village powers use 0 and always hit one village.
    pub radius_tiles: u32,
    pub effects: Vec<Effect>,
    pub flip_side: Vec<Chance>,
    /// Gifts lower grit.
    pub counts_as_gift: bool,
    pub good_text: String,
    pub risky_text: String,
}

/// An effect that may happen, some time after the power is used.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chance {
    pub chance: f32,
    pub delay_years: f32,
    pub effect: Effect,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Effect {
    /// Wetter or drier ground for a while.
    Moisture { amount: f32, years: f32 },
    /// Richer or poorer soil for a while.
    Fertility { amount: f32, years: f32 },
    /// Changes every village in the area at once.
    Village { field: Field, amount: f32 },
    /// Water rises on low ground.
    Flood { amount: f32 },
    /// Damages homes. Wet ground protects them.
    Fire { damage: f32 },
    /// Gives an invention to creatures who do not have it yet.
    Teach { invention: String },
    /// Adds the idea chosen by the player to the village's next decision.
    Suggest,
}

/// Something about a village that rules can look at. Those marked as worked out cannot be set directly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Field {
    /// Years of stored food.
    Food,
    Shelter,
    Joy,
    Safety,
    Wellbeing,
    Awe,
    Grit,
    /// Extra water from wells.
    Wells,
    /// Protection from floods, 0 to 1.
    Dikes,
    /// Share of the population.
    Population,
    /// Worked out: how wet the land around the village is, with rivers and wells.
    Water,
    /// Worked out: how deep the flood is.
    Flood,
    /// Worked out: population as a percentage of what the land can feed.
    Crowding,
}

impl Field {
    pub fn is_worked_out(self) -> bool {
        matches!(self, Field::Water | Field::Flood | Field::Crowding)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WishKind {
    /// All of these must hold for a village to make the wish. The first one sets how urgent it is.
    pub when: Vec<Condition>,
    pub text: String,
    pub granted_if: Condition,
    /// Years before the same village asks for this again.
    pub rest_years: f32,
    /// Powers that usually help. Any other solution counts too.
    pub suggests: Vec<String>,
    /// What the player reads when the trouble passes by itself.
    pub eased: String,
    /// What happens when the village solves it without help.
    pub alone: Outcome,
    /// One of these happens when it does not.
    pub otherwise: Vec<Outcome>,
    pub if_granted: Vec<Change>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Condition {
    pub field: Field,
    pub below: Option<f32>,
    pub above: Option<f32>,
}

impl Condition {
    pub fn holds(&self, value: f32) -> bool {
        self.below.is_none_or(|limit| value < limit) && self.above.is_none_or(|limit| value > limit)
    }

    /// 0 at the limit and 1 when things could not be worse.
    pub fn depth(&self, value: f32) -> f32 {
        let depth = match (self.below, self.above) {
            (Some(limit), _) => (limit - value) / limit.max(0.01),
            (_, Some(limit)) => (value - limit) / (100.0 - limit).max(0.01),
            _ => 0.0,
        };
        depth.clamp(0.0, 1.0)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outcome {
    #[serde(default = "one")]
    pub weight: f32,
    pub text: String,
    #[serde(default)]
    pub changes: Vec<Change>,
    /// The whole village looks for a better place.
    #[serde(default)]
    pub moves: bool,
}

fn one() -> f32 {
    1.0
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub field: Field,
    pub amount: f32,
}
