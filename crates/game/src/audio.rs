//! Decides what should be heard: places, creatures, powers, news and music (TDD-05 section 5).
//!
//! The `sound` crate makes the sounds and `output` hands them to the phone. This part only sends orders.

pub mod output;
#[cfg(test)]
mod tests;

use crate::{
    Clock, WorldMap,
    builder::Builder,
    camera::{CameraSet, Level, Rig},
    creatures::Creature,
    hud::Pressed,
    lifecycle::{Session, read, write},
    valley::{News, Valley},
};
use bevy::prelude::*;
use sim::{
    Action, Event as SimEvent, Site, Species, Speed, Village, WishEnding,
    noise::{Rng, smoothstep},
};
use sound::{Cue, Feeling, Order, Scene, Tune, Voice};
use std::{
    f32::consts::TAU,
    sync::{Arc, mpsc::Sender},
};

const FILE: &str = "sound.txt";
/// Creatures further away than this can not be heard.
const EARSHOT: f32 = 85.0;
/// They are as loud as they get at this distance.
const CLOSE: f32 = 20.0;
/// The music listens to a village this close to the middle of the screen.
const VILLAGE_REACH: f32 = 150.0;
/// A village below the first number is in trouble, and is fine again above the second.
const TROUBLE: (f32, f32) = (35.0, 45.0);
const DEEP_WATER: f32 = 20.0;
/// Seconds between looks at the land around.
const LOOK_AGAIN: f32 = 0.5;
/// A chime is heard each time the jar fills by this share.
const BELIEF_STEP: f32 = 0.1;

/// What the player wants to hear. Kept between games.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SoundChoice {
    #[default]
    All,
    NoMusic,
    Off,
}

impl SoundChoice {
    const EACH: [Self; 3] = [Self::All, Self::NoMusic, Self::Off];

    pub fn name(self) -> &'static str {
        match self {
            Self::All => "on",
            Self::NoMusic => "no music",
            Self::Off => "off",
        }
    }

    pub fn next(self) -> Self {
        Self::EACH[(self as usize + 1) % Self::EACH.len()]
    }

    fn from_name(name: &str) -> Option<Self> {
        Self::EACH.into_iter().find(|s| s.name() == name)
    }
}

/// The line to the mixer.
#[derive(Resource)]
pub struct Speaker {
    line: Sender<Order>,
    scene: Scene,
    rng: Rng,
}

impl Speaker {
    pub fn new(line: Sender<Order>) -> Self {
        Self { line, scene: Scene::SILENT, rng: Rng::new(9) }
    }

    fn send(&self, order: Order) {
        // Nobody listens on computers, and that is fine.
        let _ = self.line.send(order);
    }

    fn play(&self, cue: Cue, volume: f32, side: f32) {
        // Without this, orders would pile up while the sound is off.
        if self.scene.volume > 0.0 {
            self.send(Order::Play { cue, volume, side });
        }
    }

    fn set(&mut self, scene: Scene) {
        if self.scene != scene {
            if (self.scene.volume > 0.0) != (scene.volume > 0.0) {
                output::want(scene.volume > 0.0);
            }
            self.scene = scene;
            self.send(Order::Scene(scene));
        }
    }
}

pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        if !app.world().contains_resource::<Speaker>() {
            app.insert_resource(Speaker::new(output::open()));
        }
        app.insert_resource(read(FILE).and_then(|name| SoundChoice::from_name(&name)).unwrap_or_default())
            .add_message::<Pressed>()
            .add_systems(
                Update,
                (remember.run_if(resource_changed::<SoundChoice>), surroundings, voice, taps, news, belief, chatter, birds)
                    .chain()
                    .after(CameraSet)
                    .after(crate::hud::press),
            );
    }
}

fn remember(choice: Res<SoundChoice>) {
    if !choice.is_added() {
        write(FILE, choice.name());
    }
}

/// The part of the land around the middle of the screen that is under water, from 0 to 1.
fn water_near(map: &WorldMap, rig: &Rig) -> f32 {
    let site = Site::new(rig.view.focus);
    let reach = (rig.view.distance * 0.45).clamp(8.0, 150.0);
    let wet = (0..16)
        .filter(|k| {
            let (sin, cos) = (*k as f32 / 16.0 * TAU).sin_cos();
            let far = if k % 2 == 0 { reach } else { reach * 0.5 };
            map.0.terrain.height(site.direction(far * cos, far * sin)) < 0.0
        })
        .count();
    wet as f32 / 16.0
}

/// How much of a far ring of rain clouds can be heard.
fn rain_near(map: &WorldMap, rig: &Rig, valley: &Valley) -> f32 {
    let land = &valley.world().state().land;
    let nearest = land
        .spells
        .iter()
        .filter(|s| s.moisture > 0.0)
        .map(|s| map.0.tile_ground(s.center).normalize().distance(rig.view.focus) * sim::RADIUS)
        .fold(f32::MAX, f32::min);
    (1.0 - smoothstep(70.0, 190.0, nearest)) * (1.0 - smoothstep(200.0, 700.0, rig.view.distance))
}

fn in_trouble(village: &Village, flood: f32, already: bool) -> bool {
    village.wellbeing < if already { TROUBLE.1 } else { TROUBLE.0 } || flood > DEEP_WATER
}

fn choose_tune(now: Tune, rig: &Rig, map: &WorldMap, valley: &Valley) -> Tune {
    if rig.level == Level::Planet {
        return Tune::Stars;
    }
    let state = valley.world().state();
    let near = crate::hud::nearest(&map.0, rig, VILLAGE_REACH).and_then(|id| state.village(id));
    match near {
        Some(v) if in_trouble(v, state.land.flood[v.tile as usize], now == Tune::Danger) => Tune::Danger,
        Some(v) if v.doing == Action::Festival => Tune::Campfire,
        _ => Tune::Morning,
    }
}

/// Wind, water, rain and music follow the camera.
fn surroundings(
    time: Res<Time<Real>>,
    (choice, session, clock): (Res<SoundChoice>, Res<Session>, Res<Clock>),
    rig: Res<Rig>,
    map: Res<WorldMap>,
    valley: Res<Valley>,
    builder: Option<Res<Builder>>,
    mut speaker: ResMut<Speaker>,
    (mut water, mut wait): (Local<f32>, Local<f32>),
) {
    if *choice == SoundChoice::Off || session.welcome_back {
        speaker.set(Scene::SILENT);
        return;
    }
    let music = if *choice == SoundChoice::All { Scene::MUSIC } else { 0.0 };
    if builder.is_some_and(|b| b.draft.is_some()) {
        // A calm place to think.
        speaker.set(Scene { volume: 1.0, places: [0.0, 0.15, 0.0, 0.0], music: music * 0.7, tune: Tune::Morning });
        return;
    }
    *wait -= time.delta_secs();
    if *wait <= 0.0 {
        *wait = LOOK_AGAIN;
        *water = water_near(&map, &rig);
    }
    let far = rig.view.distance;
    let space = smoothstep(450.0, 1500.0, far);
    let wind = (0.2 + 0.4 * smoothstep(40.0, 300.0, far)) * (1.0 - space);
    let waves = (*water * 2.5).min(1.0) * 0.6 * (1.0 - smoothstep(250.0, 900.0, far));
    let rain = if clock.0.speed == Speed::Paused { 0.0 } else { rain_near(&map, &rig, &valley) };
    // Steps, so that a slow camera does not send an order in every frame.
    let places = [space * 0.9, wind, waves, rain].map(|v| (v * 50.0).round() / 50.0);
    let tune = choose_tune(speaker.scene.tune, &rig, &map, &valley);
    speaker.set(Scene { volume: 1.0, places, music, tune });
}

/// Gives the creatures the voice of their species, and lets a creature in the builder try out its new one.
fn voice(valley: Res<Valley>, builder: Option<Res<Builder>>, speaker: Res<Speaker>, mut known: Local<Option<Species>>) {
    let draft = builder.as_ref().and_then(|b| b.draft.as_ref()).map(|d| d.species);
    let species = draft.unwrap_or(valley.world().state().species);
    let Some(before) = known.replace(species) else {
        make_voice(&speaker, species, false);
        return;
    };
    if before != species {
        make_voice(&speaker, species, draft.is_some() && speaker.scene.volume > 0.0);
    }
}

/// On its own thread, because it takes longer than a frame.
fn make_voice(speaker: &Speaker, species: Species, hello: bool) {
    let line = speaker.line.clone();
    std::thread::spawn(move || {
        let _ = line.send(Order::Voice(Arc::new(Voice::new(&species))));
        if hello {
            let _ = line.send(Order::Play { cue: Cue::Says(Feeling::Happy), volume: 0.9, side: 0.0 });
        }
    });
}

fn taps(mut pressed: MessageReader<Pressed>, speaker: Res<Speaker>) {
    if pressed.read().count() > 0 {
        speaker.play(Cue::Tap, 1.0, 0.0);
    }
}

/// The sound of something that happened, and how loud it is.
fn cue_for(event: &SimEvent) -> Option<(Cue, f32)> {
    Some(match event {
        SimEvent::PowerCast { power, .. } => (Cue::of_power(power)?, 1.0),
        SimEvent::FlipSide { power, .. } => (Cue::of_flip_side(power)?, 0.9),
        SimEvent::Spoiled { .. } => (Cue::Spoiled, 0.8),
        SimEvent::WishOpened { .. } => (Cue::Wish, 0.9),
        SimEvent::WishClosed { ending, .. } => match ending {
            WishEnding::Granted => (Cue::Granted, 0.9),
            WishEnding::Alone => (Cue::Alone, 0.7),
            WishEnding::Unsolved => (Cue::Unsolved, 0.7),
            WishEnding::Eased => return None,
        },
        SimEvent::VillageFounded { .. } => (Cue::Founded, 0.9),
        SimEvent::VillageGone { .. } => (Cue::Gone, 0.9),
        SimEvent::InventionMade { .. } => (Cue::Invention, 0.9),
        _ => return None,
    })
}

fn news(mut news: MessageReader<News>, speaker: Res<Speaker>) {
    for (cue, volume) in news.read().filter_map(|n| cue_for(&n.0)) {
        speaker.play(cue, volume, 0.0);
    }
}

fn belief(valley: Res<Valley>, speaker: Res<Speaker>, mut step: Local<Option<i32>>) {
    let world = valley.world();
    let now = (world.state().belief / world.rules().balance.belief.tank / BELIEF_STEP + 0.001).floor() as i32;
    // A bigger jump means that another world was opened.
    if step.replace(now).is_some_and(|before| now == before + 1) {
        speaker.play(Cue::Belief, 1.0, 0.0);
    }
}

/// How loud something at this distance is.
fn loudness(distance: f32) -> f32 {
    (CLOSE / distance.max(CLOSE)) * (1.0 - smoothstep(EARSHOT * 0.6, EARSHOT, distance))
}

fn feeling(village: &Village, dice: f32) -> Feeling {
    match village {
        v if v.wellbeing < TROUBLE.0 => Feeling::Sad,
        v if v.doing == Action::Festival => Feeling::Happy,
        v if v.wellbeing > 75.0 && dice < 0.35 => Feeling::Happy,
        _ if dice > 0.85 => Feeling::Asking,
        _ => Feeling::Chatting,
    }
}

/// Creatures near the camera talk. Each voice comes from a creature that is really there.
fn chatter(
    time: Res<Time<Real>>,
    (clock, builder): (Res<Clock>, Option<Res<Builder>>),
    rig: Res<Rig>,
    valley: Res<Valley>,
    mut speaker: ResMut<Speaker>,
    creatures: Query<(&Creature, &Transform)>,
    mut wait: Local<f32>,
) {
    *wait -= time.delta_secs();
    if *wait > 0.0 || clock.0.speed == Speed::Paused || rig.level == Level::Planet || builder.is_some_and(|b| b.draft.is_some()) {
        return;
    }
    let eye = rig.eye();
    // Near ones are more likely to be picked.
    let mut total = 0.0;
    let mut picked = None;
    for (creature, at) in &creatures {
        let loud = loudness(at.translation.distance(eye));
        if let Some(village) = creature.village_id().filter(|_| loud > 0.0) {
            total += loud;
            if speaker.rng.unit() * total <= loud {
                picked = Some((village, at.translation, loud));
            }
        }
    }
    let Some((village, at, loud)) = picked else {
        *wait = 0.3;
        return;
    };
    // A crowd talks more than a family.
    *wait = speaker.rng.range(0.7, 2.2) + 3.0 / (1.0 + total);
    let Some(village) = valley.world().state().village(village) else { return };
    let side = (at - eye).normalize_or_zero().dot(rig.view_right()) * 2.0;
    let feeling = feeling(village, speaker.rng.unit());
    speaker.play(Cue::Says(feeling), loud, side.clamp(-0.8, 0.8));
}

fn birds(time: Res<Time<Real>>, clock: Res<Clock>, rig: Res<Rig>, mut speaker: ResMut<Speaker>, mut wait: Local<f32>) {
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    *wait = speaker.rng.range(3.0, 11.0);
    let raining = speaker.scene.places[3] > 0.1;
    // Nothing else lives in space, and the builder has a height of its own.
    if clock.0.speed != Speed::Paused && rig.level != Level::Planet && !raining {
        let (volume, side) = (speaker.rng.range(0.4, 1.0), speaker.rng.range(-0.9, 0.9));
        speaker.play(Cue::Bird, volume, side);
    }
}
