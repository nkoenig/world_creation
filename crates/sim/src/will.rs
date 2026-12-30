//! Villages decide for themselves (TDD-02 section 8). M1 has five actions. More come in M2.

use crate::{
    events::{Event, Reason},
    rules::Field,
    state::{Action, Personality, VillageId},
    world::World,
};

const WHISPER: f32 = 0.4;
const STUBBORN: f32 = 0.7;
/// The oldest village. Villages are kept in the order they were founded.
pub(crate) const HOME: usize = 0;

impl World {
    /// Scores every action and does the best one. `whisper` is an idea from the player.
    pub(crate) fn decide(&mut self, id: VillageId, whisper: Option<Action>) {
        let Some(k) = self.index(id) else { return };
        if self.state.villages[k].spoiled {
            self.state.villages[k].doing = Action::Lounge;
            self.state.villages[k].why = [Reason::Spoiled, Reason::Mood];
            return;
        }
        let personality = self.state.villages[k].personality;
        let contrary = whisper.is_some() && personality.stubborn > STUBBORN && self.state.random.free_will.chance(0.3);
        let idea = if contrary { whisper.map(Action::opposite) } else { whisper };

        let mut best = (f32::MIN, Action::Build, [Reason::NeedShelter, Reason::Mood]);
        for action in Action::CHOICES {
            let luck = self.state.random.free_will.range(0.0, 0.2);
            // The first village is home. It only leaves when the player asked for that.
            if action == Action::Move && k == HOME && (contrary || idea != Some(Action::Move)) {
                continue;
            }
            let Some((need, need_reason)) = self.need(k, action) else { continue };
            let (nature, nature_reason) = nature(personality, action);
            let mut parts = [
                (need * 0.5, need_reason),
                (nature * 0.3, nature_reason),
                (if idea == Some(action) { WHISPER } else { 0.0 }, if contrary { Reason::Contrary } else { Reason::Whisper }),
                (luck, Reason::Mood),
            ];
            let score = parts.iter().map(|p| p.0).sum();
            if score > best.0 {
                parts.sort_by(|a, b| b.0.total_cmp(&a.0));
                best = (score, action, [parts[0].1, parts[1].1]);
            }
        }
        let (_, action, why) = best;
        self.state.villages[k].doing = action;
        self.state.villages[k].why = why;
        self.events.push(Event::Decided { village: id, action, reasons: why });
        match action {
            Action::Settle => self.settle(k),
            Action::Move => self.move_away(k),
            Action::Festival => {
                self.change(k, Field::Joy, 25.0);
                self.change(k, Field::Awe, 5.0);
                self.change(k, Field::Food, -0.15);
            }
            _ => {}
        }
    }

    /// How much a village needs an action, 0 to 1. `None` if it cannot do it.
    fn need(&self, k: usize, action: Action) -> Option<(f32, Reason)> {
        let v = &self.state.villages[k];
        let rules = &self.rules.balance;
        let need = match action {
            Action::Build => ((90.0 - v.shelter) / 60.0, Reason::NeedShelter),
            Action::Gather => ((1.0 - v.food) * 1.1, Reason::NeedFood),
            Action::Settle => {
                let crowded = v.population / self.capacity(v).max(1.0);
                if v.population < rules.village.split_population || self.state.villages.len() >= rules.valley.max_villages {
                    return None;
                }
                self.best_place(v.tile, u32::MAX)?;
                ((crowded - 0.55) * 2.5, Reason::NeedRoom)
            }
            Action::Move => {
                let place = self.best_place(v.tile, rules.village.move_range)?;
                let thirst = (30.0 - self.read(v, Field::Water)) / 25.0;
                let trouble = thirst.max(self.read(v, Field::Flood) / 70.0).max(if v.food < 0.1 { 0.8 } else { 0.0 });
                // Nobody leaves for a place that is no better.
                if self.place_score(place) < self.place_score(v.tile) {
                    return None;
                }
                (trouble, Reason::NeedSafety)
            }
            Action::Festival => {
                if v.food < 0.6 {
                    return None;
                }
                ((75.0 - v.joy) / 50.0, Reason::NeedFun)
            }
            Action::Lounge => return None,
        };
        Some((need.0.clamp(0.0, 1.0), need.1))
    }

    /// How good a tile is to live on right now.
    fn place_score(&self, tile: u32) -> f32 {
        self.capacity_at(tile) + self.water_at(tile, 0.0).min(50.0) * 0.6 - self.flood_at(tile)
    }

    /// The best free tile within reach that keeps its distance from every other village.
    fn best_place(&self, from: u32, range: u32) -> Option<u32> {
        let rules = &self.rules.balance.valley;
        let taken: Vec<u32> =
            self.state.villages.iter().filter(|v| v.tile != from).flat_map(|v| self.grid.within(v.tile, rules.spacing - 1)).collect();
        // Everyone who leaves for good keeps clear of the old village too.
        let near = self.grid.within(from, rules.spacing - 1);
        let reach = if range >= rules.radius * 2 { None } else { Some(self.grid.within(from, range)) };
        let land = &self.state.land;
        land.valley
            .iter()
            .copied()
            .filter(|t| land.is_dry_land(*t) && land.height[*t as usize] < 16.0)
            .filter(|t| !taken.contains(t) && !near.contains(t) && reach.as_ref().is_none_or(|r| r.contains(t)))
            .max_by(|&a, &b| self.place_score(a).total_cmp(&self.place_score(b)))
            .filter(|&t| self.capacity_at(t) > 15.0)
    }

    fn settle(&mut self, k: usize) {
        let Some(tile) = self.best_place(self.state.villages[k].tile, u32::MAX) else { return };
        let leaving = self.rules.balance.village.split_share;
        let parent = self.state.villages[k].clone();
        let rng = &mut self.state.random.free_will;
        let mut mix = |from: f32| (from * 0.4 + rng.unit() * 0.6).clamp(0.0, 1.0);
        let personality = Personality {
            bold: mix(parent.personality.bold),
            curious: mix(parent.personality.curious),
            stubborn: mix(parent.personality.stubborn),
            friendly: mix(parent.personality.friendly),
        };
        self.state.villages[k].population *= 1.0 - leaving;
        let village = self.add_village(tile, parent.population * leaving, personality);
        let child = self.state.villages.last_mut().expect("just added");
        child.grit = parent.grit;
        child.awe = parent.awe;
        child.wellbeing = parent.wellbeing;
        child.food = parent.food;
        self.events.push(Event::VillageFounded { village, from: parent.id, tile });
    }

    pub(crate) fn move_away(&mut self, k: usize) {
        let from = self.state.villages[k].tile;
        let Some(to) = self.best_place(from, self.rules.balance.village.move_range) else { return };
        let v = &mut self.state.villages[k];
        v.tile = to;
        v.shelter = v.shelter.min(35.0);
        v.wells = 0.0;
        v.dikes = 0.0;
        v.food = v.food.max(0.3);
        v.doing = Action::Move;
        if v.why[0] != Reason::NeedSafety {
            v.why = [Reason::NeedSafety, v.why[0]];
        }
        let village = v.id;
        self.events.push(Event::VillageMoved { village, from, to });
    }
}

fn nature(p: Personality, action: Action) -> (f32, Reason) {
    match action {
        Action::Build => (1.0 - p.bold, Reason::Careful),
        Action::Gather => (0.5 * (1.0 - p.bold) + 0.3, Reason::Careful),
        Action::Settle => (p.bold, Reason::Bold),
        Action::Move => (p.curious * 0.6, Reason::Curious),
        _ => (p.friendly, Reason::Friendly),
    }
}
