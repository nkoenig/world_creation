//! What each part of the screen says. Nothing here draws, so all of it can be tested without graphics.

use super::{
    Desk, Press,
    pieces::{FAINT, GOLD, GREEN, PINK, Piece, button, strong, text},
};
use crate::{
    Map,
    audio::SoundChoice,
    camera::{Level, Rig},
    lifecycle::Session,
    quality::Quality,
};
use bevy::math::{Rect, Vec2};
use sim::{
    Action, Command as Order, RADIUS, Refusal, Speed, Village, World,
    rules::{Effect, Level as PowerLevel},
    state::{VillageId, WishId},
};

/// A view this close to the middle of a village shows some of its houses.
const AMONG_HOUSES: f32 = 25.0;

/// The village closest to the middle of the screen.
pub fn nearest(map: &Map, rig: &Rig, within: f32) -> Option<VillageId> {
    map.places()
        .iter()
        .map(|p| (p.id, p.center(map).normalize().distance(rig.view.focus) * RADIUS))
        .filter(|p| p.1 < within)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|p| p.0)
}

/// The order that the open power card would give now, if it is allowed.
pub fn order(desk: &Desk, world: &World, rig: &Rig, idea: Option<Action>) -> Option<Order> {
    let super::Card::Power(power) = &desk.card else { return None };
    let tile = match world.rules().powers[power].level {
        PowerLevel::Village => world.state().village(desk.target?)?.tile,
        PowerLevel::Region => world.grid().nearest(rig.view.focus, world.state().land.valley[0]),
    };
    let order = Order::CastPower { power: power.clone(), tile, idea };
    world.check(&order).is_ok().then_some(order)
}

pub fn toughness(village: &Village) -> &'static str {
    match village.grit {
        _ if village.spoiled => "Spoiled",
        g if g <= 45.0 => "Soft",
        g if g <= 65.0 => "Tough",
        _ => "Very tough",
    }
}

fn mood(village: &Village) -> &'static str {
    match village.wellbeing {
        w if w < 35.0 => "Miserable",
        w if w < 55.0 => "Worried",
        w if w < 75.0 => "Content",
        _ => "Happy",
    }
}

fn doing(action: Action) -> &'static str {
    match action {
        Action::Build => "They are fixing homes.",
        Action::Gather => "They are looking for food.",
        Action::Settle => "They sent friends to start a new village.",
        Action::Move => "They moved to this place.",
        Action::Festival => "They are having a festival.",
        Action::Lounge => "They are lying around.",
    }
}

fn idea(action: Action) -> &'static str {
    match action {
        Action::Build => "Fix homes",
        Action::Gather => "Find food",
        Action::Settle => "New village",
        Action::Move => "Move away",
        Action::Festival | Action::Lounge => "Party",
    }
}

pub fn belief(desk: &Desk, world: &World) -> Vec<Piece> {
    let state = world.state();
    let tank = world.rules().balance.belief.tank;
    let mut out = vec![Piece::Meter {
        press: Press::Belief,
        label: format!("Belief {:.0} / {tank:.0}", state.belief.floor()),
        share: state.belief.floor() / tank,
        color: GOLD,
    }];
    if desk.explain > 0.0 {
        out.push(Piece::Panel(vec![
            text(&world.rules().text[world.belief_reason().key()], 15.0),
            text(
                format!(
                    "+{:.0} a minute. Stone age, year {:.0}. {:.0} creatures.",
                    world.belief_per_year() * 2.0,
                    state.year().floor(),
                    state.population()
                ),
                13.0,
            ),
        ]));
    }
    out
}

pub fn time(speed: Speed) -> Vec<Piece> {
    let pause = if speed == Speed::Paused { strong(Press::Pause, "Play") } else { button(Press::Pause, "Pause") };
    vec![pause, button(Press::Speed, if speed == Speed::Double { "2x" } else { "1x" }), button(Press::Menu, "Menu")]
}

pub fn wishes(desk: &Desk, world: &World) -> Vec<Piece> {
    let state = world.state();
    let longest = world.rules().balance.wish.open_years * sim::clock::TICKS_PER_YEAR as f32;
    let open = |id| desk.card == super::Card::Wish(id);
    state
        .wishes
        .iter()
        .filter(|w| !open(w.id))
        .filter_map(|wish| {
            // Steps of 5% keep the bar from being built again all the time.
            let share = (wish.left as f32 / longest * 20.0).ceil() / 20.0;
            Some(Piece::Meter {
                press: Press::Wish(wish.id),
                label: format!("* {}", state.village(wish.village)?.name),
                share,
                color: GOLD,
            })
        })
        .collect()
}

pub fn powers(world: &World, map: &Map, rig: &Rig, screen: Vec2) -> Vec<Piece> {
    let level = rig.level;
    let on_screen = |at: Vec2| Rect::from_corners(Vec2::ZERO, screen).contains(at);
    let in_view = |p: &std::sync::Arc<crate::Place>| rig.project(p.center(map), screen).is_some_and(on_screen);
    let sees_village = match level {
        // Close to the houses, the middle of the village can be off the screen.
        Level::Village => {
            nearest(map, rig, AMONG_HOUSES).is_some()
                || nearest(map, rig, super::AIM_REACH).is_some_and(|id| map.places().iter().any(|p| p.id == id && in_view(p)))
        }
        _ => map.places().iter().any(in_view),
    };
    let find = || strong(Press::Village, "Find a village");
    let wanted = match level {
        Level::Planet => return vec![Piece::Row(vec![button(Press::Region, "Go to the valley")])],
        Level::Region => PowerLevel::Region,
        Level::Village => PowerLevel::Village,
    };
    let mut row = match level {
        Level::Region if sees_village => vec![button(Press::Village, "Closer")],
        Level::Region => vec![find()],
        _ if sees_village => vec![button(Press::Region, "Farther")],
        // Nobody lives here, so there is nobody to use a power on.
        _ => return vec![Piece::Row(vec![button(Press::Region, "Farther"), find()])],
    };
    row.extend(world.rules().powers.iter().filter(|(_, p)| p.level == wanted).map(|(id, power)| {
        let cost = world.cost(power);
        let color = if world.state().belief >= cost { super::pieces::BUTTON } else { FAINT };
        Piece::Button { press: Press::Power(id.clone()), label: format!("{}\n{cost:.0}", power.name), color }
    }));
    vec![Piece::Row(row)]
}

pub fn power(id: &str, desk: &Desk, world: &World, rig: &Rig) -> Vec<Piece> {
    let power = &world.rules().powers[id];
    let suggests = power.effects.contains(&Effect::Suggest);
    let target = desk.target.and_then(|t| world.state().village(t));
    let title = match target {
        Some(v) => format!("{} for {}, {:.0} belief", power.name, v.name, world.cost(power)),
        None => format!("{}, {:.0} belief", power.name, world.cost(power)),
    };
    let mut row = Vec::new();
    // Any idea will do to find out whether the whisper itself is allowed.
    let tile = target.map_or_else(|| world.grid().nearest(rig.view.focus, world.state().land.valley[0]), |v| v.tile);
    let check = world.check(&Order::CastPower { power: id.into(), tile, idea: suggests.then_some(Action::Build) });
    let problem = match check {
        _ if power.level == PowerLevel::Village && target.is_none() => Some("Move a village to the middle of the screen"),
        Ok(()) => None,
        Err(Refusal::NotEnoughBelief) => Some("Not enough belief yet"),
        Err(_) => Some("Move back over the valley"),
    };
    match problem {
        Some(problem) => row.push(text(problem, 15.0)),
        None if suggests => row.extend(Action::CHOICES.map(|a| strong(Press::Idea(a), idea(a)))),
        None => row.push(strong(Press::Cast, format!("Use {}", power.name.to_lowercase()))),
    }
    row.push(button(Press::Close, "Cancel"));
    vec![Piece::Panel(vec![text(title, 18.0), text(format!("+ {}\n- {}", power.good_text, power.risky_text), 14.0), Piece::Row(row)])]
}

pub fn wish(id: WishId, world: &World) -> Vec<Piece> {
    let state = world.state();
    let found = state.wishes.iter().find(|w| w.id == id).and_then(|w| Some((w, state.village(w.village)?)));
    let Some((wish, village)) = found else { return Vec::new() };
    let kind = &world.rules().wishes[&wish.kind];
    let mut row: Vec<Piece> =
        kind.suggests.iter().map(|p| strong(Press::Help(id, p.clone()), world.rules().powers[p].name.clone())).collect();
    row.push(button(Press::LetThem(id), "Let them try"));
    row.push(button(Press::Close, "Later"));
    vec![Piece::Panel(vec![
        text(&village.name, 14.0),
        text(&kind.text, 18.0),
        text(format!("This village is: {}", toughness(village)), 14.0),
        Piece::Row(row),
    ])]
}

pub fn village(id: VillageId, world: &World) -> Vec<Piece> {
    let Some(v) = world.state().village(id) else { return Vec::new() };
    let why = &world.rules().text;
    let reasons =
        if v.why[0] == v.why[1] { why[v.why[0].key()].clone() } else { format!("{} {}", why[v.why[0].key()], why[v.why[1].key()]) };
    let row = |label: String, share: f32, color| {
        Piece::Row(vec![text(label, 14.0), Piece::Bar { share: (share * 20.0).round() / 20.0, color, width: 76.0 }])
    };
    vec![Piece::Panel(vec![
        text(format!("{}, {:.0} creatures", v.name, v.population), 18.0),
        Piece::Row(vec![
            row(format!("Grit: {}", toughness(v)), v.grit / 100.0, PINK),
            row(format!("Mood: {}", mood(v)), v.wellbeing / 100.0, GREEN),
            row("Food:".into(), v.food / world.rules().balance.village.max_food, GOLD),
        ]),
        text(format!("{}\n{reasons}", doing(v.doing)), 14.0),
        Piece::Row(vec![button(Press::Close, "Close")]),
    ])]
}

pub fn menu(desk: &Desk, quality: Quality, sound: SoundChoice) -> Vec<Piece> {
    vec![Piece::Panel(vec![
        text(&desk.readout, 13.0),
        Piece::Row(vec![
            button(Press::Space, "Space"),
            button(Press::Region, "Region"),
            button(Press::Village, "Village"),
            button(Press::Back, "Back"),
        ]),
        Piece::Row(vec![
            button(Press::Quality, format!("Graphics: {}", quality.name())),
            button(Press::Sound, format!("Sound: {}", sound.name())),
            button(Press::Test, "Speed test"),
            button(Press::NewWorld, "New world"),
            button(Press::Close, "Close"),
        ]),
    ])]
}

pub fn welcome(world: &World) -> Vec<Piece> {
    let name = &world.state().villages[0].name;
    vec![Piece::Panel(vec![
        text(format!("This is {name}"), 18.0),
        text(
            "They live their own lives and make their own choices.\nMessages at the top tell you what they are up to.\nA gold star means that they have a wish.",
            15.0,
        ),
        Piece::Row(vec![strong(Press::Close, "Watch them")]),
    ])]
}

pub fn toasts<'a>(messages: impl Iterator<Item = &'a str>, progress: Option<String>) -> Vec<Piece> {
    messages.map(String::from).chain(progress).map(|m| Piece::Panel(vec![text(m, 15.0)])).collect()
}

/// Messages that need an answer before play goes on.
pub fn cover(session: &Session, report: Option<&str>, quality: &str, chip: &str) -> Vec<Piece> {
    let message = if session.welcome_back {
        "Welcome back! The world waited for you.".to_string()
    } else if let Some(report) = report {
        format!("Speed test, {quality} quality\n\n{report}\n{chip}\nTake a screenshot of this card.")
    } else if let Some(problem) = &session.last_problem {
        format!("The game stopped last time. Please send a screenshot.\n\n{problem}")
    } else {
        return Vec::new();
    };
    vec![Piece::Panel(vec![text(message, 16.0), strong(Press::Continue, "Continue")])]
}
