//! Villages: houses, campfires, and the first village's bridge and field.

use crate::{
    Clock, Map, Place, WorldMap,
    camera::Rig,
    look::hex,
    meshes::{Shape, facing, standing},
    planet::matte,
    props,
    valley::{Rebuilt, Valley},
};
use bevy::{light::NotShadowCaster, prelude::*};
use sim::{
    RADIUS, VillageLayout,
    noise::Rng,
    state::VillageId,
    terrain::river_x,
    village::{BRIDGE_Y, Point, distance},
};
use std::sync::Arc;

/// Small things are hidden when the camera is farther away than this.
const DETAIL_RANGE: f32 = 130.0;
const VILLAGE_RANGE: f32 = 900.0;

/// Shown only when the camera is within a distance of a point.
#[derive(Component)]
struct ShowWithin {
    range: f32,
    center: Vec3,
}

/// Everything that stands in one village.
#[derive(Component)]
struct Built(Arc<Place>);

/// Bobs over a village that has made a wish.
#[derive(Component)]
struct WishStar(VillageId);

#[derive(Resource)]
struct Looks {
    solid: Handle<StandardMaterial>,
    window: Handle<StandardMaterial>,
    fire: Handle<StandardMaterial>,
}

pub struct VillagePlugin;

impl Plugin for VillagePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup)
            .add_systems(Update, (rebuild.run_if(on_message::<Rebuilt>), show_by_distance, stars).chain().after(crate::camera::CameraSet));
    }
}

impl Place {
    /// Ground position and up direction at a place in this village.
    pub fn stand(&self, map: &Map, p: Point) -> (Vec3, Vec3) {
        let up = self.plan.site.direction(p.0, p.1);
        (up * (RADIUS + map.terrain.height(up)), up)
    }

    pub fn center(&self, map: &Map) -> Vec3 {
        self.stand(map, self.plan.plaza).0
    }
}

/// A surface that ignores light and shines by its own color.
pub fn glowing(brightness: f32) -> StandardMaterial {
    StandardMaterial { unlit: true, base_color: Color::linear_rgb(brightness, brightness, brightness), ..default() }
}

fn setup(mut commands: Commands, map: Res<WorldMap>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let looks = Looks { solid: materials.add(matte()), window: materials.add(glowing(1.0)), fire: materials.add(glowing(2.4)) };

    // The bridge and the field belong to the valley, and stay if the first village moves away.
    let map = &map.0;
    let home = Place {
        id: 0,
        tile: 0,
        plan: Arc::new(VillageLayout::new(&map.terrain)),
        layout: VillageLayout::new(&map.terrain),
        worn: false,
        fire: false,
    };
    let origin = home.center(map);
    let mut solid = Shape::default();
    bridge(map, &mut solid, origin);
    field(map, &home, &mut solid, origin, &mut Rng::new(7));
    commands.spawn((
        Mesh3d(meshes.add(solid.into_mesh())),
        MeshMaterial3d(looks.solid.clone()),
        Transform::from_translation(origin),
        ShowWithin { range: VILLAGE_RANGE, center: origin },
    ));

    let mut star = Shape::default();
    star.star(Transform::IDENTITY, hex(0xffcf4a));
    let star = meshes.add(star.into_mesh());
    let shine = materials.add(StandardMaterial { fog_enabled: false, ..glowing(2.2) });
    for _ in 0..3 {
        commands.spawn((
            Mesh3d(star.clone()),
            MeshMaterial3d(shine.clone()),
            Transform::default(),
            Visibility::Hidden,
            WishStar(0),
            NotShadowCaster,
        ));
    }
    commands.insert_resource(looks);
}

fn rebuild(
    mut commands: Commands,
    map: Res<WorldMap>,
    looks: Res<Looks>,
    built: Query<(Entity, &Built)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let places = map.0.places();
    for (entity, old) in &built {
        if !places.iter().any(|p| Arc::ptr_eq(p, &old.0)) {
            commands.entity(entity).despawn();
        }
    }
    for place in places.iter().filter(|p| !built.iter().any(|(_, old)| Arc::ptr_eq(p, &old.0))) {
        let center = place.center(&map.0);
        let [solid, small, windows, fire] = village_shapes(&map.0, place, center);
        commands.spawn((Built(place.clone()), Transform::from_translation(center), Visibility::Inherited)).with_children(|parent| {
            for (shape, material, range, shadow) in [
                (solid, &looks.solid, VILLAGE_RANGE, true),
                (small, &looks.solid, DETAIL_RANGE, false),
                (windows, &looks.window, DETAIL_RANGE, false),
                (fire, &looks.fire, DETAIL_RANGE, false),
            ] {
                if shape.is_empty() {
                    continue;
                }
                let mut part =
                    parent.spawn((Mesh3d(meshes.add(shape.into_mesh())), MeshMaterial3d(material.clone()), ShowWithin { range, center }));
                if !shadow {
                    part.insert(NotShadowCaster);
                }
            }
        });
    }
}

/// Houses, small things, windows and flames.
fn village_shapes(map: &Map, village: &Place, origin: Vec3) -> [Shape; 4] {
    let layout = &village.layout;
    let plaza = layout.plaza;
    let place = |p: Point, yaw: f32, scale: Vec3| {
        let (position, up) = village.stand(map, p);
        standing(position - origin, up, yaw, scale)
    };
    let (mut solid, mut small, mut windows, mut fire) = (Shape::default(), Shape::default(), Shape::default(), Shape::default());
    let look = village.tile as usize;
    for (k, &hut) in layout.huts.iter().enumerate() {
        // Each house has its own dice, so it looks the same after others are built.
        let mut rng = Rng::new((look * 100 + k) as u64 + 99);
        let (position, up) = village.stand(map, hut);
        let mut t = facing(position - origin, up, village.stand(map, plaza).0 - origin, rng.range(0.95, 1.2));
        if village.worn {
            // Nobody mends anything here. The houses lean every which way.
            t.rotation *= Quat::from_rotation_x(rng.range(-0.13, 0.13)) * Quat::from_rotation_z(rng.range(-0.16, 0.16));
        }
        props::house(&mut solid, &mut windows, t, look + k * 7 + k / 3, rng.range(0.95, 1.25));
    }
    for k in 0..9 {
        let (sin, cos) = (k as f32 * 0.698).sin_cos();
        props::rock(&mut solid, place((plaza.0 + 0.75 * cos, plaza.1 + 0.75 * sin), 0.0, Vec3::splat(0.2)), k as f32);
    }
    for k in 0..5 {
        let (sin, cos) = (k as f32 * 1.256).sin_cos();
        let log = place((plaza.0 + 0.2 * cos, plaza.1 + 0.2 * sin), k as f32 * 1.256, Vec3::new(0.09, 0.7, 0.09));
        solid.cone(log, hex(0x7a5238), 5);
        if village.fire {
            fire.cone(place((plaza.0 + 0.17 * cos, plaza.1 + 0.17 * sin), 0.0, Vec3::new(0.2, 0.8 + 0.15 * sin, 0.2)), hex(0xff8a2a), 6);
        }
    }
    if village.fire {
        fire.cone(place(plaza, 0.0, Vec3::new(0.24, 1.25, 0.24)), hex(0xffc23a), 6);
    }

    // Grass, flowers and rocks close to the village.
    let mut rng = Rng::new(look as u64 + 5);
    let (tries, reach) = if layout.first { (3200, 38.0) } else { (1700, 27.0) };
    for _ in 0..tries {
        let p = (plaza.0 + rng.range(-reach, reach), plaza.1 + rng.range(-reach, reach));
        let pick = rng.unit();
        let height = map.terrain.height(layout.site.direction(p.0, p.1));
        let t = place(p, p.0 * 9.0, Vec3::ONE);
        if (-1.2..1.2).contains(&height) {
            if pick < 0.25 {
                props::rock(&mut small, t.with_scale(Vec3::splat(rng.range(0.15, 0.55))), p.0);
            }
        } else if height > 1.5 && layout.is_free(p, 0.0) && distance(p, plaza) > 4.2 {
            match pick {
                x if x < 0.75 => props::grass(&mut small, t, p.1),
                x if x < 0.96 => props::flowers(&mut small, t, p.1),
                _ => props::rock(&mut small, t.with_scale(Vec3::splat(rng.range(0.15, 0.4))), p.0),
            }
        }
    }
    [solid, small, windows, fire]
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

fn field(map: &Map, home: &Place, out: &mut Shape, origin: Vec3, rng: &mut Rng) {
    let place = |p: Point, scale: f32| {
        let (position, up) = home.stand(map, p);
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

fn show_by_distance(rig: Res<Rig>, mut things: Query<(&ShowWithin, &mut Visibility)>) {
    for (show, mut visibility) in &mut things {
        let near = rig.eye().distance(show.center) < show.range;
        visibility.set_if_neq(if near { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Stars face the camera and keep a readable size at every zoom level (ZOM-3).
fn stars(
    rig: Res<Rig>,
    map: Res<WorldMap>,
    valley: Res<Valley>,
    clock: Res<Clock>,
    time: Res<Time>,
    mut stars: Query<(&mut WishStar, &mut Transform, &mut Visibility)>,
) {
    let eye = rig.eye();
    let places = map.0.places();
    let wishes = &valley.world().state().wishes;
    let still = clock.0.speed == sim::Speed::Paused;
    for (k, (mut star, mut t, mut visibility)) in stars.iter_mut().enumerate() {
        let place = wishes.get(k).and_then(|w| places.iter().find(|p| p.id == w.village));
        let Some(place) = place else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        star.0 = place.id;
        let base = place.center(&map.0);
        let size = (eye.distance(base) * 0.017).max(0.75);
        let bob = if still { 0.0 } else { (time.elapsed_secs() * 2.0).sin() * 0.12 };
        t.translation = base + base.normalize() * (6.0 + size * (1.6 + bob));
        t.look_at(eye, rig.view_up());
        t.rotate_local_y(std::f32::consts::PI);
        t.scale = Vec3::splat(size);
    }
}
