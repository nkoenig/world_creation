//! The test village: houses, bridge, field, campfire and one wish star.

use crate::{
    Map, WorldMap,
    camera::Rig,
    look::hex,
    meshes::{Shape, facing, standing},
    planet::matte,
    props,
};
use bevy::{light::NotShadowCaster, prelude::*};
use sim::{
    RADIUS,
    noise::Rng,
    terrain::river_x,
    village::{BRIDGE_Y, PLAZA, Point, distance},
};

/// Small things are hidden when the camera is farther away than this.
const DETAIL_RANGE: f32 = 130.0;
const VILLAGE_RANGE: f32 = 900.0;

/// Shown only when the camera is within this distance of the village.
#[derive(Component)]
struct ShowWithin(f32);

#[derive(Component)]
struct WishStar {
    base: Vec3,
}

pub struct VillagePlugin;

impl Plugin for VillagePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(Update, (show_by_distance, turn_star).after(crate::camera::CameraSet));
    }
}

impl Map {
    /// Ground position and up direction at a place in the village.
    pub fn stand(&self, p: Point) -> (Vec3, Vec3) {
        let up = self.terrain.site.direction(p.0, p.1);
        (up * (RADIUS + self.terrain.height(up)), up)
    }

    pub fn village_center(&self) -> Vec3 {
        self.stand(PLAZA).0
    }
}

/// A surface that ignores light and shines by its own color.
pub fn glowing(brightness: f32) -> StandardMaterial {
    StandardMaterial { unlit: true, base_color: Color::linear_rgb(brightness, brightness, brightness), ..default() }
}

fn setup(mut commands: Commands, map: Res<WorldMap>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let map = &map.0;
    let origin = map.village_center();
    let solid_material = materials.add(matte());
    let place = |p: Point, yaw: f32, scale: Vec3| {
        let (position, up) = map.stand(p);
        standing(position - origin, up, yaw, scale)
    };

    let (mut solid, mut windows) = (Shape::default(), Shape::default());
    let mut rng = Rng::new(99);
    for (k, &hut) in map.village.huts.iter().enumerate() {
        let (position, up) = map.stand(hut);
        let t = facing(position - origin, up, map.stand(PLAZA).0 - origin, rng.range(0.95, 1.2));
        props::house(&mut solid, &mut windows, t, k * 7 + k / 3, rng.range(0.95, 1.25));
    }
    bridge(map, &mut solid, origin);
    field(map, &mut solid, origin, &mut rng);

    let mut fire = Shape::default();
    for k in 0..9 {
        let (sin, cos) = (k as f32 * 0.698).sin_cos();
        props::rock(&mut solid, place((PLAZA.0 + 0.75 * cos, PLAZA.1 + 0.75 * sin), 0.0, Vec3::splat(0.2)), k as f32);
    }
    for k in 0..5 {
        let (sin, cos) = (k as f32 * 1.256).sin_cos();
        fire.cone(place((PLAZA.0 + 0.17 * cos, PLAZA.1 + 0.17 * sin), 0.0, Vec3::new(0.2, 0.8 + 0.15 * sin, 0.2)), hex(0xff8a2a), 6);
    }
    fire.cone(place(PLAZA, 0.0, Vec3::new(0.24, 1.25, 0.24)), hex(0xffc23a), 6);

    // Grass, flowers and rocks close to the village.
    let mut small = Shape::default();
    for _ in 0..3200 {
        let p = (rng.range(-38.0, 38.0), rng.range(-38.0, 38.0));
        let pick = rng.unit();
        let height = map.terrain.height(map.terrain.site.direction(p.0, p.1));
        let t = place(p, p.0 * 9.0, Vec3::ONE);
        if (-1.2..1.2).contains(&height) {
            if pick < 0.25 {
                props::rock(&mut small, t.with_scale(Vec3::splat(rng.range(0.15, 0.55))), p.0);
            }
        } else if height > 1.5 && map.village.is_free(p, 0.0) && distance(p, PLAZA) > 4.2 {
            match pick {
                x if x < 0.75 => props::grass(&mut small, t, p.1),
                x if x < 0.96 => props::flowers(&mut small, t, p.1),
                _ => props::rock(&mut small, t.with_scale(Vec3::splat(rng.range(0.15, 0.4))), p.0),
            }
        }
    }

    let root = Transform::from_translation(origin);
    commands.spawn((Mesh3d(meshes.add(solid.into_mesh())), MeshMaterial3d(solid_material.clone()), root, ShowWithin(VILLAGE_RANGE)));
    commands.spawn((
        Mesh3d(meshes.add(small.into_mesh())),
        MeshMaterial3d(solid_material),
        root,
        ShowWithin(DETAIL_RANGE),
        NotShadowCaster,
    ));
    commands.spawn((
        Mesh3d(meshes.add(windows.into_mesh())),
        MeshMaterial3d(materials.add(glowing(1.0))),
        root,
        ShowWithin(DETAIL_RANGE),
        NotShadowCaster,
    ));
    commands.spawn((
        Mesh3d(meshes.add(fire.into_mesh())),
        MeshMaterial3d(materials.add(glowing(2.4))),
        root,
        ShowWithin(DETAIL_RANGE),
        NotShadowCaster,
    ));

    let mut star = Shape::default();
    star.star(Transform::IDENTITY, hex(0xffcf4a));
    commands.spawn((
        Mesh3d(meshes.add(star.into_mesh())),
        MeshMaterial3d(materials.add(StandardMaterial { fog_enabled: false, ..glowing(2.2) })),
        Transform::from_translation(origin),
        WishStar { base: origin },
        NotShadowCaster,
    ));
}

fn bridge(map: &Map, out: &mut Shape, origin: Vec3) {
    let site = map.terrain.site;
    let middle = river_x(BRIDGE_Y);
    let across = Quat::from_mat3(&Mat3::from_cols(site.east, site.up, -site.north));
    for k in -8..=8 {
        let u = k as f32 / 8.0;
        let deck = |dy: f32, rise: f32| {
            let up = site.direction(middle + u * 5.6, BRIDGE_Y + dy);
            up * (RADIUS + 2.1 + 1.1 * (1.0 - u * u) + rise) - origin
        };
        let tilt = across * Quat::from_rotation_z(-0.35 * u);
        let plank = hex(if k % 2 == 0 { 0xb98552 } else { 0xa87546 });
        out.cube(Transform { translation: deck(0.0, 0.0), rotation: tilt, scale: Vec3::new(0.62, 0.14, 1.9) }, plank);
        for side in [-0.9, 0.9] {
            if k % 2 == 0 {
                out.cube(Transform { translation: deck(side, 0.4), rotation: across, scale: Vec3::new(0.11, 0.75, 0.11) }, hex(0x7a5238));
            }
            out.cube(Transform { translation: deck(side, 0.72), rotation: tilt, scale: Vec3::new(0.8, 0.1, 0.1) }, hex(0xd0a068));
        }
    }
}

fn field(map: &Map, out: &mut Shape, origin: Vec3, rng: &mut Rng) {
    let place = |p: Point, scale: f32| {
        let (position, up) = map.stand(p);
        standing(position - origin, up, p.0 * 3.0 + p.1, Vec3::splat(scale))
    };
    for i in 0..7 {
        for j in 0..13 {
            let t = place((-26.6 + i as f32 * 1.6, -12.5 + j as f32 * 0.75), rng.range(0.8, 1.15));
            if i % 2 == 0 {
                out.blob(
                    t * Transform::from_xyz(0.0, 0.2, 0.0).with_scale(Vec3::new(0.3, 0.26, 0.3)),
                    hex(0x2f8a48),
                    hex(0xa4dc5c),
                    1,
                    0.3,
                    j as f32,
                );
            } else {
                for k in 0..4 {
                    let (sin, cos) = (k as f32 * 1.6).sin_cos();
                    out.cone(t * Transform::from_xyz(0.1 * cos, 0.0, 0.1 * sin).with_scale(Vec3::new(0.05, 0.9, 0.05)), hex(0xe8c04a), 3);
                }
            }
        }
    }
    let (left, right, bottom, top) = (-27.4, -15.1, -13.4, -2.6);
    for k in 0..=12 {
        let x = left + k as f32 * (right - left) / 12.0;
        let y = bottom + k as f32 * (top - bottom) / 12.0;
        for p in [(x, bottom), (x, top), (left, y), (right, y)] {
            let t = place(p, 1.0);
            out.cube(t * Transform::from_xyz(0.0, 0.3, 0.0).with_scale(Vec3::new(0.12, 0.8, 0.12)), hex(0xc89a64));
        }
    }
}

fn show_by_distance(rig: Res<Rig>, map: Res<WorldMap>, mut things: Query<(&ShowWithin, &mut Visibility)>) {
    let distance = rig.eye().distance(map.0.village_center());
    for (range, mut visibility) in &mut things {
        visibility.set_if_neq(if distance < range.0 { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// The star faces the camera and keeps a readable size at every zoom level (ZOM-3).
fn turn_star(rig: Res<Rig>, time: Res<Time>, mut stars: Query<(&WishStar, &mut Transform)>) {
    let eye = rig.eye();
    for (star, mut t) in &mut stars {
        let up = star.base.normalize();
        let size = (eye.distance(star.base) * 0.017).max(0.75);
        let bob = (time.elapsed_secs() * 2.0).sin() * 0.12;
        t.translation = star.base + up * (6.0 + size * (1.6 + bob));
        t.look_at(eye, rig.view_up());
        t.rotate_local_y(std::f32::consts::PI);
        t.scale = Vec3::splat(size);
    }
}
