//! The interface: belief, time, wishes, powers and cards (TDD-05).
//!
//! Each part of the screen is described as a small tree of texts and buttons. A part is built again
//! only when its description changes.

mod build;
mod cards;
mod pieces;
#[cfg(test)]
mod tests;

use crate::{
    Clock, WorldMap,
    audio::SoundChoice,
    builder::{Builder, Outcome, Step},
    camera::{ButtonAreas, Level, Rig, Tap, View},
    effects::{Aim, reach},
    lifecycle::Session,
    planet::Chunks,
    quality::{Quality, ScreenSize, WorldImage},
    saving::{Saver, dice},
    speed_test::{Frames, SpeedTest},
    valley::{News, Valley, ValleySet},
};
use bevy::{prelude::*, render::renderer::RenderAdapterInfo, ui::UiGlobalTransform};
pub use cards::nearest;
use pieces::{Piece, spawn};
use sim::{
    Action, Command as Order, Event as SimEvent, Reason, Speed, WishEnding,
    rules::Level as PowerLevel,
    state::{VillageId, WishId},
};
use std::collections::BTreeMap;

const TOAST_SECONDS: f32 = 5.5;
const MOST_TOASTS: usize = 3;
/// A world is new for this many ticks, which is one year.
const NEW_WORLD: u64 = sim::clock::TICKS_PER_YEAR;
/// The camera goes along when a village this close to the middle of the screen moves away.
const WATCHING: f32 = 60.0;
/// A tap this close to a village or its star means the village.
const TAP_REACH: f32 = 46.0;
/// Village powers go to the nearest village within this distance of the middle of the screen.
const AIM_REACH: f32 = 60.0;

/// What a button does.
#[derive(Component, Clone, PartialEq, Debug)]
pub enum Press {
    Power(String),
    Cast,
    Idea(Action),
    Wish(WishId),
    LetThem(WishId),
    Help(WishId, String),
    Close,
    Belief,
    Pause,
    Speed,
    Menu,
    Space,
    Region,
    Village,
    Back,
    Quality,
    Sound,
    Test,
    /// Opens the creature builder.
    NewWorld,
    Build(Step),
    Continue,
}

/// A button was pressed.
#[derive(Message)]
pub struct Pressed;

#[derive(Clone, PartialEq, Debug, Default)]
pub enum Card {
    #[default]
    None,
    Power(String),
    Wish(WishId),
    Village(VillageId),
    Menu,
    /// Shown once in a new world.
    Welcome,
}

/// What the interface remembers.
#[derive(Resource, Default)]
pub struct Desk {
    pub card: Card,
    /// Seconds left to show why belief rises or falls.
    explain: f32,
    toasts: Vec<(String, f32)>,
    names: BTreeMap<VillageId, String>,
    /// The village that a power would go to now.
    target: Option<VillageId>,
    whispered: Option<VillageId>,
    readout: String,
    welcomed: bool,
}

impl Desk {
    fn say(&mut self, text: String) {
        if self.toasts.iter().any(|t| t.0 == text) {
            return;
        }
        if self.toasts.len() >= MOST_TOASTS {
            self.toasts.remove(0);
        }
        self.toasts.push((text, TOAST_SECONDS));
    }
}

/// The parts of the screen.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
enum Part {
    Belief,
    Time,
    Wishes,
    Bottom,
    Toasts,
    Builder,
    Cover,
}

/// What a part shows now.
#[derive(Component, Default)]
struct Shown(Vec<Piece>);

/// Touches here never reach the world.
#[derive(Component)]
pub struct Solid;

#[derive(Component)]
struct NameTag(usize);

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Desk>()
            .init_resource::<SpeedTest>()
            .init_resource::<Builder>()
            .init_resource::<SoundChoice>()
            .add_message::<Pressed>()
            .add_systems(Startup, setup)
            .add_systems(PreUpdate, (note_button_areas, listen.after(ValleySet)))
            .add_systems(Update, (press, go_along, take_aim, readout, refresh, name_tags).chain().after(crate::camera::CameraSet));
    }
}

fn setup(mut commands: Commands, picture: Res<WorldImage>) {
    commands.spawn((Camera2d, Msaa::Off));
    // The finished picture of the world fills the screen, behind everything else.
    commands.spawn((
        ImageNode::new(picture.0.clone()),
        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
        GlobalZIndex(-10),
    ));
    for k in 0..4 {
        commands.spawn((
            NameTag(k),
            Text::default(),
            TextFont { font_size: FontSize::Px(15.0), ..default() },
            TextColor(Color::WHITE),
            TextShadow { offset: Vec2::splat(1.0), color: Color::BLACK },
            TextLayout::justify(Justify::Center),
            Node { position_type: PositionType::Absolute, width: px(200), ..default() },
            Visibility::Hidden,
            GlobalZIndex(-5),
        ));
    }
    let place = |part: Part, node: Node| (part, Shown::default(), Node { position_type: PositionType::Absolute, ..node });
    let column = Node { flex_direction: FlexDirection::Column, row_gap: px(8), ..default() };
    commands.spawn(place(Part::Belief, Node { top: px(12), left: px(56), align_items: AlignItems::FlexStart, ..column.clone() }));
    commands.spawn(place(Part::Time, Node { top: px(12), right: px(24), column_gap: px(8), ..default() }));
    commands.spawn(place(Part::Wishes, Node { top: px(76), right: px(24), align_items: AlignItems::FlexEnd, ..column.clone() }));
    let middle = Node { width: percent(100), align_items: AlignItems::Center, ..column.clone() };
    commands.spawn(place(Part::Toasts, Node { top: px(68), row_gap: px(6), ..middle.clone() }));
    commands.spawn(place(Part::Bottom, Node { bottom: px(16), ..middle.clone() }));
    commands.spawn(place(
        Part::Builder,
        Node {
            top: px(12),
            bottom: px(12),
            right: px(24),
            width: px(488),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            ..column
        },
    ));
    commands
        .spawn((place(Part::Cover, Node { height: percent(100), justify_content: JustifyContent::Center, ..middle }), GlobalZIndex(10)));
}

type Buttons<'w, 's> = Query<'w, 's, (&'static Press, &'static ComputedNode, &'static UiGlobalTransform)>;
type Solids<'w, 's> = Query<'w, 's, (&'static ComputedNode, &'static UiGlobalTransform), With<Solid>>;

/// Tells the camera which touches belong to the interface.
fn note_button_areas(mut areas: ResMut<ButtonAreas>, solids: Solids, builder: Res<Builder>, screen: Res<ScreenSize>) {
    areas.0.clear();
    if builder.draft.is_some() {
        // A finger turns the creature instead of moving the world.
        areas.0.push(Rect::from_corners(Vec2::ZERO, screen.0));
    }
    areas.0.extend(solids.iter().map(|(node, place)| area(node, place)));
}

fn area(node: &ComputedNode, place: &UiGlobalTransform) -> Rect {
    let scale = node.inverse_scale_factor();
    Rect::from_center_size(place.translation * scale, node.size() * scale)
}

pub(crate) fn press(
    mut taps: MessageReader<Tap>,
    (buttons, solids): (Buttons, Solids),
    map: Res<WorldMap>,
    screen: Res<ScreenSize>,
    (mut desk, mut builder): (ResMut<Desk>, ResMut<Builder>),
    mut valley: ResMut<Valley>,
    mut rig: ResMut<Rig>,
    mut clock: ResMut<Clock>,
    (mut quality, mut sound): (ResMut<Quality>, ResMut<SoundChoice>),
    mut test: ResMut<SpeedTest>,
    mut session: ResMut<Session>,
    mut pressed: MessageWriter<Pressed>,
) {
    for tap in taps.read() {
        let hit = buttons.iter().find(|b| area(b.1, b.2).contains(tap.position)).map(|b| b.0.clone());
        let Some(action) = hit else {
            if builder.draft.is_none()
                && !solids.iter().any(|s| area(s.0, s.1).contains(tap.position))
                && !matches!(desk.card, Card::Power(_))
            {
                desk.card = touch_world(tap.position, &map, &screen, &rig, &valley);
            }
            continue;
        };
        pressed.write(Pressed);
        test.stop();
        let site = &map.0.terrain.site;
        let state = valley.world().state();
        let look_at = |village: VillageId, rig: &mut Rig, near: bool| {
            if let Some(place) = map.0.places().iter().find(|p| p.id == village) {
                let site = sim::Site::new(place.center(&map.0).normalize());
                rig.fly(if near {
                    View { focus: site.up, ..View::village(&site) }
                } else {
                    View { focus: site.up, ..View::region(&site) }
                });
            }
        };
        match action {
            Press::Power(id) => desk.card = Card::Power(id),
            Press::Cast | Press::Idea(_) => {
                let idea = if let Press::Idea(idea) = action { Some(idea) } else { None };
                if let Some(order) = cards::order(&desk, valley.world(), &rig, idea) {
                    desk.whispered = idea.and(desk.target);
                    valley.order(order);
                    desk.card = Card::None;
                }
            }
            Press::Wish(id) => {
                if let Some(wish) = state.wishes.iter().find(|w| w.id == id) {
                    let near = rig.view.distance < 100.0;
                    look_at(wish.village, &mut rig, near);
                    desk.card = Card::Wish(id);
                }
            }
            Press::LetThem(wish) => {
                valley.order(Order::DismissWish { wish });
                desk.card = Card::None;
            }
            Press::Help(id, power) => {
                if let Some(wish) = state.wishes.iter().find(|w| w.id == id) {
                    look_at(wish.village, &mut rig, valley.world().rules().powers[&power].level == PowerLevel::Village);
                    desk.card = Card::Power(power);
                }
            }
            Press::Close => desk.card = Card::None,
            Press::Belief => desk.explain = if desk.explain > 0.0 { 0.0 } else { 7.0 },
            Press::Menu => desk.card = if desk.card == Card::Menu { Card::None } else { Card::Menu },
            Press::Space => rig.fly(View::space(site)),
            // Back up from where the player is, or come down from space.
            Press::Region if rig.level == Level::Village => {
                let view = rig.view;
                rig.fly(View { distance: View::region(site).distance, ..view });
            }
            Press::Region => {
                // The oldest village can have moved away from where the valley began.
                match map.0.places().first().filter(|p| !p.layout.first) {
                    Some(oldest) => look_at(oldest.id, &mut rig, false),
                    None => rig.fly(View::region(site)),
                }
                if state.tick < NEW_WORLD && !desk.welcomed {
                    desk.welcomed = true;
                    desk.card = Card::Welcome;
                }
            }
            Press::Village => match cards::nearest(&map.0, &rig, f32::MAX) {
                Some(village) => look_at(village, &mut rig, true),
                None => rig.fly(View::village(site)),
            },
            Press::Back => rig.go_back(),
            Press::Pause => clock.0.speed = if clock.0.speed == Speed::Paused { Speed::Normal } else { Speed::Paused },
            Press::Speed => clock.0.speed = if clock.0.speed == Speed::Double { Speed::Normal } else { Speed::Double },
            Press::Quality => *quality = quality.next(),
            Press::Sound => *sound = sound.next(),
            Press::Test => {
                desk.card = Card::None;
                clock.0.speed = Speed::Normal;
                test.start();
            }
            Press::NewWorld => {
                *desk = Desk { names: std::mem::take(&mut desk.names), welcomed: desk.welcomed, ..default() };
                builder.open(&mut rig, &map, clock.0.speed);
            }
            Press::Build(step) => match builder.step(step) {
                Outcome::Stay => {}
                Outcome::NewWorld(species) => {
                    *valley = Valley::with_species(dice(), species);
                    *desk = Desk { card: Card::Welcome, welcomed: true, ..default() };
                    clock.0.speed = Speed::Normal;
                    rig.fly_in(View::village(site), 2.5);
                }
                Outcome::BackTo(view, speed) => {
                    clock.0.speed = speed;
                    rig.fly_in(view, 1.5);
                }
            },
            Press::Continue => {
                if session.welcome_back {
                    session.welcome_back = false;
                    clock.0.speed = Speed::Normal;
                } else if test.report.take().is_none() {
                    session.last_problem = None;
                }
            }
        }
    }
    // The wish that is being read waits (TDD-04 section 2).
    let reading = if let Card::Wish(id) = desk.card { Some(id) } else { None };
    if valley.world().state().reading != reading && valley.world().check(&Order::ReadWish { wish: reading }).is_ok() {
        valley.order(Order::ReadWish { wish: reading });
    }
}

/// Follows a village that packs up while the player is watching it, so it never just vanishes.
fn go_along(mut news: MessageReader<News>, map: Res<WorldMap>, mut rig: ResMut<Rig>) {
    for News(event) in news.read() {
        if let SimEvent::VillageMoved { from, to, .. } = event
            && rig.level == Level::Village
            && map.0.tile_ground(*from).normalize().distance(rig.view.focus) * sim::RADIUS < WATCHING
        {
            let site = sim::Site::new(map.0.tile_ground(*to).normalize());
            rig.fly(View { focus: site.up, ..View::village(&site) });
        }
    }
}

/// Opens the card of the village or wish that was tapped.
fn touch_world(at: Vec2, map: &WorldMap, screen: &ScreenSize, rig: &Rig, valley: &Valley) -> Card {
    let ground = rig.ground_at(at, screen.0);
    for place in map.0.places().iter() {
        let center = place.center(&map.0);
        let up = center.normalize();
        let star = center + up * (6.0 + (rig.eye().distance(center) * 0.017).max(0.75) * 1.6);
        let near = |point: Vec3| rig.project(point, screen.0).is_some_and(|p| p.distance(at) < TAP_REACH);
        let wish = valley.world().state().wishes.iter().find(|w| w.village == place.id);
        match wish {
            Some(wish) if near(star) => return Card::Wish(wish.id),
            _ if near(center) || ground.is_some_and(|g| g.distance(up) * sim::RADIUS < 24.0) => return Card::Village(place.id),
            _ => {}
        }
    }
    Card::None
}

/// Finds where an open power card would strike, and closes cards that are out of date.
fn take_aim(rig: Res<Rig>, map: Res<WorldMap>, valley: Res<Valley>, mut desk: ResMut<Desk>, mut aim: ResMut<Aim>) {
    let world = valley.world();
    let gone = match &desk.card {
        Card::Wish(id) => !world.state().wishes.iter().any(|w| w.id == *id),
        Card::Village(id) => world.state().village(*id).is_none(),
        _ => false,
    };
    if gone {
        desk.card = Card::None;
    }
    let mut new = Aim(None);
    desk.target = None;
    if let Card::Power(id) = &desk.card {
        let power = &world.rules().powers[id];
        if power.level == PowerLevel::Village {
            desk.target = cards::nearest(&map.0, &rig, AIM_REACH);
            let target = desk.target;
            if let Some(place) = map.0.places().iter().find(|p| Some(p.id) == target) {
                new = Aim(Some((place.center(&map.0), reach(0))));
            }
        } else {
            let tile = world.grid().nearest(rig.view.focus, world.state().land.valley[0]);
            if world.state().land.valley.contains(&tile) {
                new = Aim(Some((map.0.tile_ground(tile), reach(power.radius_tiles))));
            }
        }
    }
    aim.set_if_neq(new);
}

/// Turns news from the simulation into short messages.
fn listen(
    mut news: MessageReader<News>,
    valley: Res<Valley>,
    saver: Option<ResMut<Saver>>,
    time: Res<Time<Real>>,
    session: Res<Session>,
    (map, rig, builder): (Res<WorldMap>, Res<Rig>, Res<Builder>),
    mut desk: ResMut<Desk>,
) {
    let desk = &mut *desk;
    // Someone who visits one village does not want to hear the small news of all the others.
    let visiting = if rig.level == Level::Village { cards::nearest(&map.0, &rig, WATCHING) } else { None };
    let text = &valley.world().rules().text;
    for v in &valley.world().state().villages {
        desk.names.entry(v.id).or_insert_with(|| v.name.clone());
    }
    if let Some(mut saver) = saver
        && let Some(key) = saver.trouble.take()
    {
        desk.say(text[key].clone());
    }
    for News(event) in news.read() {
        if visiting.is_some_and(|here| small_news_of(event).is_some_and(|village| village != here)) {
            continue;
        }
        let named = |key: &str, village: &VillageId| text[key].replace("{name}", desk.names.get(village).map_or("They", |n| n));
        let message = match event {
            SimEvent::WishOpened { village, .. } => named("wish.made", village),
            SimEvent::WishClosed { village, text, .. } => format!("{}: {text}", desk.names.get(village).map_or("They", |n| n)),
            SimEvent::Spoiled { village } => named("news.spoiled", village),
            SimEvent::NoLongerSpoiled { village } => named("news.unspoiled", village),
            SimEvent::VillageFounded { village, .. } => named("news.founded", village),
            SimEvent::VillageMoved { village, .. } => named("news.moved", village),
            SimEvent::VillageGone { village } => named("news.gone", village),
            SimEvent::StartedAgain { village } => named("news.started_again", village),
            SimEvent::InventionMade { invention } => text["news.invented"].replace("{name}", &invention.replace('_', " ")),
            SimEvent::FlipSide { power, .. } => text[&format!("flip.{power}")].clone(),
            SimEvent::GritChanged { village, reason: reason @ (Reason::GritSurvived | Reason::GritManyGifts), .. } => {
                format!("{}: {}", desk.names.get(village).map_or("They", |n| n), text[reason.key()])
            }
            SimEvent::Decided { village, reasons, .. } if desk.whispered == Some(*village) => {
                desk.whispered = None;
                match reasons.iter().find(|r| matches!(r, Reason::Whisper | Reason::Contrary)) {
                    Some(reason) => format!("{}: {}", desk.names.get(village).map_or("They", |n| n), text[reason.key()]),
                    None => text["news.not_swayed"].replace("{name}", desk.names.get(village).map_or("They", |n| n)),
                }
            }
            _ => continue,
        };
        desk.say(message);
    }
    if !session.welcome_back && builder.draft.is_none() {
        let dt = time.delta_secs().min(0.1);
        desk.explain = (desk.explain - dt).max(0.0);
        desk.toasts.iter_mut().for_each(|t| t.1 -= dt);
        desk.toasts.retain(|t| t.1 > 0.0);
    }
}

/// The village, if this only matters to someone who is looking at it.
fn small_news_of(event: &SimEvent) -> Option<VillageId> {
    match event {
        SimEvent::WishClosed { ending: WishEnding::Granted, .. } => None,
        SimEvent::WishClosed { village, .. }
        | SimEvent::GritChanged { village, reason: Reason::GritSurvived, .. }
        | SimEvent::NoLongerSpoiled { village }
        | SimEvent::VillageMoved { village, .. } => Some(*village),
        _ => None,
    }
}

/// Speed numbers for testers, in the menu and during a speed test.
fn readout(time: Res<Time<Real>>, chunks: Res<Chunks>, mut desk: ResMut<Desk>, mut recent: Local<Frames>, mut since: Local<f32>) {
    recent.push(time.delta_secs());
    *since += time.delta_secs();
    if *since < 0.5 {
        return;
    }
    let (fps, slow, worst) = recent.summary();
    *recent = Frames::default();
    *since = 0.0;
    desk.readout = format!(
        "{fps:.0} fps, 95% under {slow:.0} ms, worst {worst:.0} ms, {} pieces, {}k triangles",
        chunks.visible,
        chunks.triangles / 1000
    );
}

fn refresh(
    mut commands: Commands,
    desk: Res<Desk>,
    (valley, builder, map, screen): (Res<Valley>, Res<Builder>, Res<WorldMap>, Res<ScreenSize>),
    rig: Res<Rig>,
    clock: Res<Clock>,
    session: Res<Session>,
    test: Res<SpeedTest>,
    (quality, sound): (Res<Quality>, Res<SoundChoice>),
    gpu: Option<Res<RenderAdapterInfo>>,
    mut parts: Query<(Entity, &Part, &mut Shown)>,
) {
    let world = valley.world();
    for (entity, part, mut shown) in &mut parts {
        let new = match part {
            Part::Builder => {
                builder.draft.as_ref().map(|d| build::builder(d, desk.toasts.first().map(|t| t.0.as_str()))).unwrap_or_default()
            }
            // The builder has the screen to itself.
            _ if builder.draft.is_some() && *part != Part::Cover => Vec::new(),
            Part::Belief => cards::belief(&desk, world),
            Part::Time => cards::time(clock.0.speed),
            Part::Wishes => cards::wishes(&desk, world),
            Part::Bottom => match &desk.card {
                Card::None => cards::powers(world, &map.0, &rig, screen.0),
                Card::Power(id) => cards::power(id, &desk, world, &rig),
                Card::Wish(id) => cards::wish(*id, world),
                Card::Village(id) => cards::village(*id, world),
                Card::Menu => cards::menu(&desk, *quality, *sound),
                Card::Welcome => cards::welcome(world),
            },
            Part::Toasts => {
                cards::toasts(desk.toasts.iter().map(|t| t.0.as_str()), test.progress().map(|p| format!("{p}\n{}", desk.readout)))
            }
            Part::Cover => {
                let chip = gpu.as_ref().map(|g| format!("{} ({})", g.name, g.driver_info)).unwrap_or_default();
                cards::cover(&session, test.report.as_deref(), quality.name(), &chip)
            }
        };
        if shown.0 != new {
            commands.entity(entity).despawn_children().with_children(|parent| new.iter().for_each(|piece| spawn(parent, piece)));
            shown.0 = new;
        }
    }
}

/// Names float over the villages when the player looks at the whole valley.
fn name_tags(
    rig: Res<Rig>,
    map: Res<WorldMap>,
    screen: Res<ScreenSize>,
    valley: Res<Valley>,
    mut tags: Query<(&NameTag, &mut Text, &mut Node, &mut Visibility)>,
) {
    let places = map.0.places();
    for (tag, mut text, mut node, mut visibility) in &mut tags {
        let shown = places.get(tag.0).filter(|_| rig.level == Level::Region).and_then(|place| {
            let village = valley.world().state().village(place.id)?;
            let at = rig.project(place.center(&map.0), screen.0)?;
            Some((at, format!("{}\n{}", village.name, cards::toughness(village))))
        });
        visibility.set_if_neq(if shown.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some((at, label)) = shown {
            text.set_if_neq(Text(label));
            node.left = px((at.x - 100.0).round());
            node.top = px((at.y + 12.0).round());
        }
    }
}
