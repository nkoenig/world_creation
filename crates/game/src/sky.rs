//! Sun, clouds, stars and the glow around the planet.

use crate::{
    WorldMap,
    camera::Rig,
    look::{Rgb, dim, hex},
    meshes::{Shape, standing},
    planet::matte,
    quality::{MainCamera, Quality},
    village::glowing,
};
use bevy::{
    camera::visibility::NoFrustumCulling,
    light::{CascadeShadowConfigBuilder, NotShadowCaster},
    prelude::*,
};
use sim::{
    RADIUS,
    noise::{Rng, fbm, smoothstep},
    terrain::Site,
};
use std::f32::consts::TAU;

const CLOUD_HEIGHT: f32 = 85.0;
/// One turn of the clouds takes this many seconds.
const CLOUD_DAY: f32 = 2400.0;

#[derive(Component)]
struct Sun;
#[derive(Component)]
struct SkyFill;
#[derive(Component)]
struct Clouds;
#[derive(Component)]
struct Stars;
#[derive(Component)]
struct Halo;

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(Update, follow_view.after(crate::camera::CameraSet));
    }
}

fn setup(mut commands: Commands, map: Res<WorldMap>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    commands.insert_resource(GlobalAmbientLight { color: Color::srgb(0.75, 0.87, 1.0), brightness: 850.0, ..default() });
    commands.spawn((
        Sun,
        DirectionalLight { illuminance: 9500.0, color: Color::srgb(1.0, 0.95, 0.85), shadow_maps_enabled: true, ..default() },
        CascadeShadowConfigBuilder { num_cascades: 1, minimum_distance: 0.5, maximum_distance: 95.0, ..default() }.build(),
        Transform::default(),
    ));
    commands.spawn((
        SkyFill,
        DirectionalLight { illuminance: 1500.0, color: Color::srgb(0.6, 0.75, 1.0), shadow_maps_enabled: false, ..default() },
        Transform::default(),
    ));

    let mut rng = Rng::new(77);
    let random_direction =
        |rng: &mut Rng| Vec3::new(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)).try_normalize().unwrap_or(Vec3::X);

    let mut clouds = Shape::default();
    let mut count = 0;
    while count < 70 {
        let d = random_direction(&mut rng);
        // Keep the first village in the sun.
        if fbm(d * 2.2 + 200.0, 3) > 0.06 && d.dot(map.0.terrain.site.up) < 0.985 {
            let size = rng.range(16.0, 36.0);
            cloud(&mut clouds, d, size, &mut rng);
            count += 1;
        }
    }
    commands.spawn((Clouds, Mesh3d(meshes.add(clouds.into_mesh())), MeshMaterial3d(materials.add(matte())), NotShadowCaster));

    let mut stars = Shape::default();
    for _ in 0..700 {
        let size = rng.range(3.0, 9.0) * if rng.unit() > 0.95 { 2.2 } else { 1.0 };
        let t = Transform::from_translation(random_direction(&mut rng) * 11_000.0).with_scale(Vec3::splat(size));
        stars.blob(t, hex(0xcfe0ff), hex(0xfff2d8), 1, 0.0, 0.0);
    }
    let sky_material = |alpha_mode| StandardMaterial { fog_enabled: false, cull_mode: None, alpha_mode, ..glowing(1.0) };
    commands.spawn((
        Stars,
        Mesh3d(meshes.add(stars.into_mesh())),
        MeshMaterial3d(materials.add(sky_material(AlphaMode::Add))),
        NotShadowCaster,
        NoFrustumCulling,
    ));

    // Drawn for a planet edge of radius 1 and facing +Z. `follow_view` sizes and turns it.
    let mut halo = Shape::default();
    let rings = [(0.80, 0.0), (0.93, 0.10), (1.0, 0.42), (1.012, 0.5), (1.04, 0.22), (1.09, 0.06), (1.17, 0.0)];
    for pair in rings.windows(2) {
        for k in 0..120 {
            let point = |r: f32, k: i32| {
                let (sin, cos) = (k as f32 / 120.0 * TAU).sin_cos();
                (Vec3::new(r * cos, r * sin, 0.0), 0.15 + 0.85 * smoothstep(-0.75, 0.6, sin * 0.45 - cos * 0.8))
            };
            let color = |glow: f32, lit: f32| -> Rgb { dim(hex(0x58b4ff), glow * lit) };
            let ((a, la), (b, lb)) = (point(pair[0].0, k), point(pair[1].0, k));
            let ((c, lc), (d, ld)) = (point(pair[0].0, k + 1), point(pair[1].0, k + 1));
            halo.triangle([a, b, c], [color(pair[0].1, la), color(pair[1].1, lb), color(pair[0].1, lc)]);
            halo.triangle([b, d, c], [color(pair[1].1, lb), color(pair[1].1, ld), color(pair[0].1, lc)]);
        }
    }
    commands.spawn((
        Halo,
        Mesh3d(meshes.add(halo.into_mesh())),
        MeshMaterial3d(materials.add(sky_material(AlphaMode::Add))),
        NotShadowCaster,
        NoFrustumCulling,
    ));
}

fn cloud(out: &mut Shape, d: Vec3, size: f32, rng: &mut Rng) {
    let (side, other) = (d.any_orthonormal_vector(), d.cross(d.any_orthonormal_vector()));
    for k in 0..6 {
        let (sin, cos) = rng.range(0.0, TAU).sin_cos();
        let r = if k == 0 { 0.0 } else { rng.range(0.4, 1.5) * size };
        let up = (d * (RADIUS + CLOUD_HEIGHT) + (side * cos * 1.5 + other * sin) * r).normalize();
        let puff = size * rng.range(0.5, 0.95) * (1.0 - 0.2 * r / size);
        let t = standing(up * (RADIUS + CLOUD_HEIGHT), up, sin, Vec3::new(puff * 1.15, puff * 0.55, puff));
        out.blob(t, hex(0xd4e2f4), hex(0xffffff), 2, 0.18, k as f32);
    }
}

/// Closer than this, shadows can be seen.
const SHADOWS_SEEN: f32 = 130.0;
/// The sun waits until the player has gone this far, as an angle around the planet.
const SUN_WAITS: f32 = 0.15;

/// The place that the sun shines for.
///
/// Turning the sun even a little makes every shadow crawl and flicker. So while shadows can be seen it stands
/// still, and only moves on when the player has gone far away.
#[derive(Default)]
struct SunPlace {
    at: Option<Vec3>,
    catching_up: bool,
}

impl SunPlace {
    fn follow(&mut self, focus: Vec3, distance: f32, seconds: f32) -> Vec3 {
        let at = self.at.filter(|_| distance < SHADOWS_SEEN).unwrap_or(focus);
        let behind = at.angle_between(focus);
        self.catching_up = behind > if self.catching_up { 0.002 } else { SUN_WAITS };
        let at = if self.catching_up { at.lerp(focus, 1.0 - (-2.0 * seconds).exp()).normalize() } else { at };
        self.at = Some(at);
        at
    }
}

/// 0 in space and 1 under the sky.
fn air(distance: f32) -> f32 {
    1.0 - smoothstep(220f32.ln(), 850f32.ln(), distance.ln())
}

fn follow_view(
    mut commands: Commands,
    rig: Res<Rig>,
    (clock, time, mut sun_place): (Res<crate::Clock>, Res<Time<Real>>, Local<SunPlace>),
    quality: Res<Quality>,
    mut clear: ResMut<ClearColor>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    cameras: Query<Entity, With<MainCamera>>,
    mut suns: Query<(&mut Transform, &mut DirectionalLight), (With<Sun>, Without<SkyFill>)>,
    mut fills: Query<(&mut Transform, &mut DirectionalLight), (With<SkyFill>, Without<Sun>)>,
    mut clouds: Query<&mut Transform, (With<Clouds>, Without<Sun>, Without<SkyFill>)>,
    mut stars: Query<
        (&mut Transform, &mut Visibility, &MeshMaterial3d<StandardMaterial>),
        (With<Stars>, Without<Halo>, Without<Clouds>, Without<Sun>, Without<SkyFill>),
    >,
    mut halos: Query<
        (&mut Transform, &mut Visibility, &MeshMaterial3d<StandardMaterial>),
        (With<Halo>, Without<Clouds>, Without<Sun>, Without<SkyFill>),
    >,
) {
    let (eye, air) = (rig.eye(), air(rig.view.distance));
    // It is always a sunny morning where you look. Day and night come later.
    let place = Site::new(sun_place.follow(rig.view.focus, rig.view.distance, time.delta_secs().min(0.1)));
    let sun = (place.up * 0.95 - place.east * 0.75 - place.north * 0.42 * air + place.north * 0.4 * (1.0 - air)).normalize();
    for (mut t, mut light) in &mut suns {
        *t = Transform::default().looking_to(-sun, place.north);
        if light.shadow_maps_enabled != quality.shadows() {
            light.shadow_maps_enabled = quality.shadows();
        }
    }
    for (mut t, mut light) in &mut fills {
        *t = Transform::default().looking_to(sun - eye.normalize(), place.north);
        light.illuminance = 1500.0 * air;
    }
    ambient.brightness = 150.0 + 700.0 * air;

    let (space, sky) = (LinearRgba::from(Color::srgb(0.028, 0.03, 0.085)), LinearRgba::from(Color::srgb(0.62, 0.82, 0.96)));
    let background = Color::from(space.mix(&sky, air));
    clear.0 = background;
    let d = rig.view.distance;
    for camera in &cameras {
        commands.entity(camera).insert(DistanceFog {
            color: Color::srgb(0.72, 0.88, 0.97),
            falloff: FogFalloff::Linear { start: d * 1.3 + 40.0 + (1.0 - air) * 4000.0, end: d * 4.0 + 420.0 + (1.0 - air) * 30_000.0 },
            ..default()
        });
    }

    let seconds = clock.0.tick() as f32 / sim::clock::TICKS_PER_SECOND as f32;
    for mut t in &mut clouds {
        t.rotation = Quat::from_rotation_y(seconds / CLOUD_DAY * TAU);
    }
    let mut fade = |material: &MeshMaterial3d<StandardMaterial>, visibility: &mut Mut<Visibility>, k: f32| {
        visibility.set_if_neq(if k > 0.02 { Visibility::Inherited } else { Visibility::Hidden });
        let color = Color::linear_rgb(k, k, k);
        if materials.get(&material.0).is_some_and(|m| m.base_color != color)
            && let Some(mut m) = materials.get_mut(&material.0)
        {
            m.base_color = color;
        }
    };
    for (mut t, mut visibility, material) in &mut stars {
        t.translation = eye;
        fade(material, &mut visibility, 1.0 - air);
    }
    for (mut t, mut visibility, material) in &mut halos {
        // The visible edge of a sphere is a circle in front of its center.
        let forward = eye.normalize();
        let offset = RADIUS * RADIUS / eye.length();
        let rim = (RADIUS * RADIUS - offset * offset).max(0.0).sqrt();
        let nearer = offset + 60.0;
        let shrink = (eye.length() - nearer) / (eye.length() - offset);
        *t = Transform::from_translation(forward * nearer).looking_to(-forward, rig.view_up()).with_scale(Vec3::new(
            rim * shrink,
            rim * shrink,
            1.0,
        ));
        fade(material, &mut visibility, 1.0 - air);
    }
}
