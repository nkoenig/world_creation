//! Draws the world and turns touches into camera moves. World rules live in the `sim` crate.

// Bevy systems ask for what they need as arguments.
#![allow(clippy::too_many_arguments, clippy::type_complexity)]

pub mod audio;
pub mod builder;
pub mod camera;
pub mod creature_kit;
pub mod creatures;
pub mod effects;
pub mod hud;
pub mod lifecycle;
pub mod look;
pub mod meshes;
pub mod picture_check;
pub mod planet;
pub mod props;
pub mod quality;
pub mod saving;
pub mod sky;
pub mod speed_test;
#[cfg(test)]
mod tests;
pub mod valley;
pub mod village;

use bevy::{
    log::LogPlugin,
    prelude::*,
    render::{
        RenderPlugin,
        settings::{RenderCreation, WgpuFeatures, WgpuSettings},
    },
    window::WindowMode,
};
use sim::{Terrain, VillageLayout, WorldClock};
use std::sync::{Arc, RwLock};

/// The shape of the land and where villages stand. Shared with the terrain threads.
#[derive(Resource, Clone)]
pub struct WorldMap(pub Arc<Map>);

pub struct Map {
    pub terrain: Terrain,
    places: RwLock<Arc<Vec<Arc<Place>>>>,
}

/// How one village looks right now. A change makes a new one.
pub struct Place {
    pub id: sim::state::VillageId,
    pub tile: u32,
    /// Room for every house it could ever have.
    pub plan: Arc<VillageLayout>,
    /// The houses that are built.
    pub layout: VillageLayout,
    /// Spoiled villages and burnt ones have crooked houses.
    pub worn: bool,
    /// They have learned to make fire.
    pub fire: bool,
}

impl Map {
    pub fn places(&self) -> Arc<Vec<Arc<Place>>> {
        self.places.read().unwrap().clone()
    }

    fn set_places(&self, places: Vec<Arc<Place>>) {
        *self.places.write().unwrap() = Arc::new(places);
    }
}

impl WorldMap {
    pub fn new(seed: u32) -> Self {
        Self(Arc::new(Map { terrain: Terrain::new(seed), places: RwLock::default() }))
    }
}

#[derive(Resource, Default)]
pub struct Clock(pub WorldClock);

/// Everything except the window, so that the preview tool draws exactly what the game draws.
pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(WorldMap::new(valley::SEED)).init_resource::<Clock>().add_plugins((
            lifecycle::LifecyclePlugin,
            valley::ValleyPlugin,
            quality::QualityPlugin,
            camera::CameraPlugin,
            sky::SkyPlugin,
            planet::PlanetPlugin,
            village::VillagePlugin,
            creatures::CreaturePlugin,
            effects::EffectsPlugin,
        ));
    }
}

pub fn render_plugin() -> RenderPlugin {
    RenderPlugin {
        render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
            // Without this feature Bevy skips a culling shader that crashes the graphics driver of
            // Pixel 10 and 11 phones at startup (bevyengine/bevy#23754 and #25788). Bevy 0.20.1
            // already avoids it on some Pixel 10 models. This covers the rest.
            #[cfg(target_os = "android")]
            disabled_features: Some(WgpuFeatures::INDIRECT_FIRST_INSTANCE),
            #[cfg(not(target_os = "android"))]
            disabled_features: None::<WgpuFeatures>,
            ..default()
        })),
        ..default()
    }
}

#[bevy_main]
pub fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(LogPlugin { filter: "wgpu=error,naga=warn".into(), ..default() }).set(render_plugin()).set(
            WindowPlugin {
                primary_window: Some(Window {
                    title: "World Creation".into(),
                    #[cfg(target_os = "android")]
                    resizable: false,
                    #[cfg(target_os = "android")]
                    mode: WindowMode::BorderlessFullscreen(MonitorSelection::Primary),
                    #[cfg(not(target_os = "android"))]
                    mode: WindowMode::Windowed,
                    ..default()
                }),
                ..default()
            },
        ))
        .add_plugins((
            saving::SavingPlugin,
            GamePlugin,
            hud::HudPlugin,
            builder::BuilderPlugin,
            speed_test::SpeedTestPlugin,
            audio::AudioPlugin,
        ))
        .run();
}
