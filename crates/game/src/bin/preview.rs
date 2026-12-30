//! Renders still pictures of the real game without a window, for reviews and automatic checks.
//!
//! `cargo run --bin preview -- space region village` writes `preview/<name>.png`.
//! Names that start with "play" also show the interface, at the size of a phone.

use bevy::{
    app::ScheduleRunnerPlugin,
    camera::{ImageRenderTarget, RenderTarget},
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    window::ExitCondition,
    winit::WinitPlugin,
};
use std::time::Duration;
use world_creation::{
    Clock, GamePlugin, WorldMap,
    camera::{Rig, View},
    creature_kit::{Body, Species},
    hud::{Card, Desk, HudPlugin},
    meshes::facing,
    planet::{Chunks, matte},
    quality::{Quality, ScreenSize, WorldImage, blank},
    render_plugin,
    valley::Valley,
};

const SHOTS: [&str; 15] = [
    "space",
    "coast",
    "region",
    "low",
    "village",
    "street",
    "creatures",
    "play-space",
    "play-region",
    "play-village",
    "play-card",
    "play-wish",
    "play-whisper",
    "play-rain",
    "play-menu",
];

/// The whole screen, with the interface.
#[derive(Resource)]
struct Screen(ImageRenderTarget);
/// Middle of the row of placeholder creatures, on the meadow across the river.
const LINE_UP: (f32, f32) = (24.0, -1.0);

#[derive(Resource)]
struct Work {
    left: Vec<String>,
    settled: u32,
    frames: u32,
    saving: Option<String>,
}

fn main() {
    let mut left: Vec<String> = std::env::args().skip(1).collect();
    if left.is_empty() {
        left = SHOTS.map(String::from).to_vec();
    }
    if let Some(unknown) = left.iter().find(|s| !SHOTS.contains(&s.as_str())) {
        eprintln!("unknown picture '{unknown}', choose from {SHOTS:?}");
        std::process::exit(2);
    }
    left.reverse();
    std::fs::create_dir_all("preview").expect("can create the preview folder");
    let mut render = render_plugin();
    render.synchronous_pipeline_compilation = true;
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(render)
                .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() })
                .disable::<WinitPlugin>(),
        )
        .add_plugins(ScheduleRunnerPlugin::run_loop(Duration::from_millis(1)))
        .insert_resource(Quality::Medium)
        .insert_resource(valley())
        .add_plugins((GamePlugin, HudPlugin))
        .insert_resource(Work { left, settled: 0, frames: 0, saving: None })
        .add_systems(Startup, (size_picture, line_up))
        .add_systems(First, catch_interface.run_if(resource_exists::<Screen>))
        .add_systems(Last, take_pictures)
        .run();
}

/// A valley with some history, so that there is something to see.
fn valley() -> Valley {
    let mut valley = Valley::new(3);
    valley.fast_forward(14 * 120);
    valley
}

fn size_picture(
    mut commands: Commands,
    picture: Res<WorldImage>,
    mut images: ResMut<Assets<Image>>,
    mut screen: ResMut<ScreenSize>,
    mut clock: ResMut<Clock>,
) {
    let small = std::env::var_os("PREVIEW_SMALL").is_some();
    let size = if small { UVec2::new(960, 432) } else { UVec2::new(1920, 864) };
    images.insert(&picture.0, blank(size)).expect("the picture exists");
    screen.0 = Vec2::new(960.0, 432.0);
    clock.0.speed = sim::Speed::Paused;
    let handle = images.add(blank(size));
    commands.insert_resource(Screen(ImageRenderTarget { handle, scale_factor: size.x as f32 / 960.0 }));
}

/// The interface is drawn onto a picture too, because there is no window.
fn catch_interface(mut commands: Commands, screen: Res<Screen>, cameras: Query<Entity, Added<Camera2d>>) {
    for camera in &cameras {
        commands.entity(camera).insert((IsDefaultUiCamera, RenderTarget::Image(screen.0.clone())));
    }
}

/// One of each placeholder. The meadow is out of sight in the other pictures that show creatures.
fn line_up(mut commands: Commands, map: Res<WorldMap>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let material = materials.add(matte());
    let stand = |x: f32, y: f32| {
        let up = map.0.terrain.site.direction(x, y);
        (up * (sim::RADIUS + map.0.terrain.height(up)), up)
    };
    for (k, species) in Species::PLACEHOLDERS.iter().enumerate() {
        let x = LINE_UP.0 + (k as f32 - 2.5) * 1.25;
        let (position, up) = stand(x, LINE_UP.1);
        // Long bodies turn sideways, to show the whole shape.
        let side = if species.body == Body::FourLegs { 9.0 } else { 1.5 };
        let (toward, _) = stand(LINE_UP.0 + side, LINE_UP.1 - 6.0);
        let place = facing(position, up, toward, 1.0);
        commands.spawn((Mesh3d(meshes.add(species.shape(true).into_mesh())), MeshMaterial3d(material.clone()), place));
    }
}

fn view(name: &str, map: &WorldMap) -> View {
    let site = &map.0.terrain.site;
    match name {
        "space" | "play-space" => View::space(site),
        "coast" => View { distance: 900.0, ..View::region(site) },
        "region" | "play-region" | "play-rain" | "play-menu" => View::region(site),
        "low" => View { distance: 85.0, ..View::village(site) },
        "village" | "play-village" | "play-card" | "play-wish" | "play-whisper" => View::village(site),
        "creatures" => View { focus: site.direction(LINE_UP.0, LINE_UP.1 + 1.0), distance: 5.6, ..View::village(site) },
        _ => View { focus: site.direction(-2.0, 0.5), distance: 10.0, ..View::village(site) },
    }
}

fn take_pictures(
    mut commands: Commands,
    map: Res<WorldMap>,
    (picture, screen): (Res<WorldImage>, Res<Screen>),
    (mut desk, mut valley): (ResMut<Desk>, ResMut<Valley>),
    (chunks, mut rig): (Res<Chunks>, ResMut<Rig>),
    mut work: ResMut<Work>,
    mut exit: MessageWriter<AppExit>,
) {
    if let Some(path) = &work.saving {
        if std::fs::metadata(path).is_ok_and(|m| m.len() > 0) {
            work.saving = None;
            work.left.pop();
            work.settled = 0;
            work.frames = 0;
        }
        return;
    }
    let Some(name) = work.left.last().cloned() else {
        exit.write(AppExit::Success);
        return;
    };
    let goal = view(&name, &map);
    rig.view = goal;
    if work.frames == 0 {
        let state = valley.world().state();
        desk.card = match name.as_str() {
            "play-card" => Card::Village(state.villages[0].id),
            "play-wish" => state.wishes.first().map_or(Card::None, |w| Card::Wish(w.id)),
            "play-whisper" => Card::Power("whisper".into()),
            "play-rain" => {
                let tile = state.villages[0].tile;
                valley.order(sim::Command::CastPower { power: "rain".into(), tile, idea: None });
                Card::Power("dry_spell".into())
            }
            "play-menu" => Card::Menu,
            _ => Card::None,
        };
    }
    work.frames += 1;
    work.settled = if chunks.missing == 0 { work.settled + 1 } else { 0 };
    if work.frames > 3 && work.settled > 4 {
        println!("{name}: {} pieces, {} triangles of terrain, {} frames to load", chunks.visible, chunks.triangles, work.frames);
        let path = format!("preview/{name}.png");
        // A picture from an earlier run would look like a finished one.
        let _ = std::fs::remove_file(&path);
        let world = RenderTarget::Image(picture.0.clone().into());
        let target = if name.starts_with("play") { RenderTarget::Image(screen.0.clone()) } else { world };
        commands.spawn(Screenshot(target)).observe(save_to_disk(path.clone()));
        work.saving = Some(path);
    }
}
