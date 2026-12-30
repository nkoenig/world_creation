//! 120 creatures that share one mesh and one material, animated by the graphics chip (TDD-03 section 5).

use crate::{
    Clock, WorldMap,
    camera::Rig,
    look::{dim, hex, mix},
    meshes::Shape,
    quality::Quality,
};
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

/// Moving parts. The shader has the same numbers.
mod part {
    pub const BODY: f32 = 0.0;
    pub const HEAD: f32 = 1.0;
    pub const ARM_LEFT: f32 = 2.0;
    pub const ARM_RIGHT: f32 = 3.0;
    pub const LEG_LEFT: f32 = 4.0;
    pub const LEG_RIGHT: f32 = 5.0;
    pub const TAIL: f32 = 6.0;
}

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
        near: meshes.add(creature(true).into_creature_mesh()),
        far: meshes.add(creature(false).into_creature_mesh()),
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

/// The first species. Feet at zero, front toward +Z, about 1 unit tall.
fn creature(near: bool) -> Shape {
    let mut s = Shape::default();
    let (skin, belly, accent) = (hex(0x54b8b0), hex(0xf6ecc8), hex(0xf28c5a));
    let shade = dim(skin, 0.62);
    let ball = |x: f32, y: f32, z: f32, w: f32, h: f32, d: f32| Transform::from_xyz(x, y, z).with_scale(Vec3::new(w, h, d));
    let (big, small) = if near { ((11, 8), (6, 4)) } else { ((6, 4), (4, 3)) };

    s.part = part::BODY;
    s.ball_detail = big;
    s.ball_blend(ball(0.0, 0.42, 0.0, 0.27, 0.29, 0.25), shade, skin);
    s.ball(ball(0.0, 0.39, 0.085, 0.205, 0.225, 0.19), belly);

    s.part = part::HEAD;
    s.ball_blend(ball(0.0, 0.84, 0.05, 0.32, 0.27, 0.27), mix(shade, skin, 0.5), skin);
    s.ball_detail = if near { (8, 5) } else { (4, 3) };
    s.ball(ball(0.0, 0.75, 0.2, 0.19, 0.12, 0.15), belly);
    s.ball_detail = small;
    for side in [-1.0f32, 1.0] {
        s.ball(ball(0.135 * side, 0.87, 0.255, 0.085, 0.1, 0.07), hex(0xffffff));
        s.ball(ball(0.128 * side, 0.87, 0.298, 0.055, 0.07, 0.04), hex(0x2a2238));
        let lean = Quat::from_rotation_z(-0.55 * side);
        s.ball_blend(ball(0.21 * side, 1.11, 0.03, 0.085, 0.2, 0.05).with_rotation(lean), skin, accent);
        if near {
            s.ball(ball(0.112 * side, 0.902, 0.334, 0.02, 0.02, 0.02), hex(0xffffff));
            s.ball(ball(0.2 * side, 0.765, 0.25, 0.045, 0.028, 0.03), hex(0xff9aa0));
            s.ball(ball(0.21 * side, 1.1, 0.072, 0.05, 0.13, 0.03).with_rotation(lean), mix(belly, accent, 0.4));
        }
    }
    if near {
        s.ball(ball(0.0, 0.805, 0.35, 0.035, 0.025, 0.025), hex(0x5a3a48));
        s.ball(ball(0.0, 0.72, 0.335, 0.05, 0.018, 0.02), hex(0x8a3a48));
    }

    for (side, arm, leg) in [(-1.0f32, part::ARM_LEFT, part::LEG_LEFT), (1.0, part::ARM_RIGHT, part::LEG_RIGHT)] {
        s.part = arm;
        s.ball(ball(0.29 * side, 0.39, 0.05, 0.065, 0.16, 0.065), skin);
        s.ball(ball(0.3 * side, 0.24, 0.05, 0.072, 0.072, 0.072), accent);
        s.part = leg;
        s.ball(ball(0.13 * side, 0.16, 0.0, 0.09, 0.14, 0.09), shade);
        s.ball(ball(0.13 * side, 0.05, 0.06, 0.1, 0.055, 0.15), accent);
    }

    s.part = part::TAIL;
    let beads = if near { 5 } else { 2 };
    for k in 0..beads {
        let f = k as f32 / (beads - 1) as f32;
        let last = k + 1 == beads;
        let size = 0.1 - 0.045 * f + if last { 0.055 } else { 0.0 };
        s.ball(ball(0.0, 0.24 + 0.42 * f * f, -0.22 - 0.3 * f + 0.1 * f * f, size, size, size), if last { accent } else { skin });
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creatures_stay_within_the_triangle_budget() {
        let (near, far) = (creature(true).triangles(), creature(false).triangles());
        println!("near {near}, far {far}");
        assert!(near <= 1500, "near {near}");
        assert!(far <= 400, "far {far}");
    }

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
