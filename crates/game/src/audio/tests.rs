//! Listens to the orders of the game while someone plays it, and once to the real sound.

use super::*;
use crate::{lifecycle::Session, tests::Player};
use bevy::window::AppLifecycle;
use sound::Mixer;
use std::sync::mpsc::{Receiver, channel};

const SPACE: usize = 0;
const WIND: usize = 1;
const RAIN: usize = 3;

struct Listener {
    player: Player,
    line: Receiver<Order>,
    scene: Scene,
    voices: usize,
}

/// A sound that was ordered: what, how loud and from which side.
type Heard = Vec<(Cue, f32, f32)>;

impl Listener {
    fn to(mut player: Player) -> Self {
        let (speaker, line) = channel();
        player.app.insert_resource(Speaker::new(speaker));
        Self { player, line, scene: Scene::SILENT, voices: 0 }
    }

    /// Everything that was ordered since the last time.
    fn heard(&mut self) -> Heard {
        let mut heard = Vec::new();
        for order in self.line.try_iter() {
            match order {
                Order::Scene(scene) => self.scene = scene,
                Order::Play { cue, volume, side } => heard.push((cue, volume, side)),
                Order::Voice(_) => self.voices += 1,
            }
        }
        heard
    }

    fn hears(&mut self, cue: Cue) -> bool {
        self.heard().iter().any(|h| h.0 == cue)
    }

    fn voices_in(&mut self, seconds: f32) -> Heard {
        self.heard();
        self.player.wait(seconds);
        self.heard().into_iter().filter(|h| matches!(h.0, Cue::Says(_))).collect()
    }
}

fn village() -> Listener {
    let mut player = Player::new();
    player.go("Village");
    player.wait(2.5);
    Listener::to(player)
}

#[test]
fn creatures_talk_when_the_player_is_near_them() {
    let mut ear = village();
    let near = ear.voices_in(30.0);
    assert!(near.len() > 5, "only {} voices", near.len());
    assert!(near.iter().any(|h| h.2 < -0.05) && near.iter().any(|h| h.2 > 0.05), "they are on both sides");
    let loudest = |heard: &Heard| heard.iter().map(|h| h.1).fold(0.0, f32::max);

    let mut view = ear.player.rig().view;
    view.distance = 55.0;
    ear.player.rig().fly(view);
    ear.player.wait(2.0);
    let farther = ear.voices_in(30.0);
    assert!(!farther.is_empty() && loudest(&farther) < loudest(&near), "softer from further away");

    ear.player.go("Space");
    ear.player.wait(3.0);
    assert!(ear.voices_in(20.0).is_empty(), "nobody is heard from space");
}

#[test]
fn a_paused_village_is_quiet() {
    let mut ear = village();
    ear.player.press("Pause");
    ear.player.wait(0.5);
    assert!(ear.voices_in(20.0).is_empty());
    assert_eq!(ear.scene.volume, 1.0, "the wind and the music go on");
}

#[test]
fn places_change_with_the_height_of_the_camera() {
    let mut ear = Listener::to(Player::new());
    ear.player.wait(0.5);
    ear.heard();
    assert!(ear.scene.places[SPACE] > 0.5 && ear.scene.places[WIND] < 0.1);
    assert_eq!(ear.scene.tune, Tune::Stars);
    ear.player.go("Region");
    ear.player.wait(3.0);
    ear.heard();
    assert!(ear.scene.places[SPACE] == 0.0 && ear.scene.places[WIND] > 0.3);
    assert_eq!(ear.scene.tune, Tune::Morning);
}

#[test]
fn the_music_knows_how_the_village_feels() {
    let mut ear = village();
    ear.player.change(|s| s.villages[0].doing = Action::Festival);
    ear.heard();
    assert_eq!(ear.scene.tune, Tune::Campfire);
    ear.player.change(|s| {
        s.villages[0].wellbeing = 20.0;
        s.villages[0].doing = Action::Gather;
    });
    ear.heard();
    assert_eq!(ear.scene.tune, Tune::Danger);
    let village = ear.player.state().villages[0].clone();
    let with = |wellbeing: f32| {
        let mut village = village.clone();
        village.wellbeing = wellbeing;
        village
    };
    assert!(in_trouble(&with(40.0), 0.0, true) && !in_trouble(&with(40.0), 0.0, false), "the music does not flicker");
    assert!(in_trouble(&with(90.0), 50.0, false), "a flood is trouble");
    assert_eq!(feeling(&with(20.0), 0.5), Feeling::Sad);
    assert_eq!(feeling(&with(90.0), 0.1), Feeling::Happy);
    assert_eq!(feeling(&with(60.0), 0.9), Feeling::Asking);
    assert_eq!(feeling(&with(60.0), 0.5), Feeling::Chatting);
}

#[test]
fn rain_is_heard_when_it_is_used_and_while_it_falls() {
    let mut ear = Listener::to(Player::new());
    ear.player.go("Region");
    ear.player.press("Watch them");
    ear.player.wait(2.0);
    ear.player.change(|s| s.belief = 90.0);
    ear.heard();
    ear.player.press("Rain");
    assert!(ear.hears(Cue::Tap));
    ear.player.press("Use rain");
    ear.player.wait(0.5);
    assert!(ear.hears(Cue::Rain));
    assert!(ear.scene.places[RAIN] > 0.5);
    ear.player.press("Pause");
    ear.player.wait(0.2);
    ear.heard();
    assert_eq!(ear.scene.places[RAIN], 0.0, "the drops hang still");
}

#[test]
fn every_power_has_its_own_sound_and_every_risk_too() {
    let rules = data::load().unwrap();
    let mut cues = Vec::new();
    for (id, power) in &rules.powers {
        cues.push(Cue::of_power(id).unwrap_or_else(|| panic!("{id} is silent")));
        if !power.flip_side.is_empty() {
            cues.push(Cue::of_flip_side(id).unwrap_or_else(|| panic!("the risk of {id} is silent")));
        }
    }
    for (k, cue) in cues.iter().enumerate() {
        assert!(!cues[..k].contains(cue), "{cue:?} is used twice");
    }
    assert_eq!((Cue::of_power("nonsense"), Cue::of_flip_side("nonsense")), (None, None));
}

#[test]
fn news_has_a_sound() {
    let mut ear = Listener::to(Player::new());
    ear.player.wait(0.2);
    let closed = |ending| SimEvent::WishClosed { wish: 1, village: 1, kind: String::new(), ending, text: String::new() };
    let all = [
        (SimEvent::WishOpened { wish: 1, village: 1, kind: String::new() }, Some(Cue::Wish)),
        (closed(WishEnding::Granted), Some(Cue::Granted)),
        (closed(WishEnding::Alone), Some(Cue::Alone)),
        (closed(WishEnding::Unsolved), Some(Cue::Unsolved)),
        (closed(WishEnding::Eased), None),
        (SimEvent::Spoiled { village: 1 }, Some(Cue::Spoiled)),
        (SimEvent::FlipSide { power: "lightning".into(), tile: 0 }, Some(Cue::Fire)),
        (SimEvent::VillageFounded { village: 2, from: 1, tile: 0 }, Some(Cue::Founded)),
        (SimEvent::VillageGone { village: 2 }, Some(Cue::Gone)),
        (SimEvent::InventionMade { invention: "fire".into() }, Some(Cue::Invention)),
        (SimEvent::NoLongerSpoiled { village: 1 }, None),
    ];
    for (event, cue) in all {
        ear.heard();
        ear.player.app.world_mut().write_message(News(event.clone()));
        ear.player.wait(0.03);
        assert_eq!(ear.heard().first().map(|h| h.0), cue, "{event:?}");
    }
}

#[test]
fn a_chime_marks_every_tenth_of_belief() {
    let mut ear = Listener::to(Player::new());
    ear.player.change(|s| s.belief = 49.0);
    ear.heard();
    ear.player.change(|s| s.belief = 50.5);
    assert!(ear.hears(Cue::Belief));
    ear.player.change(|s| s.belief = 52.0);
    assert!(!ear.hears(Cue::Belief), "only once");
    ear.player.change(|s| s.belief = 95.0);
    assert!(!ear.hears(Cue::Belief), "that is another world");
}

#[test]
fn the_menu_turns_off_the_music_and_then_everything() {
    let mut ear = village();
    ear.player.wait(0.2);
    ear.heard();
    assert_eq!((ear.scene.volume, ear.scene.music), (1.0, Scene::MUSIC));
    ear.player.press("Menu");
    ear.player.press("Sound: on");
    ear.player.press("Sound: no music");
    ear.heard();
    assert_eq!(ear.scene, Scene::SILENT);
    assert!(ear.player.sees("Sound: off"));
    ear.player.wait(20.0);
    assert!(ear.heard().is_empty(), "no orders pile up");
    ear.player.press("Sound: off");
    ear.heard();
    assert_eq!((ear.scene.volume, ear.scene.music), (1.0, Scene::MUSIC));
    for choice in SoundChoice::EACH {
        assert_eq!(SoundChoice::from_name(choice.name()), Some(choice));
    }
    assert_eq!(SoundChoice::NoMusic.next(), SoundChoice::Off);
}

#[test]
fn a_creature_tries_out_its_new_voice_in_the_builder() {
    let mut ear = Listener::to(Player::first_time());
    ear.player.wait(0.2);
    std::thread::sleep(std::time::Duration::from_millis(300));
    ear.heard();
    assert!(ear.scene.music > 0.0 && ear.scene.music < Scene::MUSIC);
    let before = ear.voices;
    ear.player.press("Surprise me");
    let mut spoke = false;
    for _ in 0..100 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        spoke |= ear.hears(Cue::Says(Feeling::Happy));
        if spoke {
            break;
        }
    }
    assert!(spoke);
    assert_eq!(ear.voices, before + 1, "the new voice came first");
}

/// From a touch on the glass to the samples that reach the speaker.
#[test]
fn the_village_can_be_heard_until_the_player_leaves() {
    let mut player = Player::new();
    let (speaker, line) = channel();
    player.app.insert_resource(Speaker::new(speaker));
    let mut mixer = Mixer::new(line);
    let mut listen = |player: &mut Player, seconds: f32| {
        let mut out = vec![0.0; 3200];
        let mut loudest = 0.0_f32;
        for _ in 0..(seconds * 30.0) as usize {
            player.wait(0.01);
            mixer.render(&mut out, false);
            loudest = out.iter().fold(0.0, |a, s| a.max(s.abs()));
        }
        loudest
    };
    player.go("Village");
    assert!(listen(&mut player, 5.0) > 0.01);
    player.app.world_mut().write_message(AppLifecycle::WillSuspend);
    assert_eq!(listen(&mut player, 0.5), 0.0, "silent at once");
    assert!(player.get::<Session>().welcome_back);
    player.press("Continue");
    assert!(listen(&mut player, 5.0) > 0.01);
}
