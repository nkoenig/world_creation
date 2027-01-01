//! The few kinds of things the interface is made of.

use super::{Press, Solid};
use bevy::prelude::*;

pub const PANEL: Color = Color::srgba(0.06, 0.08, 0.16, 0.88);
pub const BUTTON: Color = Color::srgba(0.14, 0.19, 0.36, 0.92);
/// What the player has chosen.
pub const PICKED: Color = Color::srgb(0.12, 0.52, 0.56);
pub const STRONG: Color = Color::srgb(0.78, 0.45, 0.10);
pub const FAINT: Color = Color::srgba(0.25, 0.27, 0.34, 0.85);
pub const GOLD: Color = Color::srgb(1.0, 0.80, 0.30);
pub const GREEN: Color = Color::srgb(0.45, 0.80, 0.40);
pub const PINK: Color = Color::srgb(0.95, 0.55, 0.65);

/// A description of something on the screen.
#[derive(Clone, PartialEq, Debug)]
pub enum Piece {
    Text {
        text: String,
        size: f32,
    },
    Button {
        press: Press,
        label: String,
        color: Color,
    },
    /// A button that is one color from the palette.
    Swatch {
        press: Press,
        color: u32,
        chosen: bool,
    },
    /// A button with a bar under its label.
    Meter {
        press: Press,
        label: String,
        share: f32,
        color: Color,
    },
    Bar {
        share: f32,
        color: Color,
        width: f32,
    },
    Row(Vec<Piece>),
    /// A box that holds other things.
    Panel(Vec<Piece>),
}

pub fn text(text: impl Into<String>, size: f32) -> Piece {
    Piece::Text { text: text.into(), size }
}

pub fn button(press: Press, label: impl Into<String>) -> Piece {
    Piece::Button { press, label: label.into(), color: BUTTON }
}

pub fn strong(press: Press, label: impl Into<String>) -> Piece {
    Piece::Button { press, label: label.into(), color: STRONG }
}

fn words(text: &str, size: f32) -> impl Bundle {
    (
        Text::new(text),
        TextFont { font_size: FontSize::Px(size), ..default() },
        TextColor(Color::WHITE),
        TextLayout::justify(Justify::Center),
    )
}

fn bar(parent: &mut ChildSpawnerCommands, share: f32, color: Color, width: Val) {
    parent.spawn((
        Node { width, height: px(8), border_radius: BorderRadius::all(px(4)), ..default() },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)),
        children![(
            Node {
                width: percent(share.clamp(0.0, 1.0) * 100.0),
                height: percent(100),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(color),
        )],
    ));
}

pub fn spawn(parent: &mut ChildSpawnerCommands, piece: &Piece) {
    let touchable = Node {
        min_width: px(56),
        min_height: px(48),
        padding: UiRect::axes(px(14), px(6)),
        flex_direction: FlexDirection::Column,
        row_gap: px(5),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        border_radius: BorderRadius::all(px(14)),
        ..default()
    };
    match piece {
        Piece::Text { text, size } => {
            parent.spawn(words(text, *size));
        }
        Piece::Button { press, label, color } => {
            parent.spawn((press.clone(), Solid, touchable, BackgroundColor(*color), children![words(label, 16.0)]));
        }
        Piece::Swatch { press, color, chosen } => {
            let [_, r, g, b] = color.to_be_bytes();
            parent.spawn((
                press.clone(),
                Solid,
                Node { min_width: px(48), padding: UiRect::ZERO, ..touchable.clone() },
                BackgroundColor(Color::srgb_u8(r, g, b)),
                // A white ring around the chosen one.
                Outline::new(px(3), px(1), if *chosen { Color::WHITE } else { Color::NONE }),
            ));
        }
        Piece::Meter { press, label, share, color } => {
            parent.spawn((press.clone(), Solid, touchable, BackgroundColor(PANEL))).with_children(|inside| {
                inside.spawn(words(label, 15.0));
                bar(inside, *share, *color, percent(100));
            });
        }
        Piece::Bar { share, color, width } => bar(parent, *share, *color, px(*width)),
        Piece::Row(pieces) => {
            parent
                .spawn(Node {
                    column_gap: px(8),
                    row_gap: px(8),
                    flex_wrap: FlexWrap::Wrap,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|inside| pieces.iter().for_each(|p| spawn(inside, p)));
        }
        Piece::Panel(pieces) => {
            parent
                .spawn((
                    Solid,
                    Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: px(8),
                        padding: UiRect::axes(px(20), px(12)),
                        max_width: px(680),
                        border_radius: BorderRadius::all(px(18)),
                        ..default()
                    },
                    BackgroundColor(PANEL),
                ))
                .with_children(|inside| pieces.iter().for_each(|p| spawn(inside, p)));
        }
    }
}
