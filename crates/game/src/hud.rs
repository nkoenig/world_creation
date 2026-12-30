//! Test controls and speed readout for M0. The real interface comes in M1.

use crate::{
    Clock, WorldMap,
    camera::{ButtonAreas, Rig, Tap, View},
    lifecycle::Session,
    planet::Chunks,
    quality::{Quality, WorldImage},
    speed_test::{Frames, SpeedTest},
};
use bevy::{prelude::*, render::renderer::RenderAdapterInfo, ui::UiGlobalTransform};
use sim::Speed;

const PANEL: Color = Color::srgba(0.06, 0.08, 0.16, 0.78);
const BUTTON: Color = Color::srgba(0.12, 0.16, 0.30, 0.88);

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum Action {
    Space,
    Region,
    Village,
    Back,
    Pause,
    Quality,
    Test,
    Continue,
}

#[derive(Component)]
struct Label(Action);
#[derive(Component)]
struct Readout;
#[derive(Component)]
struct Card;
#[derive(Component)]
struct CardText;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup)
            .add_systems(PreUpdate, note_button_areas)
            .add_systems(Update, (press, labels, card, readout).chain().after(crate::camera::CameraSet));
    }
}

fn text(content: &str, size: f32) -> impl Bundle {
    (Text::new(content), TextFont { font_size: FontSize::Px(size), ..default() }, TextColor(Color::WHITE))
}

fn button(action: Action, label: &str) -> impl Bundle {
    (
        action,
        Node {
            min_width: px(72),
            height: px(48),
            padding: UiRect::horizontal(px(14)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(px(14)),
            ..default()
        },
        BackgroundColor(BUTTON),
        children![(Label(action), text(label, 16.0))],
    )
}

fn setup(mut commands: Commands, picture: Res<WorldImage>) {
    commands.spawn((Camera2d, Msaa::Off));
    // The finished picture of the world fills the screen, behind everything else.
    commands.spawn((
        ImageNode::new(picture.0.clone()),
        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
        GlobalZIndex(-10),
    ));
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(12),
            left: px(56),
            padding: UiRect::all(px(10)),
            border_radius: BorderRadius::all(px(10)),
            ..default()
        },
        BackgroundColor(PANEL),
        children![(Readout, text("Starting", 13.0))],
    ));
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            bottom: px(20),
            width: percent(100),
            justify_content: JustifyContent::Center,
            column_gap: px(8),
            ..default()
        },
        children![
            button(Action::Space, "Space"),
            button(Action::Region, "Region"),
            button(Action::Village, "Village"),
            button(Action::Back, "Back"),
            button(Action::Pause, "Pause"),
            button(Action::Quality, "Medium"),
            button(Action::Test, "Speed test"),
        ],
    ));
    commands.spawn((
        Card,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(82),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Visibility::Hidden,
        children![(
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(14),
                padding: UiRect::all(px(22)),
                max_width: px(620),
                border_radius: BorderRadius::all(px(18)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.06, 0.08, 0.16, 0.93)),
            children![(CardText, text("", 16.0)), button(Action::Continue, "Continue")],
        )],
    ));
}

/// Tells the camera which touches belong to buttons.
fn note_button_areas(mut areas: ResMut<ButtonAreas>, buttons: Query<(&Action, &ComputedNode, &UiGlobalTransform, &InheritedVisibility)>) {
    areas.0.clear();
    areas.0.extend(buttons.iter().filter(|b| b.3.get()).map(|(_, node, place, _)| area(node, place)));
}

fn area(node: &ComputedNode, place: &UiGlobalTransform) -> Rect {
    let scale = node.inverse_scale_factor();
    Rect::from_center_size(place.translation * scale, node.size() * scale)
}

fn press(
    mut taps: MessageReader<Tap>,
    buttons: Query<(&Action, &ComputedNode, &UiGlobalTransform, &InheritedVisibility)>,
    map: Res<WorldMap>,
    mut rig: ResMut<Rig>,
    mut clock: ResMut<Clock>,
    mut quality: ResMut<Quality>,
    mut test: ResMut<SpeedTest>,
    mut session: ResMut<Session>,
) {
    let site = &map.0.terrain.site;
    for tap in taps.read() {
        let hit = buttons.iter().find(|b| b.3.get() && area(b.1, b.2).contains(tap.position));
        let Some((&action, ..)) = hit else { continue };
        match action {
            Action::Space | Action::Region | Action::Village | Action::Back => {
                test.stop();
                match action {
                    Action::Space => rig.fly(View::space(site)),
                    Action::Region => rig.fly(View::region(site)),
                    Action::Village => rig.fly(View::village(site)),
                    _ => rig.go_back(),
                }
            }
            Action::Pause => clock.0.speed = if clock.0.speed == Speed::Paused { Speed::Normal } else { Speed::Paused },
            Action::Quality => *quality = quality.next(),
            Action::Test => {
                clock.0.speed = Speed::Normal;
                test.start();
            }
            Action::Continue => {
                if session.welcome_back {
                    session.welcome_back = false;
                    clock.0.speed = Speed::Normal;
                } else if test.report.take().is_none() {
                    session.last_problem = None;
                }
            }
        }
    }
}

fn labels(clock: Res<Clock>, quality: Res<Quality>, mut labels: Query<(&Label, &mut Text)>) {
    for (label, mut text) in &mut labels {
        let wanted = match label.0 {
            Action::Pause if clock.0.speed == Speed::Paused => "Play",
            Action::Pause => "Pause",
            Action::Quality => quality.name(),
            _ => continue,
        };
        if text.0 != wanted {
            text.0 = wanted.into();
        }
    }
}

fn card(
    session: Res<Session>,
    test: Res<SpeedTest>,
    quality: Res<Quality>,
    gpu: Option<Res<RenderAdapterInfo>>,
    mut cards: Query<&mut Visibility, With<Card>>,
    mut texts: Query<&mut Text, With<CardText>>,
) {
    let message = if session.welcome_back {
        Some("Welcome back! The world waited for you.".to_string())
    } else if let Some(report) = &test.report {
        let chip = gpu.map(|g| format!("{} ({})", g.name, g.driver_info)).unwrap_or_default();
        Some(format!("Speed test, {} quality\n\n{report}\n{chip}\nTake a screenshot of this card.", quality.name()))
    } else {
        session.last_problem.as_ref().map(|p| format!("The game stopped last time. Please send a screenshot.\n\n{p}"))
    };
    for mut visibility in &mut cards {
        visibility.set_if_neq(if message.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    }
    if let Some(message) = message {
        for mut text in &mut texts {
            if text.0 != message {
                text.0.clone_from(&message);
            }
        }
    }
}

fn readout(
    time: Res<Time<Real>>,
    rig: Res<Rig>,
    chunks: Res<Chunks>,
    clock: Res<Clock>,
    session: Res<Session>,
    test: Res<SpeedTest>,
    mut recent: Local<Frames>,
    mut since: Local<f32>,
    mut texts: Query<&mut Text, With<Readout>>,
) {
    recent.push(time.delta_secs());
    *since += time.delta_secs();
    if *since < 0.5 {
        return;
    }
    let (fps, slow, worst) = recent.summary();
    *recent = Frames::default();
    *since = 0.0;
    let testing = test.progress().map(|p| format!("\n{p}")).unwrap_or_default();
    for mut text in &mut texts {
        text.0 = format!(
            "{fps:.0} fps  95% {slow:.0} ms  worst {worst:.0} ms\n{:?}, {:.0} up, {} pieces, {}k triangles\nYear {}, left and returned {} times{testing}",
            rig.level,
            rig.view.distance,
            chunks.visible,
            chunks.triangles / 1000,
            clock.0.year(),
            session.returns,
        );
    }
}
