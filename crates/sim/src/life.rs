//! Food, population, wellbeing, grit and belief (TDD-02 sections 4 to 6).

use crate::{
    events::{Event, Reason},
    rules::Field,
    state::{Action, Village, VillageId},
    will::HOME,
    world::{TICK_YEARS, TURN, World, years},
};

const TURN_YEARS: f32 = TURN as f32 * TICK_YEARS;
/// Hardship shorter than this does not count as surviving something.
const REAL_HARDSHIP: f32 = 0.75;

impl World {
    /// The village tile and the tiles around it, which feed it.
    pub(crate) fn fields(&self, tile: u32) -> impl Iterator<Item = u32> + '_ {
        std::iter::once(tile).chain(self.grid.neighbors(tile))
    }

    pub(crate) fn water_at(&self, tile: u32, wells: f32) -> f32 {
        let land = &self.state.land;
        let (mut sum, mut count, mut river) = (0.0, 0.0, 0.0);
        for t in self.fields(tile) {
            if land.is_dry_land(t) {
                sum += land.wetness(t);
                count += 1.0;
            }
            if land.river[t as usize] {
                river = 8.0;
            }
        }
        (sum / f32::max(count, 1.0) + river + wells).min(100.0)
    }

    pub(crate) fn flood_at(&self, tile: u32) -> f32 {
        self.state.land.flood[tile as usize]
    }

    /// How many creatures the land around a tile can feed now.
    pub fn capacity_at(&self, tile: u32) -> f32 {
        self.fields(tile).map(|t| self.state.land.harvest(t)).sum::<f32>() * self.rules.balance.village.food_per_fertility
    }

    pub fn capacity(&self, village: &Village) -> f32 {
        let effort = match village.doing {
            Action::Gather => 1.0 + self.rules.balance.village.gather_bonus,
            Action::Lounge => 1.0 - self.rules.balance.village.lounge_loss,
            _ => 1.0,
        };
        self.capacity_at(village.tile) * effort
    }

    /// 0 when spoiled and 1 when hardy, in a straight line between.
    fn hardiness(&self, village: &Village) -> f32 {
        let grit = &self.rules.balance.grit;
        if village.spoiled { 0.0 } else { ((village.grit - grit.spoiled) / (grit.hardy - grit.spoiled)).clamp(0.0, 1.0) }
    }

    /// The share of belief that a village's grit lets through, `g(grit)` in TDD-02.
    pub fn grit_share(&self, village: &Village) -> f32 {
        let least = self.rules.balance.grit.spoiled_share;
        least + (1.0 - least) * self.hardiness(village)
    }

    pub fn belief_per_year(&self) -> f32 {
        let sum: f32 = self.state.villages.iter().map(|v| v.population * v.wellbeing / 100.0 * v.awe / 100.0 * self.grit_share(v)).sum();
        sum.sqrt()
    }

    /// Spoiled villages invent nothing (GRT-2), wonder about the sky gives creatures ideas,
    /// and frightened creatures hide instead of inventing.
    pub fn ideas_per_year(&self) -> f32 {
        let ideas = &self.rules.balance.ideas;
        let wonder = |awe: f32| ideas.without_awe + (1.0 - ideas.without_awe) * (awe / ideas.full_awe).min(1.0);
        let calm = |safety: f32| (safety / ideas.full_safety).min(1.0);
        let sum: f32 = self
            .state
            .villages
            .iter()
            .map(|v| v.population * v.wellbeing / 100.0 * self.hardiness(v) * wonder(v.awe) * calm(v.safety))
            .sum();
        sum.sqrt()
    }

    /// The biggest thing holding belief back, or what is going well (BEL-6).
    pub fn belief_reason(&self) -> Reason {
        let state = &self.state;
        if state.belief >= self.rules.balance.belief.tank {
            return Reason::BeliefFull;
        }
        let people = state.population().max(1.0);
        let average = |f: &dyn Fn(&Village) -> f32| state.villages.iter().map(|v| f(v) * v.population).sum::<f32>() / people;
        if average(&|v| f32::from(v.spoiled)) > 0.4 {
            Reason::BeliefSpoiled
        } else if average(&|v| v.awe) < 30.0 {
            Reason::BeliefUnnoticed
        } else if average(&|v| v.wellbeing) < 45.0 {
            Reason::BeliefUnhappy
        } else if people < 30.0 {
            Reason::BeliefFew
        } else {
            Reason::BeliefGood
        }
    }

    pub(crate) fn gain_belief_and_ideas(&mut self) {
        let tank = self.rules.balance.belief.tank;
        self.state.belief = (self.state.belief + self.belief_per_year() * TICK_YEARS).min(tank);

        let ideas = self.rules.balance.ideas.clone();
        let Some(next) = ideas.inventions.iter().find(|i| !self.state.inventions.contains(i)) else { return };
        self.state.ideas += self.ideas_per_year() * TICK_YEARS;
        if self.state.ideas >= ideas.cost {
            self.state.ideas -= ideas.cost;
            self.invent(next.clone());
        }
    }

    pub(crate) fn invent(&mut self, invention: String) {
        self.state.inventions.push(invention.clone());
        self.events.push(Event::InventionMade { invention });
    }

    /// One village's turn.
    pub(crate) fn live(&mut self, id: VillageId) {
        let Some(k) = self.index(id) else { return };
        let rules = self.rules.clone();
        let (life, belief, grit) = (&rules.balance.village, &rules.balance.belief, &rules.balance.grit);
        let dt = TURN_YEARS;
        let tick = self.state.tick;

        let village = &self.state.villages[k];
        let capacity = self.capacity(village).max(1.0);
        let water = self.read(village, Field::Water);
        let flood = self.read(village, Field::Flood);

        let v = &mut self.state.villages[k];
        let yields = capacity / v.population.max(1.0);
        v.food = (v.food + (yields.min(1.6) - 1.0) * dt).clamp(0.0, life.max_food);
        if v.food > 0.05 || yields >= 1.0 {
            v.population += life.growth * v.population * (1.0 - v.population / capacity).max(-0.5) * dt;
        } else {
            v.population -= life.hunger_loss * ((1.0 - yields) * 2.0).min(1.0) * v.population * dt;
        }

        let decay = if v.spoiled { life.shelter_decay * 2.0 } else { life.shelter_decay };
        let built = if v.doing == Action::Build { life.build_gain } else { 0.0 };
        v.shelter = (v.shelter + (built - decay - flood * 0.35) * dt).clamp(0.0, 100.0);
        v.safety = (v.safety + (life.safety_rest - flood * 0.6 - v.safety) * 0.2 * dt).max(0.0);
        v.joy += (life.joy_rest + life.joy_from_awe * v.awe - v.joy) * 0.3 * dt;
        let fed = (v.food / 1.2).min(1.0) * (water / 35.0).min(1.0) * 100.0;
        let target = 0.4 * fed + 0.3 * v.shelter + 0.2 * v.safety + 0.1 * v.joy;
        v.wellbeing += (target - v.wellbeing) * 0.25 * dt;

        v.awe += (belief.awe_rest - v.awe).clamp(-belief.awe_fade * dt, belief.awe_fade * dt);
        v.grit += (grit.rest - v.grit).clamp(-grit.drift * dt, grit.drift * dt);

        // Wells silt up and walls wash away, so old solutions do not last forever.
        v.wells -= v.wells * life.upkeep * dt;
        v.dikes -= v.dikes * life.upkeep * dt;

        let memory = years(grit.memory_years);
        v.seen.retain(|s| s.tick + memory > tick);
        v.survived.retain(|&t| t + memory > tick);

        self.face_hardship(k, water, flood);
        self.finish_trials(k);
        self.watch_spoiling(k);
        self.watch_survival(k);
    }

    /// Getting through natural hardship without help builds grit.
    fn face_hardship(&mut self, k: usize, water: f32, flood: f32) {
        let tick = self.state.tick;
        let v = &mut self.state.villages[k];
        let hard = v.food < 0.2 || water < 30.0 || flood > 35.0;
        match (v.hardship, hard) {
            (None, true) => {
                v.hardship = Some(tick);
                // A disaster sent by the player has its own reward.
                v.helped = !v.trials.is_empty();
            }
            (Some(began), false) => {
                v.hardship = None;
                if !v.helped && tick - began >= years(REAL_HARDSHIP) {
                    let reward = self.rules.balance.grit.survived * 0.5f32.powi(v.survived.len() as i32);
                    v.survived.push(tick);
                    self.change_grit(k, reward, Reason::GritSurvived);
                }
            }
            _ => {}
        }
    }

    fn finish_trials(&mut self, k: usize) {
        let tick = self.state.tick;
        let v = &mut self.state.villages[k];
        let population = v.population;
        let mut reward = 0.0;
        v.trials.retain(|t| {
            let over = t.until <= tick;
            if over && population > t.population * 0.7 {
                reward += t.reward;
            }
            !over
        });
        if reward > 0.0 {
            self.change_grit(k, reward, Reason::GritSurvived);
        }
    }

    fn watch_spoiling(&mut self, k: usize) {
        let grit = &self.rules.balance.grit;
        let v = &mut self.state.villages[k];
        let village = v.id;
        if !v.spoiled && v.grit <= grit.spoiled {
            v.spoiled = true;
            v.doing = Action::Lounge;
            v.why = [Reason::Spoiled, Reason::Mood];
            self.events.push(Event::Spoiled { village });
        } else if v.spoiled && v.grit > grit.recovered {
            v.spoiled = false;
            self.events.push(Event::NoLongerSpoiled { village });
            self.decide(village, None);
        }
    }

    /// Small villages give up, but the first one always survives, so there is always a last one (CHS-4, LOS-1).
    fn watch_survival(&mut self, k: usize) {
        let life = &self.rules.balance.village;
        let (survivors, too_small) = (life.survivors, life.too_small);
        let v = &self.state.villages[k];
        let village = v.id;
        if k == HOME {
            if v.population < survivors {
                let gain = (self.rules.balance.grit.survivor_grit - v.grit).max(0.0);
                let v = &mut self.state.villages[k];
                v.population = survivors;
                v.food = v.food.max(0.5);
                // Only the first time they hit the bottom counts as a new start.
                if gain > 5.0 {
                    self.change_grit(k, gain, Reason::GritStartAgain);
                    self.events.push(Event::StartedAgain { village });
                }
            }
        } else if v.population < too_small {
            self.state.villages.remove(k);
            self.close_wishes_of(village);
            self.events.push(Event::VillageGone { village });
        }
    }
}
