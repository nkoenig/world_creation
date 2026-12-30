//! Renders still pictures of the real game without a window, for reviews and automatic checks.
//!
//! `cargo run --bin preview -- space region village` writes `preview/<name>.png`.

use bevy::{
    app::ScheduleRunnerPlugin,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    window::ExitCondition,
    winit::WinitPlugin,
};
use std::time::Duration;
use world_creation::{
    GamePlugin, WorldMap,
    camera::{Rig, View},
    planet::Chunks,
    quality::{Quality, WorldImage, blank},
    render_plugin,
};

const SHOTS: [&str; 6] = ["space", "coast", "region", "low", "village", "street"];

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
        .add_plugins(GamePlugin)
        .insert_resource(Work { left, settled: 0, frames: 0, saving: None })
        .add_systems(Startup, size_picture)
        .add_systems(Last, take_pictures)
        .run();
}

fn size_picture(picture: Res<WorldImage>, mut images: ResMut<Assets<Image>>) {
    let size = if std::env::var_os("PREVIEW_SMALL").is_some() { UVec2::new(960, 432) } else { UVec2::new(1920, 864) };
    images.insert(&picture.0, blank(size)).expect("the picture exists");
}

fn view(name: &str, map: &WorldMap) -> View {
    let site = &map.0.terrain.site;
    match name {
        "space" => View::space(site),
        "coast" => View { distance: 900.0, ..View::region(site) },
        "region" => View::region(site),
        "low" => View { distance: 85.0, ..View::village(site) },
        "village" => View::village(site),
        _ => View { focus: site.direction(-2.0, 0.5), distance: 10.0, ..View::village(site) },
    }
}

fn take_pictures(
    mut commands: Commands,
    map: Res<WorldMap>,
    picture: Res<WorldImage>,
    chunks: Res<Chunks>,
    mut rig: ResMut<Rig>,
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
    work.frames += 1;
    work.settled = if chunks.missing == 0 { work.settled + 1 } else { 0 };
    if work.frames > 3 && work.settled > 4 {
        println!("{name}: {} pieces, {} triangles of terrain, {} frames to load", chunks.visible, chunks.triangles, work.frames);
        let path = format!("preview/{name}.png");
        // A picture from an earlier run would look like a finished one.
        let _ = std::fs::remove_file(&path);
        commands.spawn(Screenshot::image(picture.0.clone())).observe(save_to_disk(path.clone()));
        work.saving = Some(path);
    }
}
