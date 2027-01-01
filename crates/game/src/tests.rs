//! Plays the whole game without a window or graphics chip: real touches in, real world state out.

use crate::{
    Clock, GamePlugin,
    builder::{Builder, BuilderPlugin, Model},
    camera::{CLOSEST, FARTHEST, Level, Rig},
    hud::{HudPlugin, Press},
    lifecycle::Session,
    planet::Chunks,
    quality::{MainCamera, Quality, WorldImage},
    speed_test::{SpeedTest, SpeedTestPlugin},
    valley::Valley,
};
use bevy::{
    anti_alias::fxaa::Fxaa,
    camera::visibility::NoFrustumCulling,
    input::{
        ButtonState,
        mouse::{MouseButtonInput, MouseMotion, MouseScrollUnit, MouseWheel},
        touch::{TouchInput, TouchPhase},
    },
    light::{Cascades, DirectionalLightShadowMap},
    log::LogPlugin,
    mesh::MeshTag,
    post_process::bloom::Bloom,
    prelude::*,
    render::{
        RenderPlugin,
        settings::{RenderCreation, WgpuSettings},
    },
    time::TimeUpdateStrategy,
    ui::UiGlobalTransform,
    window::{AppLifecycle, PrimaryWindow, WindowResized},
    winit::WinitPlugin,
};
use sim::Speed;
use std::time::Duration;

const FRAME: f32 = 1.0 / 30.0;
/// An empty part of the screen, away from every button.
const MIDDLE: Vec2 = Vec2::new(640.0, 360.0);

/// The game, and someone playing it.
pub struct Player {
    pub app: App,
    window: Entity,
}

impl Player {
    pub fn new() -> Self {
        Self::with(Valley::new(crate::valley::SEED))
    }

    pub fn with(valley: Valley) -> Self {
        Self::start(valley, Builder::default())
    }

    /// Someone who has never played before.
    pub fn first_time() -> Self {
        Self::start(Valley::new(crate::valley::SEED), Builder::first())
    }

    fn start(valley: Valley, builder: Builder) -> Self {
        let no_graphics = WgpuSettings { backends: None, ..default() };
        let mut app = App::new();
        app.add_plugins(
            DefaultPlugins
                .set(RenderPlugin { render_creation: RenderCreation::Automatic(Box::new(no_graphics)), ..default() })
                .disable::<WinitPlugin>()
                .disable::<LogPlugin>(),
        )
        .insert_resource(valley)
        .insert_resource(builder)
        .add_plugins((GamePlugin, HudPlugin, BuilderPlugin, SpeedTestPlugin, crate::audio::AudioPlugin));
        app.finish();
        app.cleanup();
        let window = app.world_mut().query_filtered::<Entity, With<PrimaryWindow>>().single(app.world()).unwrap();
        let mut player = Self { app, window };
        player.frames(3, FRAME);
        player
    }

    pub fn frames(&mut self, count: usize, seconds: f32) {
        self.app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(seconds)));
        for _ in 0..count {
            self.app.update();
        }
    }

    pub fn wait(&mut self, seconds: f32) {
        self.frames((seconds / FRAME).ceil() as usize, FRAME);
    }

    /// Waits until all terrain for this view is built. That happens on other threads, in real time,
    /// so the game hardly moves meanwhile. Otherwise villages would change faster than a slow computer can draw them.
    pub fn settle(&mut self) {
        for _ in 0..20_000 {
            self.frames(1, 0.0001);
            if self.get::<Chunks>().missing == 0 {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("the terrain never finished loading");
    }

    pub fn get<T: Resource>(&self) -> &T {
        self.app.world().resource::<T>()
    }

    /// Changes the world behind the player's back.
    pub fn change(&mut self, change: impl FnOnce(&mut sim::State)) {
        self.app.world_mut().resource_mut::<Valley>().change(change);
        self.frames(3, FRAME);
    }

    pub fn state(&self) -> &sim::State {
        self.get::<Valley>().world().state()
    }

    pub fn rig(&mut self) -> Mut<'_, Rig> {
        self.app.world_mut().resource_mut::<Rig>()
    }

    fn touch(&mut self, id: u64, phase: TouchPhase, position: Vec2) {
        let window = self.window;
        self.app.world_mut().write_message(TouchInput { phase, position, window, force: None, id });
    }

    pub fn tap(&mut self, position: Vec2) {
        self.touch(1, TouchPhase::Started, position);
        self.frames(2, FRAME);
        self.touch(1, TouchPhase::Ended, position);
        self.frames(2, FRAME);
    }

    /// Moves fingers in a straight line and leaves them on the screen.
    fn slide<const N: usize>(&mut self, from: [Vec2; N], to: [Vec2; N]) {
        for (id, &position) in from.iter().enumerate() {
            self.touch(id as u64, TouchPhase::Started, position);
        }
        self.frames(1, FRAME);
        for step in 1..=20 {
            for id in 0..N {
                self.touch(id as u64, TouchPhase::Moved, from[id].lerp(to[id], step as f32 / 20.0));
            }
            self.frames(1, FRAME);
        }
    }

    fn lift<const N: usize>(&mut self, at: [Vec2; N]) {
        for (id, &position) in at.iter().enumerate() {
            self.touch(id as u64, TouchPhase::Ended, position);
        }
        self.frames(1, FRAME);
    }

    /// A whole drag with one finger.
    pub fn swipe(&mut self, from: Vec2, to: Vec2) {
        self.slide([from], [to]);
        self.lift([to]);
    }

    pub fn resize(&mut self, size: Vec2) {
        self.app.world_mut().get_mut::<Window>(self.window).unwrap().resolution.set(size.x, size.y);
        let window = self.window;
        self.app.world_mut().write_message(WindowResized { window, width: size.x, height: size.y });
        self.frames(3, FRAME);
    }

    pub fn texts(&mut self) -> Vec<String> {
        let world = self.app.world_mut();
        world.query::<(&Text, &InheritedVisibility)>().iter(world).filter(|t| t.1.get()).map(|t| t.0.0.clone()).collect()
    }

    pub fn sees(&mut self, words: &str) -> bool {
        self.texts().iter().any(|t| t.contains(words))
    }

    /// Finds a button by the first line of words on it, as a player would, and taps it.
    pub fn press(&mut self, label: &str) {
        let world = self.app.world_mut();
        let button = world
            .query::<(&Text, &ChildOf)>()
            .iter(world)
            .find(|(text, _)| text.0.lines().next() == Some(label))
            .map(|(_, parent)| parent.parent());
        let button = button.unwrap_or_else(|| panic!("no button says {label}"));
        self.press_entity(button);
    }

    /// Finds a button without words by what it does.
    pub fn press_what(&mut self, what: &Press) {
        let world = self.app.world_mut();
        let found = world.query::<(Entity, &Press)>().iter(world).find(|(_, press)| *press == what).map(|b| b.0);
        self.press_entity(found.unwrap_or_else(|| panic!("no button for {what:?}")));
    }

    fn press_entity(&mut self, button: Entity) {
        let world = self.app.world();
        let node = world.get::<ComputedNode>(button).unwrap();
        let place = world.get::<UiGlobalTransform>(button).unwrap().translation * node.inverse_scale_factor();
        self.tap(place);
    }

    /// Chooses something from the menu, and closes the menu again.
    pub fn go(&mut self, label: &str) {
        self.press("Menu");
        self.press(label);
        if self.sees("Graphics:") {
            self.press("Close");
        }
    }

    /// How many creatures live in the valley.
    fn population(&self) -> usize {
        self.get::<Valley>().world().state().population().round() as usize
    }

    fn mouse(&mut self, button: MouseButton, state: ButtonState) {
        let window = self.window;
        self.app.world_mut().write_message(MouseButtonInput { button, state, window });
        self.frames(1, FRAME);
    }

    fn move_mouse(&mut self, delta: Vec2) {
        self.app.world_mut().write_message(MouseMotion { delta });
        self.frames(1, FRAME);
    }

    fn scroll(&mut self, unit: MouseScrollUnit, y: f32) {
        let window = self.window;
        self.app.world_mut().write_message(MouseWheel { unit, x: 0.0, y, window, phase: TouchPhase::Moved });
        self.frames(1, FRAME);
    }

    fn point_mouse_at(&mut self, position: Vec2) {
        self.app.world_mut().get_mut::<Window>(self.window).unwrap().set_cursor_position(Some(position));
    }

    /// Place, motion number and visibility of every creature.
    fn creatures(&mut self) -> Vec<(Vec3, u32, bool)> {
        let world = self.app.world_mut();
        let mut creatures = world.query_filtered::<(&Transform, &MeshTag, &Visibility), Without<Model>>();
        creatures.iter(world).map(|(t, tag, v)| (t.translation, tag.value >> 16, *v != Visibility::Hidden)).collect()
    }

    pub fn creatures_shown(&mut self) -> usize {
        self.creatures().iter().filter(|c| c.2).count()
    }
}

#[test]
fn the_game_opens_in_space_and_flies_to_the_village_and_back() {
    let mut player = Player::new();
    assert_eq!(player.rig().level, Level::Planet);
    assert_eq!(player.creatures().len(), Quality::MOST_CREATURES);
    assert_eq!(player.creatures_shown(), 0, "creatures are too small to draw from space");
    let start = player.rig().view;

    player.go("Village");
    assert!(player.rig().is_flying());
    player.wait(2.0);
    assert!(!player.rig().is_flying());
    assert_eq!(player.rig().level, Level::Village);
    assert!(player.creatures_shown().abs_diff(player.population()) <= 2, "one actor for each creature");
    player.settle();
    player.wait(0.6);
    player.press("Menu");
    assert!(player.sees("k triangles"), "{:?}", player.texts());
    player.press("Close");

    player.go("Back");
    player.wait(2.0);
    assert_eq!(player.rig().level, Level::Planet);
    assert!(player.rig().view.focus.distance(start.focus) < 1e-3);

    player.go("Region");
    player.wait(2.0);
    assert_eq!(player.rig().level, Level::Region);
    player.go("Space");
    player.wait(2.0);
    assert_eq!(player.rig().level, Level::Planet);
}

#[test]
fn stars_and_the_glow_show_only_in_space() {
    let mut player = Player::new();
    let shown = |player: &mut Player| {
        let world = player.app.world_mut();
        world.query_filtered::<&Visibility, With<NoFrustumCulling>>().iter(world).filter(|v| **v != Visibility::Hidden).count()
    };
    assert_eq!(shown(&mut player), 2);
    player.go("Village");
    player.wait(2.0);
    assert_eq!(shown(&mut player), 0);
}

#[test]
fn dragging_moves_the_world_and_a_flick_keeps_it_gliding() {
    let mut player = Player::new();
    player.go("Region");
    player.wait(2.0);
    let before = player.rig().view;
    let end = MIDDLE + Vec2::new(200.0, 0.0);
    player.slide([MIDDLE], [end]);
    let dragged = player.rig().view;
    let right = before.forward.cross(before.focus);
    assert!((dragged.focus - before.focus).dot(right) < -0.01, "the ground follows the finger");
    assert_eq!(dragged.distance, before.distance);

    player.lift([end]);
    player.wait(0.2);
    let gliding = player.rig().view.focus;
    assert!(gliding.distance(dragged.focus) > 1e-3);
    player.wait(5.0);
    let stopped = player.rig().view.focus;
    player.wait(1.0);
    assert_eq!(player.rig().view.focus, stopped);
}

#[test]
fn pinching_zooms_and_twisting_turns() {
    let mut player = Player::new();
    player.go("Region");
    player.wait(2.0);
    let before = player.rig().view;
    let (left, right) = (Vec2::new(-100.0, 0.0), Vec2::new(100.0, 0.0));
    player.slide([MIDDLE + left, MIDDLE + right], [MIDDLE + left * 2.0, MIDDLE + right * 2.0]);
    player.lift([MIDDLE + left * 2.0, MIDDLE + right * 2.0]);
    let zoomed = player.rig().view;
    // The first movement is skipped, because fingers that have just arrived would make the view jump.
    assert!((0.45..0.6).contains(&(zoomed.distance / before.distance)), "{}", zoomed.distance / before.distance);
    assert!(zoomed.forward.angle_between(before.forward) < 0.02);

    let (up, down) = (Vec2::new(0.0, -100.0), Vec2::new(0.0, 100.0));
    player.slide([MIDDLE + left, MIDDLE + right], [MIDDLE + up, MIDDLE + down]);
    player.lift([MIDDLE + up, MIDDLE + down]);
    assert!(player.rig().view.forward.angle_between(zoomed.forward) > 1.0);
}

#[test]
fn double_tap_flies_closer_but_one_tap_does_not() {
    let mut player = Player::new();
    let before = player.rig().view.distance;
    player.tap(MIDDLE);
    assert!(!player.rig().is_flying());
    player.tap(MIDDLE);
    assert!(player.rig().is_flying());
    player.wait(2.0);
    assert!((player.rig().view.distance / before - 0.35).abs() < 0.01);
}

#[test]
fn a_drag_that_starts_on_a_button_does_not_move_the_world() {
    let mut player = Player::new();
    let before = player.rig().view.focus;
    let world = player.app.world_mut();
    let button = world.resource::<crate::camera::ButtonAreas>().0[0].center();
    player.slide([button], [button - Vec2::new(0.0, 200.0)]);
    assert_eq!(player.rig().view.focus, before);
}

#[test]
fn the_mouse_can_drag_turn_zoom_and_press() {
    let mut player = Player::new();
    let start = player.rig().view;
    player.point_mouse_at(MIDDLE);
    player.mouse(MouseButton::Left, ButtonState::Pressed);
    player.move_mouse(Vec2::new(60.0, 10.0));
    player.mouse(MouseButton::Left, ButtonState::Released);
    let dragged = player.rig().view;
    assert!(dragged.focus.distance(start.focus) > 0.01);

    player.mouse(MouseButton::Right, ButtonState::Pressed);
    player.move_mouse(Vec2::new(100.0, 0.0));
    player.mouse(MouseButton::Right, ButtonState::Released);
    let turned = player.rig().view;
    assert!((turned.forward.angle_between(dragged.forward) - 0.5).abs() < 0.01);
    assert!(turned.focus.distance(dragged.focus) < 1e-5);

    player.scroll(MouseScrollUnit::Line, 1.0);
    let once = player.rig().view.distance;
    assert!((once / turned.distance - 0.88).abs() < 1e-3);
    player.scroll(MouseScrollUnit::Pixel, 50.0);
    assert!((player.rig().view.distance / once - 0.88).abs() < 1e-3);
    player.scroll(MouseScrollUnit::Line, 500.0);
    assert_eq!(player.rig().view.distance, CLOSEST);
    player.scroll(MouseScrollUnit::Line, -500.0);
    assert_eq!(player.rig().view.distance, FARTHEST);

    let button = player.get::<crate::camera::ButtonAreas>().0[0].center();
    player.point_mouse_at(button);
    player.mouse(MouseButton::Left, ButtonState::Pressed);
    player.move_mouse(Vec2::new(60.0, 0.0));
    player.mouse(MouseButton::Left, ButtonState::Released);
    assert_eq!(player.rig().view.distance, FARTHEST, "dragging off a button does nothing to the view");
}

#[test]
fn leaving_the_game_pauses_the_world_until_the_player_continues() {
    let mut player = Player::new();
    assert!(!player.sees("Welcome back"));
    player.app.world_mut().write_message(AppLifecycle::WillSuspend);
    player.wait(0.1);
    assert!(player.sees("Welcome back! The world waited for you."));
    assert!(player.sees("Play"));
    let tick = player.get::<Clock>().0.tick();
    // A second message for the same absence is not a second return.
    player.app.world_mut().write_message(AppLifecycle::Suspended);
    player.wait(3.0);
    assert_eq!(player.get::<Clock>().0.tick(), tick);
    assert_eq!(player.get::<Session>().returns, 1);

    player.press("Continue");
    player.wait(3.0);
    assert!(!player.sees("Welcome back"));
    assert!(player.get::<Clock>().0.tick() >= tick + 11);
}

#[test]
fn a_problem_from_last_time_is_shown_once() {
    let mut player = Player::new();
    player.app.world_mut().resource_mut::<Session>().last_problem = Some("it broke".into());
    player.wait(0.1);
    assert!(player.sees("The game stopped last time. Please send a screenshot.\n\nit broke"));
    player.press("Continue");
    player.wait(0.1);
    assert!(!player.sees("it broke"));
}

#[test]
fn the_pause_button_stops_creatures_and_time() {
    let mut player = Player::new();
    player.go("Village");
    player.wait(2.0);
    player.press("Pause");
    assert_eq!(player.get::<Clock>().0.speed, Speed::Paused);
    let (tick, before) = (player.get::<Clock>().0.tick(), player.creatures());
    player.frames(50, 0.1);
    assert_eq!(player.get::<Clock>().0.tick(), tick);
    assert_eq!(player.creatures(), before);

    player.press("Play");
    player.frames(200, 0.1);
    let after = player.creatures();
    let moved = before.iter().zip(&after).filter(|(a, b)| a.0.distance(b.0) > 0.5).count();
    assert!(moved > 10, "only {moved} creatures walked anywhere");
}

#[test]
fn creatures_walk_to_the_campfire_cheer_and_go_home() {
    let mut player = Player::new();
    player.go("Village");
    player.wait(2.0);
    let everyone = player.creatures_shown();
    player.app.world_mut().resource_mut::<Clock>().0.speed = Speed::Double;
    let mut stories = vec![Vec::new(); Quality::MOST_CREATURES];
    for _ in 0..200 {
        player.frames(3, 0.1);
        // Some of them may leave to start a second village.
        let map = player.get::<crate::WorldMap>().0.clone();
        let fires: Vec<Vec3> = map.places().iter().map(|p| p.center(&map)).collect();
        for (story, (place, motion, shown)) in stories.iter_mut().zip(player.creatures()) {
            if !shown {
                continue;
            }
            if story.last() != Some(&motion) {
                story.push(motion);
            }
            let to_fire = fires.iter().map(|f| f.distance(place)).fold(f32::MAX, f32::min);
            // Motion 2 is cheering, which only happens around the fire.
            assert!(motion != 2 || to_fire < 5.0);
            assert!(to_fire < sim::village::REACH);
        }
    }
    let whole_trip = [0, 1, 2, 1, 0];
    let done = stories.iter().filter(|s| s.windows(5).any(|w| w == whole_trip)).count();
    assert!(done > everyone / 2, "only {done} creatures went to the fire and home again");
}

#[test]
fn double_speed_runs_the_world_twice_as_fast() {
    let mut player = Player::new();
    let tick = player.get::<Clock>().0.tick();
    player.wait(5.0);
    let normal = player.get::<Clock>().0.tick() - tick;
    player.app.world_mut().resource_mut::<Clock>().0.speed = Speed::Double;
    player.wait(5.0);
    let double = player.get::<Clock>().0.tick() - tick - normal;
    assert!(double.abs_diff(normal * 2) <= 2, "{normal} and {double}");
}

#[test]
fn each_quality_level_changes_the_picture() {
    let mut valley = Valley::new(3);
    valley.change(|s| s.villages[0].population = 100.0);
    let mut player = Player::with(valley);
    player.go("Village");
    player.wait(2.0);
    let look = |player: &mut Player| {
        let world = player.app.world_mut();
        let effects = world.query_filtered::<(Has<Bloom>, Has<Fxaa>, &Msaa), With<MainCamera>>().single(world).unwrap();
        let (bloom, fxaa, msaa) = (effects.0, effects.1, *effects.2);
        let shadows = world.query::<&DirectionalLight>().iter(world).filter(|l| l.shadow_maps_enabled).count();
        let picture = &world.resource::<WorldImage>().0;
        (world.resource::<Assets<Image>>().get(picture).unwrap().size(), bloom, fxaa, msaa, shadows)
    };
    let everyone = player.creatures_shown();
    assert!(everyone > 60, "{everyone} of {}", player.population());
    player.press("Menu");
    assert_eq!(look(&mut player), (UVec2::new(1024, 576), true, true, Msaa::Off, 1));
    player.press("Graphics: Medium");
    player.wait(0.1);
    assert_eq!(look(&mut player), (UVec2::new(1280, 720), true, false, Msaa::Sample4, 1));
    player.press("Graphics: High");
    player.wait(0.1);
    assert_eq!(look(&mut player), (UVec2::new(768, 432), false, false, Msaa::Off, 0));
    assert_eq!(player.creatures_shown(), 60);
    player.press("Graphics: Low");
    player.wait(0.1);
    assert_eq!(*player.get::<Quality>(), Quality::Medium);
    assert_eq!(player.creatures_shown(), everyone);
}

#[test]
fn a_hidden_window_keeps_the_last_picture_size() {
    let mut player = Player::new();
    let window = player.window;
    let size = |player: &Player| player.get::<Assets<Image>>().get(&player.get::<WorldImage>().0).unwrap().size();
    let before = size(&player);
    player.app.world_mut().get_mut::<Window>(window).unwrap().resolution.set(0.0, 0.0);
    player.wait(0.1);
    assert_eq!(size(&player), before);
}

#[test]
fn the_speed_test_runs_to_the_end_and_reports() {
    let mut player = Player::new();
    player.go("Speed test");
    assert_eq!(player.get::<SpeedTest>().progress().as_deref(), Some("Testing: trip 1 of 10"));
    let mut seen = Vec::new();
    for _ in 0..400 {
        player.frames(5, 0.1);
        let Some(progress) = player.get::<SpeedTest>().progress() else { break };
        if seen.last() != Some(&progress) {
            seen.push(progress);
        }
    }
    assert_eq!(seen.len(), 13, "ten trips and three holds: {seen:?}");
    assert_eq!(seen.last().unwrap(), "Testing: Village");
    let report = player.get::<SpeedTest>().report.clone().expect("a report");
    // Every pretend frame took 100 ms, which is 10 frames per second and too slow.
    assert_eq!(report.lines().count(), 4);
    assert!(report.lines().all(|l| l.contains(": 10 fps") && l.ends_with("SLOW")), "{report}");
    assert!(player.sees("Speed test, Medium quality"));
    player.press("Continue");
    player.wait(0.1);
    assert!(!player.sees("Speed test, Medium quality"));
}

#[test]
fn choosing_a_place_stops_the_speed_test() {
    let mut player = Player::new();
    player.go("Speed test");
    player.wait(1.0);
    player.go("Village");
    player.wait(2.0);
    assert_eq!(player.get::<SpeedTest>().progress(), None);
    assert!(player.get::<SpeedTest>().report.is_none());
    assert_eq!(player.rig().level, Level::Village);
}

/// Shadows crawl and flicker when their map turns or slides by part of a texel between two frames.
#[test]
fn shadows_hold_still_while_the_camera_moves() {
    let mut player = Player::new();
    player.go("Village");
    player.wait(2.0);
    let map = player.get::<crate::WorldMap>().0.clone();
    let hut = map.places()[0].center(&map);
    // Where a fixed point of the village falls on the shadow map, in texels.
    let texel = |player: &mut Player| {
        let world = player.app.world_mut();
        let camera = world.query_filtered::<Entity, With<MainCamera>>().single(world).unwrap();
        let cascades = world.query::<&Cascades>().iter(world).find(|c| !c.cascades.is_empty()).expect("the sun has shadows");
        let cascade = &cascades.cascades[&camera][0];
        let clip = cascade.clip_from_world.project_point3(hut);
        clip.truncate() * world.resource::<DirectionalLightShadowMap>().size as f32 / 2.0
    };
    let mut before = texel(&mut player);
    let mut moved = 0.0f32;
    for _ in 0..60 {
        let view = &mut player.rig().view;
        view.focus = (view.focus + view.forward * 0.0003).normalize();
        view.distance *= 1.003;
        player.frames(1, FRAME);
        let after = texel(&mut player);
        let step = after - before;
        assert!((step - step.round()).abs().max_element() < 0.05, "{step}");
        moved += step.length();
        before = after;
    }
    assert!(moved > 50.0, "the shadow map follows the camera");
}

#[test]
fn the_sun_catches_up_after_a_long_walk() {
    let mut player = Player::new();
    player.go("Village");
    player.wait(2.0);
    let sun = |player: &mut Player| {
        let world = player.app.world_mut();
        world.query::<(&Transform, &DirectionalLight)>().iter(world).find(|l| l.1.shadow_maps_enabled).unwrap().0.rotation
    };
    let (start, focus) = (sun(&mut player), player.rig().view.focus);
    let east = focus.any_orthonormal_vector();
    player.rig().view.focus = (focus + east * 0.4).normalize();
    player.frames(1, FRAME);
    assert!(sun(&mut player).angle_between(start) < 0.1, "no sudden jump");
    player.wait(8.0);
    let rest = sun(&mut player);
    assert!(rest.angle_between(start) > 0.3);
    player.wait(1.0);
    assert_eq!(sun(&mut player), rest);
}
