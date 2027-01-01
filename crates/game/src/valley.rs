//! The living valley: runs the simulation, and keeps houses on the map in step with it.

use crate::{Clock, Map, Place, WorldMap};
use bevy::prelude::*;
use sim::{Command as Order, Event as SimEvent, Rules, TileGrid, World as SimWorld};
use std::{
    sync::{Arc, LazyLock},
    time::Duration,
};

/// The shape of the planet. Every new world on it still goes its own way.
pub const SEED: u32 = 0;
/// Creatures that share a house.
const FAMILY: f32 = 3.0;
const FEWEST_HOUSES: usize = 3;
/// New houses appear at most this often, because the ground around them is drawn again.
const BUILD_PAUSE: f32 = 4.0;
/// Homes below this look worn, and look mended again above the second number.
const WORN: (f32, f32) = (30.0, 42.0);

static RULES: LazyLock<Arc<Rules>> =
    LazyLock::new(|| Arc::new(data::load().unwrap_or_else(|problems| panic!("problems in data/:\n{}", problems.join("\n")))));
static GRID: LazyLock<Arc<TileGrid>> = LazyLock::new(Arc::default);

/// The simulated world. The rest of the game reads it, and changes it only by giving orders.
#[derive(Resource)]
pub struct Valley {
    world: SimWorld,
    orders: Vec<Order>,
}

/// Something that happened in the simulation.
#[derive(Message, Clone, Debug)]
pub struct News(pub SimEvent);

/// Sent when a village needs its houses and ground drawn again.
#[derive(Message, Clone, Copy)]
pub struct Rebuilt {
    /// Middle of the changed ground.
    pub center: Vec3,
}

impl Valley {
    pub fn new(dice: u32) -> Self {
        Self::from(SimWorld::with_dice(SEED, dice, RULES.clone(), GRID.clone()))
    }

    /// A new world for creatures that the player has made.
    pub fn with_species(dice: u32, species: sim::Species) -> Self {
        Self::from(SimWorld::with_dice(SEED, dice, RULES.clone(), GRID.clone()).with_species(species))
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        SimWorld::from_bytes(bytes, RULES.clone(), GRID.clone()).filter(|w| w.state().seed == SEED).map(Self::from)
    }

    pub fn world(&self) -> &SimWorld {
        &self.world
    }

    /// Lets years pass at once, for previews and tests.
    pub fn fast_forward(&mut self, ticks: u64) {
        for _ in 0..ticks {
            self.world.tick(&[]);
        }
    }

    /// Sets the scene for a test.
    #[cfg(test)]
    pub fn change(&mut self, change: impl FnOnce(&mut sim::State)) {
        let mut state = self.world.state().clone();
        change(&mut state);
        self.world = SimWorld::from_state(state, RULES.clone(), GRID.clone());
    }

    pub fn order(&mut self, order: Order) {
        self.orders.push(order);
    }
}

impl From<SimWorld> for Valley {
    fn from(world: SimWorld) -> Self {
        Self { world, orders: Vec::new() }
    }
}

#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone)]
pub struct ValleySet;

pub struct ValleyPlugin;

impl Plugin for ValleyPlugin {
    fn build(&self, app: &mut App) {
        if !app.world().contains_resource::<Valley>() {
            app.insert_resource(Valley::new(SEED));
        }
        app.add_message::<News>().add_message::<Rebuilt>().add_systems(PreUpdate, (run, build).chain().in_set(ValleySet));
    }
}

fn run(time: Res<Time<Real>>, mut clock: ResMut<Clock>, mut valley: ResMut<Valley>, mut news: MessageWriter<News>) {
    let mut ticks = clock.0.advance(time.delta_secs_f64());
    let orders = std::mem::take(&mut valley.orders);
    // An order starts at once, even while the world is paused (POW-7). It moves time by a quarter of a second.
    if !orders.is_empty() {
        ticks = ticks.max(1);
    }
    for k in 0..ticks {
        let orders: &[Order] = if k == 0 { &orders } else { &[] };
        news.write_batch(valley.world.tick(orders).into_iter().map(News));
    }
}

/// Puts new villages on the map, takes away empty ones, and lets the rest grow.
fn build(time: Res<Time<Real>>, valley: Res<Valley>, map: Res<WorldMap>, mut last: Local<Duration>, mut rebuilt: MessageWriter<Rebuilt>) {
    let state = valley.world.state();
    let old = map.0.places();
    let moved = old.len() != state.villages.len() || state.villages.iter().any(|v| !old.iter().any(|p| p.id == v.id && p.tile == v.tile));
    if !moved && (time.elapsed() - *last).as_secs_f32() < BUILD_PAUSE {
        return;
    }
    let mut changed = Vec::new();
    let new: Vec<Arc<Place>> = state
        .villages
        .iter()
        .map(|v| {
            let houses = ((v.population / FAMILY) as usize).max(FEWEST_HOUSES);
            let before = old.iter().find(|p| p.id == v.id && p.tile == v.tile);
            let was_worn = before.is_some_and(|p| p.worn);
            let worn = v.spoiled || v.shelter < if was_worn { WORN.1 } else { WORN.0 };
            let fire = state.inventions.iter().any(|i| i == "fire");
            if let Some(p) = before {
                // Empty houses stay for a while, so that small changes do not flicker.
                let built = p.layout.huts.len();
                let grown = houses.min(p.plan.huts.len()) > built || houses + 3 < built;
                if !grown && p.worn == worn && p.fire == fire {
                    return p.clone();
                }
            }
            let plan = before.map_or_else(|| map.0.plan(&GRID, v.tile, state.land.valley[0]), |p| p.plan.clone());
            let place = Place { id: v.id, tile: v.tile, layout: plan.with_houses(houses), plan, worn, fire };
            changed.push(place.center(&map.0));
            Arc::new(place)
        })
        .collect();
    changed.extend(old.iter().filter(|p| !new.iter().any(|n| n.id == p.id && n.tile == p.tile)).map(|p| p.center(&map.0)));
    if !changed.is_empty() {
        *last = time.elapsed();
        map.0.set_places(new);
        rebuilt.write_batch(changed.into_iter().map(|center| Rebuilt { center }));
    }
}

impl Map {
    /// Where houses would go in a village on this tile.
    fn plan(&self, grid: &TileGrid, tile: u32, first: u32) -> Arc<sim::VillageLayout> {
        Arc::new(if tile == first {
            sim::VillageLayout::new(&self.terrain)
        } else {
            sim::VillageLayout::around(&self.terrain, sim::Site::new(grid.directions[tile as usize]))
        })
    }

    /// The middle of a tile, on the ground.
    pub fn tile_ground(&self, tile: u32) -> Vec3 {
        let up = GRID.directions[tile as usize];
        up * (sim::RADIUS + self.terrain.height(up).max(0.0))
    }
}
