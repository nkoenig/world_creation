//! 120 creatures that share one mesh and one material, animated by the graphics chip (TDD-03 section 5).

use crate::{Clock, WorldMap, camera::Rig, creature_kit::Species, look::hex, meshes::Shape, quality::Quality};
use bevy::{
    asset::embedded_asset,
    light::NotShadowCaster,
    mesh::MeshTag,
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};
use sim::{
    Speed,
    noise::Rng,
    village::{PLAZA, Point, distance},
};
use std::f32::consts::TAU;

const FULL_DETAIL_RANGE: f32 = 45.0;
const VISIBLE_RANGE: f32 = 190.0;
const WALK_SPEED: f32 = 1.1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
enum Motion {
    Idle = 0,
    Walk = 1,
    Cheer = 2,
}

/// Packs what the shader needs to know about one creature.
fn tag(motion: Motion, phase: f32) -> u32 {
    (motion as u32) << 16 | (phase.rem_euclid(1.0) * 65535.0) as u32
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub struct CreatureMotion {
    /// Seconds of world time in `x`. It stops when the world is paused.
    #[uniform(100)]
    time: Vec4,
}

impl MaterialExtension for CreatureMotion {
    fn vertex_shader() -> ShaderRef {
        "embedded://world_creation/creature.wesl".into()
    }
}

type CreatureMaterial = ExtendedMaterial<StandardMaterial, CreatureMotion>;

#[derive(Component)]
struct Creature {
    place: Point,
    target: Point,
    /// Seconds left before choosing something new to do.
    wait: f32,
    motion: Motion,
    phase: f32,
    speed: f32,
    home: Point,
    /// Center of the circle it cheers in, or its home.
    at_plaza: bool,
}

#[derive(Resource)]
struct CreatureMeshes {
    near: Handle<Mesh>,
    far: Handle<Mesh>,
    material: Handle<CreatureMaterial>,
    /// World seconds that have been animated.
    seconds: f32,
}

#[derive(Resource)]
struct CreatureRng(Rng);

pub struct CreaturePlugin;

impl Plugin for CreaturePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "creature.wesl");
        app.add_plugins(MaterialPlugin::<CreatureMaterial>::default())
            .insert_resource(CreatureRng(Rng::new(5)))
            .add_systems(Startup, setup)
            .add_systems(Update, (live, show).after(crate::camera::CameraSet));
    }
}

fn setup(
    mut commands: Commands,
    map: Res<WorldMap>,
    mut rng: ResMut<CreatureRng>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<CreatureMaterial>>,
    mut plain_materials: ResMut<Assets<StandardMaterial>>,
) {
    let shared = CreatureMeshes {
        near: meshes.add(Species::STARTER.shape(true).into_creature_mesh()),
        far: meshes.add(Species::STARTER.shape(false).into_creature_mesh()),
        material: materials.add(CreatureMaterial { base: crate::planet::matte(), extension: CreatureMotion::default() }),
        seconds: 0.0,
    };
    let mut disc = Shape::default();
    disc.lathe(Transform::IDENTITY, &[(0.38, 0.0, hex(0xffffff)), (0.0, 0.004, hex(0xffffff))], 10);
    let shade = meshes.add(disc.into_mesh());
    let shade_material = plain_materials.add(StandardMaterial {
        base_color: Color::srgba(0.05, 0.05, 0.15, 0.35),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let huts = &map.0.village.huts;
    for k in 0..Quality::MOST_CREATURES {
        let home = huts[k % huts.len()];
        let mut creature = Creature {
            place: doorstep(home, k),
            target: PLAZA,
            wait: rng.0.range(2.0, 40.0),
            motion: Motion::Idle,
            phase: rng.0.unit(),
            speed: WALK_SPEED * rng.0.range(0.8, 1.2),
            home,
            at_plaza: false,
        };
        if k % 6 == 0 {
            creature.place = ring(k as f32 / Quality::MOST_CREATURES as f32, 2.3);
            creature.motion = Motion::Cheer;
            creature.at_plaza = true;
        }
        creature.target = creature.place;
        commands.spawn((
            Mesh3d(shared.near.clone()),
            MeshMaterial3d(shared.material.clone()),
            MeshTag::new(tag(creature.motion, creature.phase)),
            Transform::from_scale(Vec3::splat(rng.0.range(0.75, 1.0))),
            creature,
            NotShadowCaster,
            // A soft disc of shade stands in for a shadow.
            children![(
                Mesh3d(shade.clone()),
                MeshMaterial3d(shade_material.clone()),
                Transform::from_xyz(0.0, 0.03, 0.0),
                NotShadowCaster
            )],
        ));
    }
    commands.insert_resource(shared);
}

/// In front of the door, spread out so that a family does not stand on one spot.
fn doorstep(home: Point, k: usize) -> Point {
    let away = distance(home, PLAZA);
    let (dx, dy) = ((PLAZA.0 - home.0) / away, (PLAZA.1 - home.1) / away);
    let (out, side) = (1.7 + 0.5 * (k / 30) as f32, ((k / 30) as f32 - 1.5) * 0.55);
    (home.0 + dx * out - dy * side, home.1 + dy * out + dx * side)
}

/// A place in the circle around the campfire.
fn ring(turn: f32, radius: f32) -> Point {
    let (sin, cos) = (turn * TAU).sin_cos();
    (PLAZA.0 + radius * cos, PLAZA.1 + radius * sin)
}

/// Creatures walk between their door and the campfire, along the paths, so they never cross a house.
fn live(
    time: Res<Time<Real>>,
    clock: Res<Clock>,
    map: Res<WorldMap>,
    mut rng: ResMut<CreatureRng>,
    mut shared: ResMut<CreatureMeshes>,
    mut materials: ResMut<Assets<CreatureMaterial>>,
    mut creatures: Query<(&mut Creature, &mut Transform, &mut MeshTag, &Visibility)>,
) {
    let speed = match clock.0.speed {
        Speed::Paused => return,
        Speed::Normal => 1.0,
        Speed::Double => 2.0,
    };
    let dt = time.delta_secs().min(0.1) * speed;
    shared.seconds = (shared.seconds + dt) % 3600.0;
    if let Some(mut material) = materials.get_mut(&shared.material) {
        material.extension.time.x = shared.seconds;
    }
    let fire = map.0.village_center();
    for (k, (mut c, mut t, mut mesh_tag, visibility)) in creatures.iter_mut().enumerate() {
        if c.motion == Motion::Walk {
            let left = distance(c.place, c.target);
            let step = (c.speed * dt).min(left);
            if left < 0.02 {
                c.motion = if c.at_plaza { Motion::Cheer } else { Motion::Idle };
                c.wait = if c.at_plaza { rng.0.range(5.0, 10.0) } else { rng.0.range(8.0, 40.0) };
            } else {
                c.place.0 += (c.target.0 - c.place.0) / left * step;
                c.place.1 += (c.target.1 - c.place.1) / left * step;
            }
        } else {
            c.wait -= dt;
            if c.wait <= 0.0 {
                c.at_plaza = !c.at_plaza;
                c.target = if c.at_plaza {
                    let angle = (c.home.1 - PLAZA.1).atan2(c.home.0 - PLAZA.0) / TAU;
                    ring(angle + rng.0.range(-0.08, 0.08), rng.0.range(2.1, 3.6))
                } else {
                    doorstep(c.home, k)
                };
                c.motion = Motion::Walk;
            }
        }
        if *visibility == Visibility::Hidden {
            continue;
        }
        let (position, up) = map.0.stand(c.place);
        let look_at = match c.motion {
            Motion::Walk => map.0.stand(c.target).0,
            Motion::Cheer => fire,
            Motion::Idle => t.translation + t.rotation * Vec3::Z,
        };
        let forward = (look_at - position).reject_from_normalized(up).try_normalize().unwrap_or_else(|| up.any_orthonormal_vector());
        let turn = Quat::from_mat3(&Mat3::from_cols(up.cross(forward), up, forward));
        t.rotation = t.rotation.slerp(turn, (dt * 8.0).min(1.0));
        t.translation = position;
        mesh_tag.set_if_neq(MeshTag::new(tag(c.motion, c.phase)));
    }
}

fn show(
    rig: Res<Rig>,
    map: Res<WorldMap>,
    quality: Res<Quality>,
    shared: Res<CreatureMeshes>,
    mut creatures: Query<(&mut Mesh3d, &mut Visibility), With<Creature>>,
) {
    let distance = rig.eye().distance(map.0.village_center());
    let mesh = if distance < FULL_DETAIL_RANGE { &shared.near } else { &shared.far };
    for (k, (mut shown, mut visibility)) in creatures.iter_mut().enumerate() {
        let wanted = distance < VISIBLE_RANGE && k < quality.creatures();
        visibility.set_if_neq(if wanted { Visibility::Inherited } else { Visibility::Hidden });
        if shown.0 != *mesh {
            shown.0 = mesh.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_hold_motion_and_phase() {
        let t = tag(Motion::Cheer, 0.5);
        assert_eq!(t >> 16, 2);
        assert!(((t & 0xffff) as f32 / 65535.0 - 0.5).abs() < 0.001);
    }

    #[test]
    fn homes_and_plaza_are_on_dry_land() {
        let map = WorldMap::new(0).0;
        for (k, &home) in map.village.huts.iter().enumerate() {
            for family in 0..4 {
                let (position, _) = map.stand(doorstep(home, k + family * 30));
                assert!(position.length() > sim::RADIUS + 0.5);
            }
        }
    }
}
