//! One world and its yearly routine. The game sends commands in and gets events back.

use crate::{
    TileGrid,
    clock::TICKS_PER_YEAR,
    events::{Command, Event, Reason, Refusal},
    land::{Land, SEASON_TICKS},
    random::Streams,
    rules::{Field, Rules},
    species::Species,
    state::{Action, Personality, State, Village, VillageId},
    terrain::Terrain,
};
use std::sync::Arc;

/// Villages take turns, each once per this many ticks.
pub(crate) const TURN: u64 = 10;
pub(crate) const TICK_YEARS: f32 = 1.0 / TICKS_PER_YEAR as f32;

#[derive(Clone)]
pub struct World {
    pub(crate) state: State,
    pub(crate) rules: Arc<Rules>,
    pub(crate) grid: Arc<TileGrid>,
    pub(crate) events: Vec<Event>,
}

pub(crate) fn years(years: f32) -> u64 {
    (years * TICKS_PER_YEAR as f32).round() as u64
}

impl World {
    pub fn new(seed: u32, rules: Arc<Rules>, grid: Arc<TileGrid>) -> Self {
        Self::with_dice(seed, seed, rules, grid)
    }

    /// `seed` shapes the land and `dice` decides everything that happens on it.
    pub fn with_dice(seed: u32, dice: u32, rules: Arc<Rules>, grid: Arc<TileGrid>) -> Self {
        let land = Land::new(&grid, &Terrain::new(seed), &rules);
        let home = land.valley[0];
        let state = State {
            seed,
            tick: 0,
            belief: rules.balance.belief.start,
            villages: Vec::new(),
            wishes: Vec::new(),
            ideas: 0.0,
            inventions: Vec::new(),
            land,
            reading: None,
            pending: Vec::new(),
            recent_wishes: Vec::new(),
            random: Streams::new(dice),
            next_id: 1,
            species: Species::STARTER,
        };
        let mut world = Self { state, rules, grid, events: Vec::new() };
        let rng = &mut world.state.random.free_will;
        let personality = Personality { bold: rng.unit(), curious: rng.unit(), stubborn: rng.range(0.0, 0.6), friendly: rng.unit() };
        let population = world.rules.balance.village.start_population;
        world.add_village(home, population, personality);
        world
    }

    /// The creatures that will live in a new world.
    pub fn with_species(mut self, species: Species) -> Self {
        self.state.species = species;
        self
    }

    /// Read-only. The world only changes through commands and ticks.
    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn rules(&self) -> &Rules {
        &self.rules
    }

    pub fn grid(&self) -> &TileGrid {
        &self.grid
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        postcard::to_allocvec(&(&self.state, self.state.species)).expect("a world can always be written")
    }

    /// `None` if the bytes are not a world from this version.
    pub fn from_bytes(bytes: &[u8], rules: Arc<Rules>, grid: Arc<TileGrid>) -> Option<Self> {
        let (mut state, rest) = postcard::take_from_bytes::<State>(bytes).ok()?;
        // Worlds from before the creature builder end here. Their creatures are the starter ones.
        if !rest.is_empty() {
            state.species = postcard::from_bytes(rest).ok()?;
        }
        (state.land.height.len() == grid.directions.len()).then(|| Self::from_state(state, rules, grid))
    }

    /// Continues from a state, such as one a test has set up.
    pub fn from_state(state: State, rules: Arc<Rules>, grid: Arc<TileGrid>) -> Self {
        Self { state, rules, grid, events: Vec::new() }
    }

    /// Equal worlds have equal hashes. Used to test that worlds repeat exactly.
    pub fn hash(&self) -> u64 {
        self.to_bytes().iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3))
    }

    /// Whether a command would work right now, and if not, why.
    pub fn check(&self, command: &Command) -> Result<(), Refusal> {
        match command {
            Command::CastPower { power, tile, idea } => self.check_power(power, *tile, *idea),
            Command::DismissWish { wish } | Command::ReadWish { wish: Some(wish) } => {
                if self.state.wishes.iter().any(|w| w.id == *wish) {
                    Ok(())
                } else {
                    Err(Refusal::WishIsGone)
                }
            }
            Command::ReadWish { wish: None } => Ok(()),
        }
    }

    /// Moves the world on by one tick. Commands that fail `check` are skipped.
    pub fn tick(&mut self, commands: &[Command]) -> Vec<Event> {
        for command in commands {
            if self.check(command).is_err() {
                continue;
            }
            match command {
                Command::CastPower { power, tile, idea } => self.cast(power, *tile, *idea),
                Command::DismissWish { wish } => self.ignore_wish(*wish),
                Command::ReadWish { wish } => self.state.reading = *wish,
            }
        }
        self.state.tick += 1;
        let tick = self.state.tick;

        if tick.is_multiple_of(SEASON_TICKS) {
            let State { land, random, .. } = &mut self.state;
            land.turn_season(tick, &self.rules, &mut random.climate);
        }
        self.state.land.update(tick, TICK_YEARS);
        self.run_pending();

        let ids: Vec<VillageId> = self.state.villages.iter().map(|v| v.id).collect();
        for &id in &ids {
            if (tick + u64::from(id)).is_multiple_of(TURN) {
                self.live(id);
            }
        }
        self.gain_belief_and_ideas();
        self.update_wishes();
        for &id in &ids {
            // Each village has its own day of the year for decisions.
            if (tick + u64::from(id) * 37).is_multiple_of(TICKS_PER_YEAR) {
                self.decide(id, None);
            }
        }
        std::mem::take(&mut self.events)
    }

    pub(crate) fn index(&self, id: VillageId) -> Option<usize> {
        self.state.villages.iter().position(|v| v.id == id)
    }

    pub(crate) fn new_id(&mut self) -> u32 {
        let id = self.state.next_id;
        self.state.next_id += 1;
        id
    }

    pub(crate) fn add_village(&mut self, tile: u32, population: f32, personality: Personality) -> VillageId {
        let id = self.new_id();
        let names = &self.rules.names;
        let rng = &mut self.state.random.free_will;
        let mut name = String::new();
        for _ in 0..20 {
            name = format!("{}{}", rng.pick(&names.first), rng.pick(&names.last));
            if self.state.villages.iter().all(|v| v.name != name) {
                break;
            }
        }
        let balance = &self.rules.balance;
        self.state.villages.push(Village {
            id,
            name,
            tile,
            population,
            food: 1.0,
            shelter: balance.village.start_shelter,
            joy: 60.0,
            safety: 80.0,
            wellbeing: 60.0,
            grit: balance.grit.start,
            spoiled: false,
            awe: balance.belief.start_awe,
            wells: 0.0,
            dikes: 0.0,
            personality,
            doing: Action::Build,
            why: [Reason::NeedShelter, Reason::Mood],
            founded: self.state.tick,
            seen: Vec::new(),
            trials: Vec::new(),
            hardship: None,
            helped: false,
            survived: Vec::new(),
            asked: Vec::new(),
        });
        id
    }

    /// Reads one fact about a village.
    pub fn read(&self, village: &Village, field: Field) -> f32 {
        match field {
            Field::Food => village.food,
            Field::Shelter => village.shelter,
            Field::Joy => village.joy,
            Field::Safety => village.safety,
            Field::Wellbeing => village.wellbeing,
            Field::Awe => village.awe,
            Field::Grit => village.grit,
            Field::Wells => village.wells,
            Field::Dikes => village.dikes,
            Field::Population => village.population,
            Field::Water => self.water_at(village.tile, village.wells),
            Field::Flood => self.flood_at(village.tile) * (1.0 - village.dikes),
            Field::Crowding => village.population / self.capacity(village).max(1.0) * 100.0,
        }
    }

    pub(crate) fn change(&mut self, index: usize, field: Field, amount: f32) {
        let max_food = self.rules.balance.village.max_food;
        let village = &mut self.state.villages[index];
        let (value, max) = match field {
            Field::Food => (&mut village.food, max_food),
            Field::Shelter => (&mut village.shelter, 100.0),
            Field::Joy => (&mut village.joy, 100.0),
            Field::Safety => (&mut village.safety, 100.0),
            Field::Wellbeing => (&mut village.wellbeing, 100.0),
            Field::Awe => (&mut village.awe, 100.0),
            Field::Grit => (&mut village.grit, 100.0),
            Field::Wells => (&mut village.wells, 25.0),
            Field::Dikes => (&mut village.dikes, 0.8),
            Field::Population => {
                village.population = (village.population * (1.0 + amount)).max(0.0);
                return;
            }
            Field::Water | Field::Flood | Field::Crowding => unreachable!("the data check refuses changes to {field:?}"),
        };
        *value = (*value + amount).clamp(0.0, max);
    }

    /// A sudden change in grit, which the player should be able to see.
    pub(crate) fn change_grit(&mut self, index: usize, amount: f32, reason: Reason) {
        self.change(index, Field::Grit, amount);
        let village = self.state.villages[index].id;
        self.events.push(Event::GritChanged { village, amount, reason });
    }
}
