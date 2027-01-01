//! The buttons of the creature builder.

use super::{
    Press,
    pieces::{BUTTON, FAINT, PICKED, Piece, button, strong, text},
};
use crate::builder::{Draft, PAINTS, Step, Tab};
use sim::species::{Body, Head, Legs, Pattern, Tail};

fn tab_name(tab: Tab) -> &'static str {
    match tab {
        Tab::Body => "Body",
        Tab::Head => "Head",
        Tab::Legs => "Legs",
        Tab::Tail => "Tail",
        Tab::Pattern => "Pattern",
        Tab::Skin => "Skin",
        Tab::Belly => "Tummy",
        Tab::Accent => "Extras",
    }
}

fn body_name(body: Body) -> &'static str {
    match body {
        Body::TwoLegs => "Two legs",
        Body::FourLegs => "Four legs",
        Body::Slider => "Slider",
    }
}

fn head_name(head: Head) -> &'static str {
    match head {
        Head::LongEars => "Long ears",
        Head::Snout => "Snout",
        Head::Horns => "Horns",
        Head::Beak => "Beak",
    }
}

fn legs_name(legs: Legs) -> &'static str {
    match legs {
        Legs::Paws => "Paws",
        Legs::Hooves => "Hooves",
        Legs::Webbed => "Webbed",
        Legs::Stilts => "Stilts",
    }
}

fn tail_name(tail: Tail) -> &'static str {
    match tail {
        Tail::Beads => "Beads",
        Tail::Plume => "Fluffy",
        Tail::Stub => "Stub",
        Tail::Spikes => "Spikes",
    }
}

fn pattern_name(pattern: Pattern) -> &'static str {
    match pattern {
        Pattern::Belly => "Tummy patch",
        Pattern::Plain => "Plain",
        Pattern::Stripes => "Stripes",
        Pattern::Spots => "Spots",
        Pattern::Socks => "Socks",
    }
}

/// Why nothing in this tab would change the creature.
fn no_use(draft: &Draft) -> Option<&'static str> {
    let species = &draft.species;
    match draft.tab {
        Tab::Legs if species.body == Body::Slider => Some("Sliders have no legs. They glide on their tummy!"),
        Tab::Belly if species.head == Head::Beak && species.pattern != Pattern::Belly => {
            Some("This one has no tummy color. Choose the tummy patch in Pattern first.")
        }
        _ => None,
    }
}

fn choices<T: Copy + PartialEq>(all: &[T], now: T, name: fn(T) -> &'static str, step: fn(T) -> Step) -> Vec<Piece> {
    all.iter().map(|&one| picked(one == now, step(one), name(one))).collect()
}

fn picked(chosen: bool, step: Step, label: &str) -> Piece {
    Piece::Button { press: Press::Build(step), label: label.into(), color: if chosen { PICKED } else { BUTTON } }
}

fn paints(now: u32) -> Vec<Piece> {
    PAINTS.iter().map(|&color| Piece::Swatch { press: Press::Build(Step::Paint(color)), color, chosen: color == now }).collect()
}

/// `news` is something the player should know first, such as a damaged save.
pub fn builder(draft: &Draft, news: Option<&str>) -> Vec<Piece> {
    if draft.asking {
        return vec![Piece::Panel(vec![
            text("Start a new world with this creature?\nYour old world will be gone for good.", 18.0),
            Piece::Row(vec![
                strong(Press::Build(Step::Sure), "Start a new world"),
                button(Press::Build(Step::NotYet), "Not yet"),
                button(Press::Build(Step::Leave), "Keep my old world"),
            ]),
        ])];
    }
    let species = &draft.species;
    let tabs = Tab::ALL.map(|tab| picked(tab == draft.tab, Step::Tab(tab), tab_name(tab)));
    let choices = match draft.tab {
        _ if no_use(draft).is_some() => Vec::new(),
        Tab::Body => choices(Body::ALL, species.body, body_name, Step::Body),
        Tab::Head => choices(Head::ALL, species.head, head_name, Step::Head),
        Tab::Legs => choices(Legs::ALL, species.legs, legs_name, Step::Legs),
        Tab::Tail => choices(Tail::ALL, species.tail, tail_name, Step::Tail),
        Tab::Pattern => choices(Pattern::ALL, species.pattern, pattern_name, Step::Pattern),
        Tab::Skin => paints(species.skin),
        Tab::Belly => paints(species.belly),
        Tab::Accent => paints(species.accent),
    };
    let mut actions = vec![button(Press::Build(Step::Surprise), "Surprise me"), strong(Press::Build(Step::Done), "Bring it to life")];
    if draft.can_leave() {
        actions.insert(0, Piece::Button { press: Press::Build(Step::Leave), label: "Back".into(), color: FAINT });
    }
    let choices = no_use(draft).map_or(Piece::Row(choices), |why| text(why, 15.0));
    vec![
        Piece::Panel(vec![text(news.unwrap_or("Build your creature"), 18.0), Piece::Row(tabs.to_vec()), choices]),
        Piece::Panel(vec![Piece::Row(actions)]),
    ]
}
