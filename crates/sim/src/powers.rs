//! What powers do (TDD-04 section 1). Powers are data, built from a few kinds of effect.

use crate::{
    events::{Event, Reason, Refusal},
    land::Spell,
    rules::{Effect, Family, Field, Level, Power},
    state::{Action, Pending, Seen, Trial},
    world::{World, years},
};

impl World {
    /// Belief it takes, rounded up.
    pub fn cost(&self, power: &Power) -> f32 {
        // The small step back keeps 0.12 x 100 at 12, not 13.
        (power.cost_share * self.rules.balance.belief.tank - 0.001).ceil()
    }

    /// The tiles a power would touch, for showing on the ground before the player confirms.
    pub fn area(&self, power: &Power, tile: u32) -> Vec<u32> {
        self.grid.within(tile, power.radius_tiles)
    }

    /// The village a village-level power would reach. Its fields count as part of it.
    pub fn village_near(&self, tile: u32) -> Option<usize> {
        let at = |t: u32| self.state.villages.iter().position(|v| v.tile == t);
        self.fields(tile).find_map(at)
    }

    pub(crate) fn check_power(&self, power: &str, tile: u32, idea: Option<Action>) -> Result<(), Refusal> {
        let power = self.rules.powers.get(power).ok_or(Refusal::UnknownPower)?;
        if self.state.belief < self.cost(power) {
            return Err(Refusal::NotEnoughBelief);
        }
        if !self.state.land.valley.contains(&tile) {
            return Err(Refusal::OutsideValley);
        }
        if power.level == Level::Village && self.village_near(tile).is_none() {
            return Err(Refusal::NoVillageHere);
        }
        if power.effects.contains(&Effect::Suggest) && !idea.is_some_and(|i| Action::CHOICES.contains(&i)) {
            return Err(Refusal::NeedsIdea);
        }
        Ok(())
    }

    /// `check_power` must have passed.
    pub(crate) fn cast(&mut self, id: &str, tile: u32, idea: Option<Action>) {
        let rules = self.rules.clone();
        let power = &rules.powers[id];
        let cost = self.cost(power);
        self.state.belief -= cost;
        self.events.push(Event::PowerCast { power: id.into(), tile, cost });

        // A village power goes to the village itself, even if the player tapped its fields.
        let tile = match self.village_near(tile) {
            Some(k) if power.level == Level::Village => self.state.villages[k].tile,
            _ => tile,
        };
        let area = self.area(power, tile);
        for k in 0..self.state.villages.len() {
            if area.contains(&self.state.villages[k].tile) {
                self.witness(k, id, power);
            }
        }
        for effect in &power.effects {
            self.apply(id, effect, tile, power.radius_tiles, idea);
        }
        for flip in &power.flip_side {
            if self.state.random.powers.chance(flip.chance) {
                let at = self.state.tick + years(flip.delay_years);
                self.state.pending.push(Pending { at, power: id.into(), tile, radius: power.radius_tiles, effect: flip.effect.clone() });
            }
        }
    }

    /// Gifts close together hurt more (GRT-3). `skip` leaves out the newest gifts.
    pub(crate) fn gift_crowding(&self, k: usize, skip: usize) -> f32 {
        let grit = &self.rules.balance.grit;
        let gifts = self.state.villages[k].seen.iter().filter(|s| s.gift).count().saturating_sub(skip);
        (1.0 + grit.crowding * gifts as f32).min(grit.crowding_max)
    }

    /// Awe, grit and help, for one village that sees a power.
    fn witness(&mut self, k: usize, id: &str, power: &Power) {
        let rules = self.rules.clone();
        let (belief, grit) = (&rules.balance.belief, &rules.balance.grit);
        let tick = self.state.tick;
        let village = &self.state.villages[k];
        let repeats = village.seen.iter().filter(|s| s.power == id).count() as i32;
        let crowding = self.gift_crowding(k, 0);
        let fading = 0.5f32.powi(repeats);
        let (awe, loss) = match power.level {
            Level::Village => (belief.awe_village, grit.gift_village),
            Level::Region => (belief.awe_region, grit.gift_region),
        };
        self.change(k, Field::Awe, awe * fading);
        if power.counts_as_gift {
            self.change_grit(k, -loss * crowding, if crowding > 1.0 { Reason::GritManyGifts } else { Reason::GritGift });
        }

        let village = &mut self.state.villages[k];
        village.helped = true;
        village.seen.push(Seen { tick, power: id.into(), gift: power.counts_as_gift });
        if power.family == Family::Disaster {
            let lasts = power.effects.iter().map(|e| if let Effect::Moisture { years, .. } = e { *years } else { 1.0 }).fold(1.0, f32::max);
            village.trials.push(Trial { until: tick + years(lasts), population: village.population, reward: grit.survived * fading });
        }
        let id = village.id;
        for wish in self.state.wishes.iter_mut().filter(|w| w.village == id) {
            wish.helped = true;
        }
    }

    pub(crate) fn run_pending(&mut self) {
        let tick = self.state.tick;
        let (due, later) = std::mem::take(&mut self.state.pending).into_iter().partition(|p| p.at <= tick);
        self.state.pending = later;
        let due: Vec<Pending> = due;
        for p in due {
            self.apply(&p.power, &p.effect, p.tile, p.radius, None);
            self.events.push(Event::FlipSide { power: p.power, tile: p.tile });
        }
    }

    fn apply(&mut self, power: &str, effect: &Effect, tile: u32, radius: u32, idea: Option<Action>) {
        let tiles = self.grid.within(tile, radius);
        let inside: Vec<usize> = (0..self.state.villages.len()).filter(|&k| tiles.contains(&self.state.villages[k].tile)).collect();
        let mut spell = |moisture: f32, fertility: f32, lasts: f32| {
            let until = self.state.tick + years(lasts);
            self.state.land.spells.push(Spell { power: power.into(), center: tile, tiles: tiles.clone(), moisture, fertility, until });
        };
        match effect {
            Effect::Moisture { amount, years } => spell(*amount, 0.0, *years),
            Effect::Fertility { amount, years } => spell(0.0, *amount, *years),
            Effect::Village { field, amount } => {
                for k in inside {
                    self.change(k, *field, *amount);
                }
            }
            Effect::Flood { amount } => {
                for t in tiles {
                    if self.state.land.is_low(t) {
                        let flood = &mut self.state.land.flood[t as usize];
                        *flood = (*flood + amount).clamp(0.0, 100.0);
                    }
                }
            }
            Effect::Fire { damage } => {
                for k in inside {
                    // Fire spreads fully on dry ground and hardly at all on wet ground.
                    let wet = self.state.land.wetness(self.state.villages[k].tile);
                    let burn = ((90.0 - wet) / 50.0).clamp(0.1, 1.0);
                    self.change(k, Field::Shelter, -damage * burn);
                    self.change(k, Field::Safety, -damage * burn);
                    self.change(k, Field::Population, -damage * burn / 1000.0);
                }
            }
            Effect::Teach { invention } => {
                if !self.state.inventions.contains(invention) && !inside.is_empty() {
                    self.invent(invention.clone());
                }
            }
            Effect::Suggest => {
                for k in inside {
                    self.decide(self.state.villages[k].id, idea);
                }
            }
        }
    }
}
