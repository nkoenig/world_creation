//! The creature builder: one big creature on the meadow, and what the player has chosen so far (TDD-05 section 2).
//!
//! The buttons are in `hud/build.rs`. The world stands still while the builder is open.

use crate::{
    Clock, WorldMap,
    camera::{Rig, View},
    creature_kit::{Detail, shape},
    creatures::{CreatureMaterial, CreatureMotion, Motion, shade, shade_disc, tag},
    saving::dice,
};
use bevy::{input::mouse::AccumulatedMouseMotion, light::NotShadowCaster, mesh::MeshTag, prelude::*};
use sim::{
    Speed,
    noise::Rng,
    species::{Body, Head, Legs, Pattern, Species, Tail},
};

/// Where the creature stands: flat meadow across the river, with the first village behind it.
const STAGE: (f32, f32) = (22.0, -24.0);
/// The camera looks this way, which has the village in view and the sun on the creature.
const BEHIND: (f32, f32) = (7.0, 4.0);
/// The middle of the screen, seen from the creature: to the right, and away from the camera.
/// This leaves the right side free for the buttons.
const LOOK: (f32, f32) = (2.1, 3.1);
const DISTANCE: f32 = 9.0;
/// It is much bigger than life, because the camera does not go closer than this.
const SIZE: f32 = 2.3;
const CHEER_SECONDS: f32 = 1.2;

/// Colors for each part, all from the palette in `docs/ART.md`.
pub const PAINTS: [u32; 16] = [
    0xffffff, 0xf6ecc8, 0xe3c48c, 0xffd84f, 0xff8a2a, 0xf28c5a, 0x8a3a48, 0xff7fa0, //
    0xffc4d4, 0xb58cff, 0x14559c, 0x1c86bd, 0x54b8b0, 0x8ecb4e, 0x2f7d3c, 0x5a3a48,
];
/// Tummies in surprise creatures are light, so that the face stays easy to read.
const LIGHT: [u32; 4] = [0xffffff, 0xf6ecc8, 0xffc4d4, 0xffd84f];

/// What the buttons change now.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Body,
    Head,
    Legs,
    Tail,
    Pattern,
    Skin,
    Belly,
    Accent,
}

impl Tab {
    pub const ALL: [Self; 8] = [Self::Body, Self::Head, Self::Legs, Self::Tail, Self::Pattern, Self::Skin, Self::Belly, Self::Accent];
}

/// What a button in the builder does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Tab(Tab),
    Body(Body),
    Head(Head),
    Legs(Legs),
    Tail(Tail),
    Pattern(Pattern),
    /// Colors whatever the open tab is about.
    Paint(u32),
    Surprise,
    Done,
    /// Done, and the old world may go.
    Sure,
    NotYet,
    Leave,
}

/// What the rest of the game has to do after a step.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Outcome {
    Stay,
    NewWorld(Species),
    BackTo(View, Speed),
}

/// A creature in the making.
#[derive(Clone, Debug)]
pub struct Draft {
    pub species: Species,
    pub tab: Tab,
    /// Waits for a second yes, because there is a world that would be lost.
    pub asking: bool,
    /// The world that the player came from.
    back: Option<(View, Speed)>,
    /// How far the player has turned the creature.
    turned: f32,
    cheer: f32,
}

impl Draft {
    fn new(back: Option<(View, Speed)>) -> Self {
        Self { species: Species::STARTER, tab: Tab::Body, asking: false, back, turned: 0.0, cheer: 0.0 }
    }

    pub fn can_leave(&self) -> bool {
        self.back.is_some()
    }

    fn paint(&mut self, color: u32) {
        match self.tab {
            Tab::Belly => self.species.belly = color,
            Tab::Accent => self.species.accent = color,
            _ => self.species.skin = color,
        }
    }

    /// Toward the sun, or the side where the change can be seen.
    fn facing(&self) -> f32 {
        if self.tab == Tab::Tail { 2.4 } else { -0.25 }
    }
}

#[derive(Resource)]
pub struct Builder {
    /// `None` while the builder is closed.
    pub draft: Option<Draft>,
    dice: Rng,
}

impl Default for Builder {
    fn default() -> Self {
        Self { draft: None, dice: Rng::new(dice().into()) }
    }
}

impl Builder {
    /// For a player who has no world yet.
    pub fn first() -> Self {
        Self { draft: Some(Draft::new(None)), ..Self::default() }
    }

    pub fn open(&mut self, rig: &mut Rig, map: &WorldMap, speed: Speed) {
        self.draft = Some(Draft::new(Some((rig.view, speed))));
        rig.fly_in(view(map), 1.5);
    }

    /// There is no world worth saving until the first creature is done.
    pub fn is_first(&self) -> bool {
        self.draft.as_ref().is_some_and(|d| d.back.is_none())
    }

    pub fn step(&mut self, step: Step) -> Outcome {
        let Some(draft) = &mut self.draft else { return Outcome::Stay };
        let before = draft.species;
        match step {
            Step::Tab(tab) => {
                draft.tab = tab;
                draft.turned = 0.0;
            }
            Step::Body(body) => draft.species.body = body,
            Step::Head(head) => draft.species.head = head,
            Step::Legs(legs) => draft.species.legs = legs,
            Step::Tail(tail) => draft.species.tail = tail,
            Step::Pattern(pattern) => draft.species.pattern = pattern,
            Step::Paint(color) => draft.paint(color),
            Step::Surprise => draft.species = surprise(&mut self.dice, before),
            Step::Done if draft.back.is_some() => draft.asking = true,
            Step::Done | Step::Sure => {
                self.draft = None;
                return Outcome::NewWorld(before);
            }
            Step::NotYet => draft.asking = false,
            Step::Leave => {
                if let Some((view, speed)) = draft.back {
                    self.draft = None;
                    return Outcome::BackTo(view, speed);
                }
            }
        }
        if draft.species != before {
            draft.cheer = CHEER_SECONDS;
        }
        Outcome::Stay
    }
}

/// Any creature with a new outline, and with colors that can be told apart.
fn surprise(dice: &mut Rng, old: Species) -> Species {
    fn pick<T: Copy>(dice: &mut Rng, from: &[T]) -> T {
        from[((dice.unit() * from.len() as f32) as usize).min(from.len() - 1)]
    }
    loop {
        let new = Species {
            body: pick(dice, Body::ALL),
            head: pick(dice, Head::ALL),
            legs: pick(dice, Legs::ALL),
            tail: pick(dice, Tail::ALL),
            pattern: pick(dice, Pattern::ALL),
            skin: pick(dice, &PAINTS),
            belly: pick(dice, &LIGHT),
            accent: pick(dice, &PAINTS),
        };
        let outline = (new.body, new.head, new.tail) != (old.body, old.head, old.tail);
        if outline && new.skin != new.accent && new.skin != new.belly && new.belly != new.accent {
            return new;
        }
    }
}

/// The camera in front of the stage.
pub fn view(map: &WorldMap) -> View {
    let site = &map.0.terrain.site;
    let away = (Vec2::from(BEHIND) - Vec2::from(STAGE)).normalize();
    let middle = Vec2::from(STAGE) + away.perp() * -LOOK.0 + away * LOOK.1;
    let focus = site.direction(middle.x, middle.y);
    let forward = (site.direction(BEHIND.0, BEHIND.1) - site.direction(STAGE.0, STAGE.1)).reject_from_normalized(focus).normalize();
    View { focus, forward, distance: DISTANCE }
}

/// The creature that is being built.
#[derive(Component)]
pub struct Model {
    shown: Option<Species>,
    /// Angle and size now. Both follow what is wanted.
    pub angle: f32,
    pub size: f32,
}

pub struct BuilderPlugin;

impl Plugin for BuilderPlugin {
    fn build(&self, app: &mut App) {
        let map = app.world().resource::<WorldMap>().clone();
        if !app.world().contains_resource::<Builder>() {
            app.init_resource::<Builder>();
        }
        if app.world().resource::<Builder>().draft.is_some() {
            app.world_mut().resource_mut::<Rig>().view = view(&map);
        }
        // The buttons come first, so the world never runs for a moment after a button that starts it.
        app.add_systems(Startup, setup).add_systems(Update, (hold, turn, show).chain().after(crate::hud::press));
    }
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<CreatureMaterial>>,
    mut plain: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Model { shown: None, angle: 0.0, size: 0.0 },
        Mesh3d(meshes.add(shape(&Species::STARTER, Detail::Portrait).into_creature_mesh())),
        MeshMaterial3d(materials.add(CreatureMaterial { base: crate::planet::matte(), extension: CreatureMotion::default() })),
        MeshTag::new(tag(Motion::Idle, 0.0)),
        Visibility::Hidden,
        NotShadowCaster,
        children![(
            Mesh3d(meshes.add(shade_disc())),
            MeshMaterial3d(plain.add(shade())),
            Transform::from_xyz(0.0, 0.03, 0.0),
            NotShadowCaster
        )],
    ));
}

/// Keeps the world and the camera still while the builder is open.
fn hold(builder: Res<Builder>, map: Res<WorldMap>, mut clock: ResMut<Clock>, mut rig: ResMut<Rig>) {
    if builder.draft.is_some() {
        clock.0.speed = Speed::Paused;
        if !rig.is_flying() {
            rig.view = view(&map);
        }
    }
}

/// A finger or the mouse turns the creature.
fn turn(
    time: Res<Time<Real>>,
    touches: Res<Touches>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    mut builder: ResMut<Builder>,
) {
    let Some(draft) = &mut builder.draft else { return };
    let finger: f32 = touches.iter().map(|t| t.delta().x).sum();
    let mouse = if buttons.pressed(MouseButton::Left) { motion.delta.x } else { 0.0 };
    draft.turned += (finger + mouse) * 0.012;
    draft.cheer = (draft.cheer - time.delta_secs()).max(0.0);
}

fn show(
    time: Res<Time<Real>>,
    builder: Res<Builder>,
    map: Res<WorldMap>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<CreatureMaterial>>,
    mut models: Query<(&mut Model, &Mesh3d, &MeshMaterial3d<CreatureMaterial>, &mut MeshTag, &mut Transform, &mut Visibility)>,
) {
    for (mut model, mesh, material, mut motion, mut place, mut visibility) in &mut models {
        let draft = builder.draft.as_ref();
        let dt = time.delta_secs();
        // It grows when the builder opens and shrinks away when it closes.
        let size = if draft.is_some() { SIZE } else { 0.0 };
        model.size += (size - model.size) * (1.0 - (-9.0 * dt).exp());
        visibility.set_if_neq(if model.size > 0.05 { Visibility::Inherited } else { Visibility::Hidden });
        if model.size <= 0.05 {
            continue;
        }
        let seconds = time.elapsed_secs_wrapped();
        if let Some(draft) = draft {
            if model.shown != Some(draft.species) {
                model.shown = Some(draft.species);
                let _ = meshes.insert(&mesh.0, shape(&draft.species, Detail::Portrait).into_creature_mesh());
            }
            let wanted = draft.facing() + draft.turned + 0.15 * (seconds * 0.7).sin();
            model.angle += (wanted - model.angle) * (1.0 - (-8.0 * dt).exp());
            motion.set_if_neq(MeshTag::new(tag(if draft.cheer > 0.0 { Motion::Cheer } else { Motion::Idle }, 0.0)));
        }
        if let Some(mut material) = materials.get_mut(&material.0) {
            material.extension = CreatureMotion::at(seconds);
        }
        let site = &map.0.terrain.site;
        let up = site.direction(STAGE.0, STAGE.1);
        let toward_camera = -view(&map).forward.reject_from_normalized(up).normalize();
        let front = Quat::from_mat3(&Mat3::from_cols(up.cross(toward_camera), up, toward_camera));
        *place = Transform {
            translation: up * (sim::RADIUS + map.0.terrain.height(up)),
            rotation: front * Quat::from_rotation_y(model.angle),
            scale: Vec3::splat(model.size),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_come_from_the_palette_and_include_the_starter() {
        let guide = include_str!("../../../docs/ART.md");
        for color in PAINTS.iter().chain(&LIGHT) {
            assert!(guide.contains(&format!("`#{color:06x}`")), "{color:06x} is not in docs/ART.md");
        }
        let Species { skin, belly, accent, .. } = Species::STARTER;
        assert!([skin, belly, accent].iter().all(|c| PAINTS.contains(c)));
        assert!(LIGHT.iter().all(|c| PAINTS.contains(c)), "the chosen color can always be marked");
    }

    #[test]
    fn surprises_are_always_new_and_use_every_part() {
        let mut dice = Rng::new(1);
        let mut old = Species::STARTER;
        let mut seen = Vec::new();
        for _ in 0..300 {
            let new = surprise(&mut dice, old);
            assert_ne!((new.body, new.head, new.tail), (old.body, old.head, old.tail));
            assert!(new.skin != new.accent && new.skin != new.belly && new.belly != new.accent);
            seen.push(new);
            old = new;
        }
        assert!(Body::ALL.iter().all(|&x| seen.iter().any(|s| s.body == x)));
        assert!(Head::ALL.iter().all(|&x| seen.iter().any(|s| s.head == x)));
        assert!(Legs::ALL.iter().all(|&x| seen.iter().any(|s| s.legs == x)));
        assert!(Tail::ALL.iter().all(|&x| seen.iter().any(|s| s.tail == x)));
        assert!(Pattern::ALL.iter().all(|&x| seen.iter().any(|s| s.pattern == x)));
        assert!(PAINTS.iter().all(|&x| seen.iter().any(|s| s.skin == x)));
    }

    #[test]
    fn steps_without_an_open_builder_do_nothing() {
        let mut builder = Builder::default();
        assert_eq!(builder.step(Step::Done), Outcome::Stay);
        // There is no world to go back to yet.
        let mut builder = Builder::first();
        assert_eq!(builder.step(Step::Leave), Outcome::Stay);
        assert!(builder.draft.is_some());
    }
}
