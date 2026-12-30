//! Graphics settings, and the picture that the world is drawn into.
//!
//! The world is drawn into its own image at reduced size, and the interface on top at full size.

use crate::camera::FIELD_OF_VIEW;
use bevy::{
    anti_alias::fxaa::Fxaa,
    camera::{Exposure, Hdr, RenderTarget},
    core_pipeline::tonemapping::Tonemapping,
    light::DirectionalLightShadowMap,
    post_process::bloom::Bloom,
    prelude::*,
    render::{
        render_resource::{Extent3d, TextureFormat},
        view::ColorGrading,
    },
};

#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Quality {
    /// Also used after a failed start, so it avoids everything that has crashed phones before.
    Low,
    #[default]
    Medium,
    High,
}

impl Quality {
    pub const MOST_CREATURES: usize = 120;

    pub fn next(self) -> Self {
        match self {
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Low,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
        }
    }

    pub fn scale(self) -> f32 {
        match self {
            Self::Low => 0.6,
            Self::Medium => 0.8,
            Self::High => 1.0,
        }
    }

    pub fn creatures(self) -> usize {
        if self == Self::Low { 60 } else { Self::MOST_CREATURES }
    }

    pub fn shadows(self) -> bool {
        self != Self::Low
    }
}

/// The camera that draws the world.
#[derive(Component)]
pub struct MainCamera;

/// Size of the screen in the units that touches use.
#[derive(Resource)]
pub struct ScreenSize(pub Vec2);

/// The image that holds the finished picture of the world.
#[derive(Resource)]
pub struct WorldImage(pub Handle<Image>);

pub struct QualityPlugin;

impl Plugin for QualityPlugin {
    fn build(&self, app: &mut App) {
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        let image = images.add(blank(UVec2::new(1280, 720)));
        app.insert_resource(WorldImage(image))
            .insert_resource(ScreenSize(Vec2::new(1280.0, 720.0)))
            .insert_resource(DirectionalLightShadowMap { size: 2048 })
            .init_resource::<Quality>()
            .add_systems(Startup, setup)
            .add_systems(PreUpdate, fit_window)
            .add_systems(Update, apply.run_if(resource_changed::<Quality>));
    }
}

pub fn blank(size: UVec2) -> Image {
    Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None)
}

fn setup(mut commands: Commands, image: Res<WorldImage>) {
    let mut grading = ColorGrading::default();
    grading.global.post_saturation = 1.22;
    commands.spawn((
        MainCamera,
        Camera3d::default(),
        Camera { order: -1, ..default() },
        RenderTarget::Image(image.0.clone().into()),
        Projection::Perspective(PerspectiveProjection { fov: FIELD_OF_VIEW, near: 1.0, far: 20_000.0, ..default() }),
        Tonemapping::TonyMcMapface,
        Exposure { ev100: 9.75 },
        grading,
        Msaa::Off,
    ));
}

fn apply(mut commands: Commands, quality: Res<Quality>, cameras: Query<Entity, With<MainCamera>>) {
    for camera in &cameras {
        let mut camera = commands.entity(camera);
        match *quality {
            Quality::Low => camera.remove::<(Bloom, Hdr, Fxaa)>().insert(Msaa::Off),
            Quality::Medium => camera.insert((Hdr, Bloom { intensity: 0.12, ..Bloom::NATURAL }, Fxaa::default(), Msaa::Off)),
            Quality::High => camera.remove::<Fxaa>().insert((Hdr, Bloom { intensity: 0.12, ..Bloom::NATURAL }, Msaa::Sample4)),
        };
    }
}

fn fit_window(
    windows: Query<&Window>,
    quality: Res<Quality>,
    image: Res<WorldImage>,
    mut screen: ResMut<ScreenSize>,
    mut images: ResMut<Assets<Image>>,
) {
    let Ok(window) = windows.single() else { return };
    if window.width() < 1.0 || window.height() < 1.0 {
        return;
    }
    screen.0 = Vec2::new(window.width(), window.height());
    let wanted = (window.physical_size().as_vec2() * quality.scale()).round().as_uvec2().max(UVec2::splat(64));
    if images.get(&image.0).is_some_and(|i| i.size() != wanted)
        && let Some(mut picture) = images.get_mut(&image.0)
    {
        picture.resize(Extent3d { width: wanted.x, height: wanted.y, depth_or_array_layers: 1 });
    }
}
