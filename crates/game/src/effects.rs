//! What powers look like: rain clouds, a hot sun, lightning, blessings, fire and floods. Also the ring that shows the aim.

use crate::{
    Clock, WorldMap,
    look::{Rgb, hex},
    meshes::{Shape, standing},
    valley::{News, Valley},
    village::glowing,
};
use bevy::{light::NotShadowCaster, prelude::*};
use sim::{Event as SimEvent, RADIUS, Speed, noise::Rng, terrain::Site};
use std::f32::consts::TAU;

/// Distance between two tiles, in world units.
const TILE: f32 = 35.0;
const CLOUD_HEIGHT: f32 = 42.0;
const DROP_FALL: f32 = 16.0;

/// The area a power would reach. The interface sets it while a power card is open.
#[derive(Resource, Default, PartialEq, Clone)]
pub struct Aim(pub Option<(Vec3, f32)>);

/// Lasts as long as a spell in the simulation. Named by its middle tile and end.
#[derive(Component)]
struct OfSpell(u32, u64);
#[derive(Component)]
struct Falling {
    up: Vec3,
    start: Vec3,
}
#[derive(Component)]
struct Turning;
#[derive(Component)]
struct Flood(u32);
#[derive(Component)]
struct Ring;
/// Shrinks, rises and disappears.
#[derive(Component)]
struct Brief {
    age: f32,
    seconds: f32,
    rise: Vec3,
    base: Transform,
}

#[derive(Resource)]
struct Looks {
    cloud: (Handle<Mesh>, Handle<StandardMaterial>),
    drops: (Handle<Mesh>, Handle<StandardMaterial>),
    sun: Handle<Mesh>,
    bolt: Handle<Mesh>,
    sparks: Handle<Mesh>,
    whisper: Handle<Mesh>,
    flames: Handle<Mesh>,
    bright: Handle<StandardMaterial>,
    ring: Handle<StandardMaterial>,
}

pub struct EffectsPlugin;

impl Plugin for EffectsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Aim>()
            .add_systems(Startup, setup)
            .add_systems(Update, (spells, floods, flashes, animate, ring.run_if(resource_changed::<Aim>)).after(crate::camera::CameraSet));
    }
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mut rng = Rng::new(21);
    let spot = |rng: &mut Rng, reach: f32| {
        let (angle, r) = (rng.range(0.0, TAU), reach * rng.unit().sqrt());
        Vec3::new(r * angle.cos(), 0.0, r * angle.sin())
    };
    let mut cloud = Shape::default();
    for k in 0..26 {
        let size = rng.range(8.0, 17.0);
        let at = Transform::from_translation(spot(&mut rng, TILE * 2.2) + Vec3::Y * rng.range(-3.0, 3.0));
        cloud.blob(at.with_scale(Vec3::new(size, size * 0.45, size)), hex(0x7c8aa6), hex(0xdfe6f2), 2, 0.25, k as f32);
    }
    let mut drops = Shape::default();
    for _ in 0..900 {
        let at = spot(&mut rng, TILE * 2.2) + Vec3::Y * rng.range(0.0, CLOUD_HEIGHT);
        drops.cone(Transform::from_translation(at).with_scale(Vec3::new(0.09, 1.7, 0.09)), hex(0xa8d4ff), 3);
    }
    let mut sun = Shape::default();
    sun.ball_detail = (16, 10);
    sun.ball(Transform::from_scale(Vec3::splat(6.0)), hex(0xffb03a));
    for k in 0..12 {
        let turn = Quat::from_rotation_y(k as f32 / 12.0 * TAU);
        let ray = Transform::from_translation(turn * Vec3::X * 7.5).with_rotation(turn * Quat::from_rotation_z(-TAU / 4.0));
        sun.cone(ray.with_scale(Vec3::new(1.3, 5.0, 1.3)), hex(0xffd76a), 5);
    }
    let mut bolt = Shape::default();
    let mut from = Vec3::ZERO;
    for k in 0..9 {
        let to = Vec3::new(rng.range(-2.4, 2.4), (k + 1) as f32 * 5.0, rng.range(-2.4, 2.4));
        let width = 0.18 + 0.05 * k as f32;
        let along = Quat::from_rotation_arc(Vec3::Y, (to - from).normalize());
        let at = Transform { translation: (from + to) / 2.0, rotation: along, scale: Vec3::new(width, (to - from).length() + 0.2, width) };
        bolt.cube(at, hex(0xdfeaff));
        from = to;
    }
    let sparks = |color: Rgb, count: usize, rng: &mut Rng| {
        let mut shape = Shape::default();
        shape.ball_detail = (5, 3);
        for _ in 0..count {
            let at = spot(rng, 9.0) + Vec3::Y * rng.range(0.3, 6.0);
            shape.ball(Transform::from_translation(at).with_scale(Vec3::splat(rng.range(0.07, 0.2))), color);
        }
        shape
    };
    let (gold, blue) = (sparks(hex(0xffdf7a), 90, &mut rng), sparks(hex(0x8fd0ff), 45, &mut rng));
    let mut flames = Shape::default();
    for k in 0..16 {
        let at = Transform::from_translation(spot(&mut rng, 13.0) + Vec3::Y * 0.3);
        let tall = rng.range(1.5, 3.2);
        flames.cone(at.with_scale(Vec3::new(0.7, tall, 0.7)), hex(if k % 3 == 0 { 0xffc23a } else { 0xff7a2a }), 6);
    }
    let ghost = |strength: f32| StandardMaterial {
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        base_color: Color::srgba(1.0, 1.0, 1.0, strength),
        ..default()
    };
    commands.insert_resource(Looks {
        cloud: (meshes.add(cloud.into_mesh()), materials.add(ghost(0.6))),
        drops: (meshes.add(drops.into_mesh()), materials.add(ghost(0.65))),
        sun: meshes.add(sun.into_mesh()),
        bolt: meshes.add(bolt.into_mesh()),
        sparks: meshes.add(gold.into_mesh()),
        whisper: meshes.add(blue.into_mesh()),
        flames: meshes.add(flames.into_mesh()),
        bright: materials.add(StandardMaterial { fog_enabled: false, ..glowing(2.4) }),
        ring: materials.add(StandardMaterial { fog_enabled: false, ..glowing(1.6) }),
    });

    let mut water = Shape::default();
    water.lathe(Transform::IDENTITY, &[(26.0, -0.6, hex(0x3aa7d0)), (24.0, 0.0, hex(0x58c4dc)), (0.0, 0.25, hex(0x3f9fd0))], 28);
    let (water, wet) = (meshes.add(water.into_mesh()), materials.add(StandardMaterial { perceptual_roughness: 0.2, ..ghost(0.72) }));
    for k in 0..4 {
        commands.spawn((
            Flood(k),
            Mesh3d(water.clone()),
            MeshMaterial3d(wet.clone()),
            Transform::default(),
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }
}

/// Clouds and suns come and go with the spells of the simulation, so they are right after loading too.
fn spells(mut commands: Commands, map: Res<WorldMap>, valley: Res<Valley>, looks: Res<Looks>, shown: Query<(Entity, &OfSpell)>) {
    let spells = &valley.world().state().land.spells;
    for (entity, name) in &shown {
        if !spells.iter().any(|s| (s.center, s.until) == (name.0, name.1)) {
            commands.entity(entity).despawn();
        }
    }
    for spell in spells.iter().filter(|s| s.moisture != 0.0) {
        let name = (spell.center, spell.until);
        if shown.iter().any(|(_, n)| (n.0, n.1) == name) {
            continue;
        }
        let ground = map.0.tile_ground(spell.center);
        let up = ground.normalize();
        let part = |mesh: &Handle<Mesh>, material: &Handle<StandardMaterial>, height: f32| {
            (
                OfSpell(name.0, name.1),
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                standing(ground + up * height, up, 0.0, Vec3::ONE),
                NotShadowCaster,
            )
        };
        if spell.moisture > 0.0 {
            commands.spawn(part(&looks.cloud.0, &looks.cloud.1, CLOUD_HEIGHT));
            commands.spawn((part(&looks.drops.0, &looks.drops.1, 0.0), Falling { up, start: ground }));
        } else {
            commands.spawn((part(&looks.sun, &looks.bright, CLOUD_HEIGHT), Turning));
        }
    }
}

fn floods(map: Res<WorldMap>, valley: Res<Valley>, mut water: Query<(&Flood, &mut Transform, &mut Visibility)>) {
    let world = valley.world();
    let places = map.0.places();
    for (which, mut t, mut visibility) in &mut water {
        let depth = places.get(which.0 as usize).and_then(|p| {
            let depth = world.state().land.flood[p.tile as usize];
            (depth > 3.0).then_some((p, depth))
        });
        visibility.set_if_neq(if depth.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some((place, depth)) = depth {
            let ground = place.center(&map.0);
            let up = ground.normalize();
            *t = standing(ground + up * (depth * 0.011 - 0.35), up, 0.0, Vec3::ONE);
        }
    }
}

/// Short effects for things that happen in a moment.
fn flashes(mut commands: Commands, map: Res<WorldMap>, looks: Res<Looks>, mut news: MessageReader<News>) {
    let places = map.0.places();
    for News(event) in news.read() {
        let (tile, mesh, seconds, rise) = match event {
            SimEvent::PowerCast { power, tile, .. } => match power.as_str() {
                "lightning" => (*tile, &looks.bolt, 0.7, 0.0),
                "bless_home" => (*tile, &looks.sparks, 3.0, 5.0),
                "whisper" => (*tile, &looks.whisper, 2.5, 3.0),
                _ => continue,
            },
            SimEvent::FlipSide { power, tile } if power == "lightning" => (*tile, &looks.flames, 6.0, 0.0),
            _ => continue,
        };
        // The player may have tapped the fields of a village.
        let ground = places
            .iter()
            .map(|p| p.center(&map.0))
            .min_by(|a, b| a.distance(map.0.tile_ground(tile)).total_cmp(&b.distance(map.0.tile_ground(tile))))
            .unwrap_or_else(|| map.0.tile_ground(tile));
        let up = ground.normalize();
        let base = standing(ground, up, 0.0, Vec3::ONE);
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(looks.bright.clone()),
            base,
            Brief { age: 0.0, seconds, rise: up * rise, base },
            NotShadowCaster,
        ));
    }
}

fn animate(
    mut commands: Commands,
    time: Res<Time<Real>>,
    clock: Res<Clock>,
    mut falling: Query<(&Falling, &mut Transform), (Without<Turning>, Without<Brief>)>,
    mut turning: Query<&mut Transform, (With<Turning>, Without<Brief>)>,
    mut brief: Query<(Entity, &mut Brief, &mut Transform)>,
) {
    let dt = time.delta_secs().min(0.1);
    for (entity, mut effect, mut t) in &mut brief {
        effect.age += dt;
        let left = 1.0 - effect.age / effect.seconds;
        if left <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        *t = effect.base;
        t.translation += effect.rise * (1.0 - left);
        t.scale = Vec3::splat((left * 4.0).min(1.0));
    }
    if clock.0.speed == Speed::Paused {
        return;
    }
    let fallen = (time.elapsed_secs() * 1.9).fract() * DROP_FALL;
    for (rain, mut t) in &mut falling {
        t.translation = rain.start + rain.up * (DROP_FALL / 2.0 - fallen);
    }
    for mut t in &mut turning {
        t.rotate_local_y(dt * 0.4);
    }
}

/// A ring of lights on the ground around the area a power would reach.
fn ring(
    mut commands: Commands,
    aim: Res<Aim>,
    map: Res<WorldMap>,
    looks: Res<Looks>,
    old: Query<Entity, With<Ring>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let Some((center, radius)) = aim.0 else { return };
    let site = Site::new(center.normalize());
    let origin = site.up * RADIUS;
    let mut shape = Shape::default();
    shape.ball_detail = (6, 4);
    let count = (radius * 0.9) as usize + 14;
    for k in 0..count {
        let (sin, cos) = (k as f32 / count as f32 * TAU).sin_cos();
        let d = site.direction(radius * cos, radius * sin);
        let ground = d * (RADIUS + map.0.terrain.height(d).max(0.0) + 0.4);
        shape.ball(Transform::from_translation(ground - origin).with_scale(Vec3::splat(0.06 + radius * 0.012)), hex(0xffe27a));
    }
    commands.spawn((
        Ring,
        Mesh3d(meshes.add(shape.into_mesh())),
        MeshMaterial3d(looks.ring.clone()),
        Transform::from_translation(origin),
        NotShadowCaster,
    ));
}

/// How far a power reaches on the ground.
pub fn reach(radius_tiles: u32) -> f32 {
    if radius_tiles == 0 { 13.0 } else { TILE * (radius_tiles as f32 + 0.4) }
}

/// How many clouds, flashes and rings there are.
#[cfg(test)]
pub fn count(world: &mut World) -> usize {
    world.query_filtered::<(), Or<(With<OfSpell>, With<Brief>, With<Ring>)>>().iter(world).count()
}
