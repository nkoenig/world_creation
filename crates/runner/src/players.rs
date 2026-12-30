//! Automated players (TDD-06 section 4). They see only what a person could see.

use sim::{Action, Command, Village, World, noise::Rng, rules::Field};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Player {
    /// Helps when it matters, spaces out gifts and leaves the rest alone.
    Balanced,
    /// Grants every wish at once.
    GrantEverything,
    DoNothing,
    OnlyDisasters,
    /// Any allowed action.
    Random,
}

impl Player {
    pub const ALL: [Player; 5] = [Player::Balanced, Player::GrantEverything, Player::DoNothing, Player::OnlyDisasters, Player::Random];

    pub fn name(self) -> &'static str {
        match self {
            Player::Balanced => "balanced",
            Player::GrantEverything => "grant everything",
            Player::DoNothing => "do nothing",
            Player::OnlyDisasters => "only disasters",
            Player::Random => "random",
        }
    }

    /// Asked twice a second of play, which is about as fast as a person decides.
    pub fn act(self, world: &World, rng: &mut Rng) -> Option<Command> {
        let command = match self {
            Player::Balanced => balanced(world),
            Player::GrantEverything => grant_everything(world),
            Player::DoNothing => None,
            Player::OnlyDisasters => only_disasters(world, rng),
            Player::Random => random(world, rng),
        }?;
        world.check(&command).is_ok().then_some(command)
    }
}

fn cast(power: &str, tile: u32) -> Option<Command> {
    Some(Command::CastPower { power: power.into(), tile, idea: None })
}

fn whisper(tile: u32, idea: Action) -> Option<Command> {
    Some(Command::CastPower { power: "whisper".into(), tile, idea: Some(idea) })
}

fn years_since(world: &World, tick: Option<u64>) -> f32 {
    tick.map_or(f32::MAX, |t| (world.state().tick - t) as f32 / 120.0)
}

fn balanced(world: &World) -> Option<Command> {
    let state = world.state();
    let v0 = &state.villages[0];
    if !state.inventions.iter().any(|i| i == "fire") {
        return cast("lightning", v0.tile);
    }
    for wish in &state.wishes {
        let v = state.village(wish.village)?;
        let ready = v.grit > 49.0 && v.last_gift().is_none();
        // A person gives a power time to work before trying another.
        let waiting = years_since(world, v.last_seen()) < 2.0;
        if waiting {
            continue;
        }
        match wish.kind.as_str() {
            "river_dried" | "fields_empty" if ready && world.read(v, Field::Flood) < 5.0 => return cast("rain", v.tile),
            "fields_empty" => return whisper(v.tile, Action::Gather),
            "too_crowded" if state.villages.len() < world.rules().balance.valley.max_villages => return whisper(v.tile, Action::Settle),
            "too_crowded" if ready => return cast("rain", v.tile),
            "water_rising" => return cast("dry_spell", v.tile),
            // A whisper gets noticed too, and scares nobody.
            "want_sign" if v.safety < 45.0 => return whisper(v.tile, Action::Festival),
            "want_sign" => return cast("lightning", v.tile),
            _ => {}
        }
    }
    // With belief to spare: wake up the lazy, keep being noticed, and help crowded villages spread out.
    let tank = world.rules().balance.belief.tank;
    if state.belief > tank * 0.6 {
        let quiet = |v: &&Village| years_since(world, v.last_seen()) > 3.0;
        if let Some(v) = state.villages.iter().filter(quiet).find(|v| v.spoiled) {
            return cast("lightning", v.tile);
        }
        let split = world.rules().balance.village.split_population;
        if state.villages.len() < world.rules().balance.valley.max_villages
            && let Some(v) = state.villages.iter().filter(quiet).find(|v| v.population > split && v.food > 0.5 && !v.spoiled)
        {
            return whisper(v.tile, Action::Settle);
        }
        if let Some(v) = state.villages.iter().filter(quiet).find(|v| v.shelter < 45.0 && !v.spoiled) {
            return whisper(v.tile, Action::Build);
        }
    }
    None
}

fn grant_everything(world: &World) -> Option<Command> {
    let state = world.state();
    state.wishes.iter().filter(|w| !w.helped).find_map(|wish| {
        let v = state.village(wish.village)?;
        let powers = &world.rules().wishes[&wish.kind].suggests;
        // The kindest player blesses homes rather than throwing lightning.
        if wish.kind == "too_crowded" && state.villages.len() < world.rules().balance.valley.max_villages {
            return whisper(v.tile, Action::Settle);
        }
        let power = powers.iter().find(|p| world.rules().powers[*p].counts_as_gift).or(powers.first())?;
        cast(power, v.tile)
    })
}

fn pick_village<'a>(world: &'a World, rng: &mut Rng) -> &'a Village {
    let villages = &world.state().villages;
    &villages[(rng.unit() * villages.len() as f32) as usize]
}

fn only_disasters(world: &World, rng: &mut Rng) -> Option<Command> {
    if world.state().belief < 20.0 {
        return None;
    }
    cast(if rng.unit() < 0.5 { "lightning" } else { "dry_spell" }, pick_village(world, rng).tile)
}

fn random(world: &World, rng: &mut Rng) -> Option<Command> {
    if rng.unit() > 0.05 {
        return None;
    }
    let state = world.state();
    let powers: Vec<&String> = world.rules().powers.keys().collect();
    let power = powers[(rng.unit() * powers.len() as f32) as usize].clone();
    let idea = Some(Action::CHOICES[(rng.unit() * 5.0) as usize]);
    let tile = if rng.unit() < 0.5 {
        pick_village(world, rng).tile
    } else {
        state.land.valley[(rng.unit() * state.land.valley.len() as f32) as usize]
    };
    match state.wishes.first() {
        Some(wish) if rng.unit() < 0.2 => Some(Command::DismissWish { wish: wish.id }),
        _ => Some(Command::CastPower { power, tile, idea }),
    }
}
