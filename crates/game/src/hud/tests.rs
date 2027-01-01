//! Plays the valley with the buttons on the screen.

use super::{Card, Desk, Press};
use crate::{
    Clock,
    builder::{Builder, Model, Step, Tab},
    camera::{Level, View},
    creatures::CreatureMeshes,
    quality::ScreenSize,
    tests::Player,
    valley::{News, SEED, Valley},
};
use bevy::{prelude::*, ui::UiGlobalTransform};
use sim::{
    Action, Event, Reason, Species, Speed, Wish, WishEnding,
    clock::TICKS_PER_YEAR,
    species::{Body, Head, Legs, Pattern, Tail},
};

/// In front of one kind of view, with a full jar.
fn at(level: Level) -> Player {
    let mut player = Player::new();
    match level {
        Level::Planet => {}
        Level::Region => {
            player.press("Go to the valley");
            assert!(player.sees("They live their own lives"));
            player.press("Watch them");
        }
        Level::Village => player.go("Village"),
    }
    player.wait(2.0);
    player.change(|s| s.belief = 100.0);
    assert_eq!(player.rig().level, level);
    player
}

fn card(player: &Player) -> &Card {
    &player.get::<Desk>().card
}

fn wish(player: &mut Player, kind: &str) {
    player.change(|s| {
        s.belief = 100.0;
        // Troubles that last until the player helps.
        s.villages[0].awe = 20.0;
        s.villages[0].food = 0.1;
        s.wishes = vec![Wish { id: 900, village: s.villages[0].id, kind: kind.into(), left: 100, helped: false }];
    });
}

fn effects(player: &mut Player) -> usize {
    crate::effects::count(player.app.world_mut())
}

#[test]
fn rain_costs_belief_and_brings_clouds_until_it_ends() {
    let mut player = at(Level::Region);
    let before = effects(&mut player);
    player.press("Rain");
    assert!(player.sees("Crops grow and rivers fill"));
    assert!(player.sees("Low ground might flood"), "the risk is always shown");
    assert!(effects(&mut player) > before, "a ring shows where it will rain");
    // The world can be moved while the card is open.
    player.tap(Vec2::new(640.0, 300.0));
    assert_eq!(*card(&player), Card::Power("rain".into()));

    player.press("Use rain");
    player.wait(0.3);
    assert_eq!(*card(&player), Card::None);
    assert!(player.state().belief < 90.0);
    assert_eq!(player.state().land.spells.len(), 2, "wetter and more fertile");
    assert_eq!(effects(&mut player), before + 2, "a cloud and its drops");
    player.wait(0.5);

    player.app.world_mut().resource_mut::<Valley>().fast_forward(3 * TICKS_PER_YEAR);
    player.wait(0.1);
    assert!(player.state().land.spells.is_empty());
    assert_eq!(effects(&mut player), before);
}

#[test]
fn a_dry_spell_brings_a_hot_sun() {
    let mut player = at(Level::Region);
    let before = effects(&mut player);
    player.press("Dry spell");
    player.press("Use dry spell");
    player.wait(0.5);
    assert_eq!(effects(&mut player), before + 1);
}

#[test]
fn a_card_says_why_a_power_can_not_be_used() {
    let mut player = at(Level::Region);
    player.change(|s| s.belief = 0.0);
    player.press("Rain");
    assert!(player.sees("Not enough belief yet"));
    player.press("Cancel");
    assert_eq!(*card(&player), Card::None);

    player.change(|s| s.belief = 100.0);
    player.press("Rain");
    let far = player.rig().view.focus;
    player.rig().view.focus = -far;
    player.wait(0.1);
    assert!(player.sees("Move back over the valley"));
    player.press("Cancel");

    let mut player = at(Level::Village);
    player.press("Lightning");
    let site = player.get::<crate::WorldMap>().0.terrain.site;
    player.rig().view.focus = site.direction(150.0, 0.0);
    player.wait(0.1);
    assert!(player.sees("Move a village to the middle of the screen"));
    // A tap on a button that is gone does nothing.
    assert!(!player.sees("Use lightning"));
}

#[test]
fn village_powers_flash_over_the_village_and_fade() {
    let mut player = at(Level::Village);
    for power in ["Bless a home", "Lightning"] {
        let before = effects(&mut player);
        player.press(power);
        player.press(&format!("Use {}", power.to_lowercase()));
        player.wait(0.2);
        assert_eq!(effects(&mut player), before + 1, "{power}");
        player.change(|s| s.belief = 100.0);
        player.app.world_mut().resource_mut::<Clock>().0.speed = Speed::Paused;
        player.wait(4.0);
        assert_eq!(effects(&mut player), before, "{power}");
    }
    let tile = player.state().villages[0].tile;
    let before = effects(&mut player);
    player.app.world_mut().write_message(News(Event::FlipSide { power: "lightning".into(), tile }));
    player.wait(0.1);
    assert_eq!(effects(&mut player), before + 1, "flames");
    assert!(player.sees("Fire! Some homes are burning."));
}

#[test]
fn powers_work_while_the_world_is_paused() {
    let mut player = at(Level::Village);
    player.press("Pause");
    let tick = player.state().tick;
    player.press("Lightning");
    player.press("Use lightning");
    player.wait(1.0);
    assert_eq!(player.state().tick, tick + 1);
    assert!(player.state().belief < 95.0);
    player.press("1x");
    assert_eq!(player.get::<Clock>().0.speed, Speed::Double);
    player.press("2x");
    assert_eq!(player.get::<Clock>().0.speed, Speed::Normal);
}

#[test]
fn a_whisper_offers_ideas_and_the_village_answers() {
    let mut player = at(Level::Village);
    let village = player.state().villages[0].id;
    let mut answers = Vec::new();
    for _ in 0..3 {
        player.press("Whisper");
        for idea in ["Fix homes", "Find food", "New village", "Move away", "Party"] {
            assert!(player.sees(idea));
        }
        player.press("Fix homes");
        player.wait(0.5);
        assert!(player.state().belief < 100.0);
        // They may think about it for a while. These are the three ways it can go.
        for reasons in [[Reason::Whisper, Reason::Bold], [Reason::Contrary, Reason::Bold], [Reason::NeedFood, Reason::Bold]] {
            player.app.world_mut().resource_mut::<Desk>().whispered = Some(village);
            player.app.world_mut().write_message(News(Event::Decided { village, action: Action::Build, reasons }));
            player.wait(0.1);
        }
        answers.extend(player.texts());
        player.change(|s| s.belief = 100.0);
        player.wait(6.0);
    }
    for answer in ["They heard your whisper.", "They heard your whisper and did the opposite!", "heard you, but did something else."] {
        assert!(answers.iter().any(|a| a.contains(answer)), "{answer}");
    }
}

#[test]
fn a_wish_can_wait_be_refused_or_be_granted() {
    let mut player = at(Level::Region);
    wish(&mut player, "fields_empty");
    let name = player.state().villages[0].name.clone();
    let star = format!("* {name}");
    player.press(&star);
    player.wait(1.0);
    assert!(player.sees("Our fields are empty"));
    assert_eq!(player.state().reading, Some(900));
    let left = player.state().wishes[0].left;
    player.wait(3.0);
    assert_eq!(player.state().wishes[0].left, left, "it waits while the player reads");
    player.press("Later");
    player.wait(0.5);
    assert_eq!(player.state().reading, None);

    player.press(&star);
    player.press("Let them try");
    player.wait(0.5);
    assert!(player.state().wishes.is_empty());
    assert_eq!(*card(&player), Card::None);

    wish(&mut player, "fields_empty");
    player.press(&star);
    player.press("Rain");
    player.wait(1.5);
    player.press("Use rain");
    player.wait(0.3);
    assert!(!player.state().land.spells.is_empty());
    assert!(player.state().wishes.first().is_none_or(|w| w.helped));
}

#[test]
fn a_card_closes_when_its_wish_or_village_is_gone() {
    let mut player = at(Level::Village);
    wish(&mut player, "want_sign");
    let name = format!("* {}", player.state().villages[0].name);
    player.press(&name);
    player.press("Lightning");
    assert_eq!(*card(&player), Card::Power("lightning".into()));
    player.press("Cancel");
    player.press(&name);
    player.change(|s| s.wishes.clear());
    assert_eq!(*card(&player), Card::None);
    player.app.world_mut().resource_mut::<Desk>().card = Card::Village(12345);
    player.wait(0.1);
    assert_eq!(*card(&player), Card::None);
}

#[test]
fn tapping_a_village_or_its_star_opens_a_card() {
    let mut player = at(Level::Region);
    player.app.world_mut().resource_mut::<Clock>().0.speed = Speed::Paused;
    let place = player.get::<crate::WorldMap>().0.places()[0].clone();
    let center = place.center(&player.get::<crate::WorldMap>().0);
    let screen = player.get::<ScreenSize>().0;
    let spot = player.rig().project(center, screen).unwrap();
    player.tap(spot);
    assert_eq!(*card(&player), Card::Village(place.id));
    assert!(player.sees("Grit: "));
    assert!(player.sees("Mood: "));
    // Each decision comes with its reasons (WILL-3).
    let reasons = player.state().villages[0].why;
    let why = player.get::<Valley>().world().rules().text[reasons[0].key()].clone();
    assert!(player.sees(&why));
    player.press("Close");
    player.wait(1.0);

    wish(&mut player, "want_sign");
    player.tap(spot);
    player.wait(0.5);
    assert_eq!(*card(&player), Card::Wish(900));
    player.press("Later");
    player.wait(1.0);
    player.tap(Vec2::new(200.0, 600.0));
    assert_eq!(*card(&player), Card::None);
}

#[test]
fn village_cards_describe_every_state() {
    let mut player = at(Level::Region);
    let id = player.state().villages[0].id;
    player.press("Pause");
    player.app.world_mut().resource_mut::<Desk>().card = Card::Village(id);
    let mut show = |change: &dyn Fn(&mut sim::Village), words: &str| {
        player.change(|s| change(&mut s.villages[0]));
        assert!(player.sees(words), "{words}: {:?}", player.texts());
    };
    show(&|v| v.grit = 20.0, "Grit: Soft");
    show(&|v| v.grit = 60.0, "Grit: Tough");
    show(&|v| v.grit = 90.0, "Grit: Very tough");
    show(&|v| v.wellbeing = 10.0, "Mood: Miserable");
    show(&|v| v.wellbeing = 50.0, "Mood: Worried");
    show(&|v| v.wellbeing = 60.0, "Mood: Content");
    show(&|v| v.wellbeing = 90.0, "Mood: Happy");
    for (action, words) in [
        (Action::Build, "fixing homes"),
        (Action::Gather, "looking for food"),
        (Action::Settle, "start a new village"),
        (Action::Move, "moved to this place"),
        (Action::Festival, "having a festival"),
        (Action::Lounge, "lying around"),
    ] {
        show(&|v| v.doing = action, words);
    }
    show(&|v| v.why = [Reason::Mood; 2], "They just felt like it.");
    show(&|v| v.spoiled = true, "Grit: Spoiled");
}

#[test]
fn the_belief_jar_explains_itself() {
    let mut player = at(Level::Region);
    let jar = player.texts().into_iter().find(|t| t.starts_with("Belief")).unwrap();
    player.press(&jar);
    assert!(player.sees("a minute. Stone age"));
    player.wait(8.0);
    assert!(!player.sees("a minute. Stone age"));
    let jar = player.texts().into_iter().find(|t| t.starts_with("Belief")).unwrap();
    player.press(&jar);
    player.press(&jar);
    assert!(!player.sees("a minute. Stone age"));
}

#[test]
fn a_first_time_player_makes_a_creature_and_it_comes_to_life() {
    let mut player = Player::first_time();
    assert!(player.sees("Build your creature"));
    assert!(!player.sees("Belief") && !player.sees("Menu"), "the builder has the screen to itself");
    player.wait(3.0);
    assert!(!player.sees("Back"), "there is no world to go back to");
    assert_eq!(player.state().tick, 0, "the world waits");

    player.press("Four legs");
    for (tab, choice) in [("Head", "Beak"), ("Legs", "Stilts"), ("Tail", "Fluffy"), ("Pattern", "Stripes")] {
        player.press(tab);
        player.press(choice);
    }
    player.press("Skin");
    player.press_what(&Press::Build(Step::Paint(0xb58cff)));
    player.press("Extras");
    player.press_what(&Press::Build(Step::Paint(0x2f7d3c)));
    player.press("Bring it to life");
    let made = Species {
        body: Body::FourLegs,
        head: Head::Beak,
        legs: Legs::Stilts,
        tail: Tail::Plume,
        pattern: Pattern::Stripes,
        skin: 0xb58cff,
        accent: 0x2f7d3c,
        ..Species::STARTER
    };
    player.wait(3.0);
    assert_eq!(player.state().species, made);
    assert_eq!(player.get::<CreatureMeshes>().species, made, "everyone in the village looks like it");
    assert_eq!(player.rig().level, Level::Village);
    assert!(player.sees("They live their own lives"));
    assert!(player.state().tick > 0);
    assert_eq!(model(&mut player).2, Visibility::Hidden);
    player.press("Watch them");
    assert!(player.sees("Menu"));
}

#[test]
fn the_old_world_is_safe_until_a_second_yes() {
    let mut player = at(Level::Region);
    player.app.world_mut().resource_mut::<Valley>().fast_forward(5 * TICKS_PER_YEAR);
    player.press("1x");
    let (view, species) = (player.rig().view, player.state().species);
    let build = |player: &mut Player| {
        player.press("Menu");
        player.press("New world");
        player.wait(2.0);
        player.press("Slider");
        player.state().tick
    };
    let tick = build(&mut player);
    player.press("Back");
    assert_eq!(player.get::<Clock>().0.speed, Speed::Double);
    player.wait(2.0);
    assert!(player.rig().view.focus.distance(view.focus) < 1e-3);
    assert!(player.state().tick > tick);

    let tick = build(&mut player);
    player.press("Bring it to life");
    assert!(player.sees("Your old world will be gone for good."));
    player.press("Not yet");
    assert!(player.sees("Surprise me"));
    player.press("Bring it to life");
    player.press("Keep my old world");
    player.wait(2.0);
    assert!(player.state().tick > tick);
    assert_eq!(player.state().species, species);

    build(&mut player);
    player.press("Bring it to life");
    player.press("Start a new world");
    player.wait(0.5);
    assert!(player.state().tick < TICKS_PER_YEAR);
    assert_eq!((player.state().seed, player.state().species.body), (SEED, Body::Slider));
    assert_eq!(player.get::<Clock>().0.speed, Speed::Normal);
    player.press("Watch them");
    // The menu button also closes the menu.
    player.press("Menu");
    player.press("Menu");
    assert_eq!(*card(&player), Card::None);
}

/// Angle, size and visibility of the creature in the builder.
fn model(player: &mut Player) -> (f32, f32, Visibility) {
    let world = player.app.world_mut();
    let (model, visibility) = world.query::<(&Model, &Visibility)>().single(world).unwrap();
    (model.angle, model.size, *visibility)
}

#[test]
fn a_finger_turns_the_creature_and_not_the_world() {
    let mut player = Player::first_time();
    player.wait(1.0);
    let (angle, size, visibility) = model(&mut player);
    assert!(size > 2.0 && visibility == Visibility::Inherited);
    let view = player.rig().view;
    player.swipe(Vec2::new(200.0, 400.0), Vec2::new(400.0, 400.0));
    player.wait(0.5);
    assert!(model(&mut player).0 > angle + 1.5);
    assert_eq!(player.rig().view, view);
    // Another tab turns it back. The tail is best seen from behind.
    player.press("Head");
    player.wait(1.5);
    assert!((model(&mut player).0 - angle).abs() < 0.4);
    player.press("Tail");
    player.wait(1.5);
    assert!(model(&mut player).0 > angle + 2.0);
}

#[test]
fn the_builder_says_when_a_choice_would_change_nothing() {
    let mut player = Player::first_time();
    player.press("Slider");
    player.press("Legs");
    assert!(player.sees("Sliders have no legs."));
    assert!(!player.sees("Hooves"));
    player.press("Head");
    player.press("Beak");
    player.press("Tummy");
    player.press_what(&Press::Build(Step::Paint(0xffffff)));
    player.press("Pattern");
    player.press("Spots");
    player.press("Tummy");
    assert!(player.sees("This one has no tummy color."));
}

#[test]
fn surprise_me_makes_another_creature_every_time() {
    let mut player = Player::first_time();
    let now = |player: &Player| player.get::<Builder>().draft.as_ref().unwrap().species;
    for _ in 0..5 {
        let before = now(&player);
        player.press("Surprise me");
        player.wait(0.2);
        assert_ne!(now(&player), before);
    }
}

#[test]
fn the_builder_fits_on_a_phone() {
    let mut player = Player::first_time();
    let size = Vec2::new(914.0, 411.0);
    player.resize(size);
    player.app.world_mut().resource_mut::<Desk>().say("The saved world could not be read, so here is a new one.".into());
    player.wait(0.1);
    assert!(player.sees("could not be read"), "bad news is not missed");
    for tab in Tab::ALL {
        player.press_what(&Press::Build(Step::Tab(tab)));
        let world = player.app.world_mut();
        let buttons: Vec<Rect> =
            world.query_filtered::<(&ComputedNode, &UiGlobalTransform), With<Press>>().iter(world).map(|b| super::area(b.0, b.1)).collect();
        assert!(buttons.len() >= 13, "{tab:?}");
        for (k, a) in buttons.iter().enumerate() {
            assert!(a.width() >= 47.9 && a.height() >= 47.9, "{a:?}");
            assert!(a.min.cmpge(Vec2::ZERO).all() && a.max.cmple(size).all(), "{tab:?}: {a:?} is off the screen");
            assert!(buttons[k + 1..].iter().all(|b| a.intersect(*b).is_empty()), "{tab:?}: {a:?} is under another button");
        }
    }
}

#[test]
fn closer_and_farther_move_between_valley_and_village() {
    let mut player = at(Level::Region);
    player.press("Closer");
    player.wait(2.0);
    assert_eq!(player.rig().level, Level::Village);
    player.press("Farther");
    player.wait(2.0);
    assert_eq!(player.rig().level, Level::Region);
}

/// In the first playtests the oldest village moved away, and its old place looked like an empty valley.
#[test]
fn a_loaded_world_shows_its_village_even_if_it_moved() {
    let mut valley = Valley::new(SEED);
    valley.fast_forward(5 * TICKS_PER_YEAR);
    // Dry land, far enough to be out of view from the old place.
    let land = &valley.world().state().land;
    let to = *land.valley.iter().rfind(|&&t| land.is_dry_land(t) && land.height[t as usize] < 16.0).unwrap();
    valley.change(|s| {
        s.villages.truncate(1);
        s.villages[0].tile = to;
    });
    let loaded = Valley::from_bytes(&valley.world().to_bytes()).unwrap();
    let mut player = Player::with(loaded);
    player.press("Go to the valley");
    player.wait(2.0);
    assert!(player.sees("Closer"), "the village is in view");
    let name = player.state().villages[0].name.clone();
    assert!(player.sees(&format!("{name}\n")));
    player.press("Closer");
    player.wait(2.0);
    assert!(player.creatures_shown() > 10);

    // Where the valley began, nobody is left.
    let site = player.get::<crate::WorldMap>().0.terrain.site;
    for (view, level) in [(View::region(&site), Level::Region), (View::village(&site), Level::Village)] {
        player.rig().view = view;
        player.wait(0.1);
        assert_eq!(player.rig().level, level);
        assert_eq!(player.creatures_shown(), 0);
        player.press("Find a village");
        player.wait(2.0);
        assert!(player.creatures_shown() > 10);
    }
}

#[test]
fn news_is_told_in_words() {
    let mut player = at(Level::Region);
    let village = player.state().villages[0].id;
    let name = player.state().villages[0].name.clone();
    let news = [
        (Event::WishOpened { wish: 1, village, kind: "want_sign".into() }, format!("{name} made a wish. Tap the star!")),
        (
            Event::WishClosed { wish: 1, village, kind: "want_sign".into(), ending: WishEnding::Alone, text: "They sang!".into() },
            format!("{name}: They sang!"),
        ),
        (Event::Spoiled { village }, format!("{name} is spoiled!")),
        (Event::NoLongerSpoiled { village }, format!("{name} got up")),
        (Event::VillageFounded { village, from: village, tile: 1 }, format!("Some friends left home and started a new village, {name}!")),
        (Event::VillageMoved { village, from: 1, to: 2 }, format!("Everyone in {name} moved away")),
        (Event::VillageGone { village: 777 }, "Too few were left in They, so it is empty now.".into()),
        (Event::StartedAgain { village }, format!("Only a few are left in {name}")),
        (Event::InventionMade { invention: "stone_tools".into() }, "They discovered stone tools!".into()),
        (
            Event::GritChanged { village, amount: 5.0, reason: Reason::GritSurvived },
            format!("{name}: They got through hard times and are tougher now."),
        ),
        (Event::FlipSide { power: "rain".into(), tile: 1 }, "Low ground is flooding.".into()),
    ];
    for (event, words) in news {
        player.app.world_mut().write_message(News(event));
        player.wait(0.1);
        assert!(player.sees(&words), "{words}: {:?}", player.texts());
        assert!(player.get::<Desk>().toasts.len() <= super::MOST_TOASTS);
    }
    // Things that happen all the time are not news.
    let before = player.get::<Desk>().toasts.len();
    player.app.world_mut().write_message(News(Event::GritChanged { village, amount: -1.0, reason: Reason::GritGift }));
    player.app.world_mut().write_message(News(Event::Decided { village, action: Action::Build, reasons: [Reason::Bold; 2] }));
    player.wait(0.1);
    assert_eq!(player.get::<Desk>().toasts.len(), before);
}

#[test]
fn a_visitor_hears_only_big_news_of_other_villages() {
    let mut player = at(Level::Village);
    let here = player.state().villages[0].id;
    let survived = |village| News(Event::GritChanged { village, amount: 5.0, reason: Reason::GritSurvived });
    player.app.world_mut().write_message(survived(777));
    player.wait(0.1);
    assert!(!player.sees("They got through hard times"));
    player.app.world_mut().write_message(survived(here));
    player.app.world_mut().write_message(News(Event::VillageGone { village: 777 }));
    player.wait(0.1);
    assert!(player.sees("They got through hard times"));
    assert!(player.sees("it is empty now"));
}

#[test]
fn every_button_is_big_enough_for_a_finger() {
    let mut player = at(Level::Village);
    for level in ["Village", "Region", "Space"] {
        player.go(level);
        player.wait(2.0);
        player.press("Menu");
        let world = player.app.world_mut();
        let mut buttons = world.query_filtered::<&ComputedNode, With<Press>>();
        for node in buttons.iter(world) {
            let size = node.size() * node.inverse_scale_factor();
            assert!(size.x >= 48.0 && size.y >= 48.0, "{size}");
        }
        player.press("Close");
    }
}

#[test]
fn the_camera_goes_along_when_a_village_moves() {
    let mut player = at(Level::Village);
    let (village, from) = (player.state().villages[0].id, player.state().villages[0].tile);
    let to = player.state().land.valley[12];
    let there = player.get::<crate::WorldMap>().0.tile_ground(to).normalize();
    assert!(player.rig().view.focus.distance(there) > 0.02);
    player.app.world_mut().write_message(News(Event::VillageMoved { village, from, to }));
    player.wait(2.0);
    assert!(player.rig().view.focus.distance(there) < 1e-3);
}

#[test]
fn villages_come_grow_wear_out_and_go() {
    let mut player = at(Level::Region);
    let places = |player: &Player| player.get::<crate::WorldMap>().0.places();
    assert_eq!(places(&player).len(), 1);
    let houses = places(&player)[0].layout.huts.len();
    player.change(|s| {
        s.villages[0].population = 45.0;
        s.villages[0].shelter = 5.0;
        s.inventions.push("fire".into());
        let mut second = s.villages[0].clone();
        second.id = 500;
        second.name = "Second".into();
        second.tile = s.land.valley[12];
        s.villages.push(second);
    });
    player.wait(5.0);
    let now = places(&player);
    assert_eq!(now.len(), 2);
    assert!(now[0].layout.huts.len() > houses && now[0].worn && now[0].fire);
    assert!(player.sees("Second\n"), "names float over the valley");
    player.settle();
    // High water covers low ground.
    player.change(|s| {
        let tile = s.villages[0].tile as usize;
        s.land.flood[tile] = 60.0;
    });
    player.wait(0.1);

    player.change(|s| s.villages.truncate(1));
    assert_eq!(places(&player).len(), 1);
    player.settle();
}
