//! Renders still pictures of the real game without a window, for reviews and automatic checks.
//!
//! `cargo run --bin preview -- space region village` writes `preview/<name>.png`.
//! With `--check`, each picture must match the approved one in `crates/game/pictures`.
//! With `--approve`, the new pictures become the approved ones. Look at them first.

use bevy::{
    app::ScheduleRunnerPlugin,
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, ImageSampler, ImageType},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    render::view::screenshot::{Screenshot, save_to_disk},
    time::TimeUpdateStrategy,
    window::ExitCondition,
    winit::WinitPlugin,
};
use std::time::Duration;
use world_creation::{
    GamePlugin, WorldMap,
    camera::{Rig, View},
    creature_kit::{Body, Species},
    meshes::facing,
    picture_check::{ALLOWED, Small},
    planet::{Chunks, matte},
    quality::{Quality, WorldImage, blank},
    render_plugin,
};

const SHOTS: [&str; 7] = ["space", "coast", "region", "low", "village", "street", "creatures"];
/// Middle of the row of placeholder creatures, on the meadow across the river.
const LINE_UP: (f32, f32) = (24.0, -1.0);

const APPROVED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/pictures");
/// The world runs for this many frames, seen from the village, and then stands still. This way every run
/// draws the same moment, whichever pictures it makes.
const FRAMES_OF_LIFE: u32 = 12;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Draw,
    Check,
    Approve,
}

#[derive(Resource)]
struct Work {
    mode: Mode,
    /// Frames since the start.
    age: u32,
    changed: Vec<String>,
    left: Vec<String>,
    settled: u32,
    frames: u32,
    saving: Option<String>,
}

fn main() -> AppExit {
    let (options, mut left): (Vec<String>, Vec<String>) = std::env::args().skip(1).partition(|a| a.starts_with("--"));
    let mode = match options.first().map(String::as_str) {
        None => Mode::Draw,
        Some("--check") => Mode::Check,
        Some("--approve") => Mode::Approve,
        Some(other) => {
            eprintln!("unknown option '{other}', choose --check or --approve");
            std::process::exit(2);
        }
    };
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
        .insert_resource(Work { mode, age: 0, changed: vec![], left, settled: 0, frames: 0, saving: None })
        .add_systems(Startup, (size_picture, line_up))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)))
        .add_systems(Last, take_pictures)
        .run()
}

fn size_picture(picture: Res<WorldImage>, work: Res<Work>, mut images: ResMut<Assets<Image>>) {
    let small = work.mode != Mode::Draw || std::env::var_os("PREVIEW_SMALL").is_some();
    let size = if small { UVec2::new(960, 432) } else { UVec2::new(1920, 864) };
    images.insert(&picture.0, blank(size)).expect("the picture exists");
}

/// One of each placeholder. The meadow is out of sight in the other pictures that show creatures.
fn line_up(mut commands: Commands, map: Res<WorldMap>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let material = materials.add(matte());
    for (k, species) in Species::PLACEHOLDERS.iter().enumerate() {
        let x = LINE_UP.0 + (k as f32 - 2.5) * 1.25;
        let (position, up) = map.0.stand((x, LINE_UP.1));
        // Long bodies turn sideways, to show the whole shape.
        let side = if species.body == Body::FourLegs { 9.0 } else { 1.5 };
        let (toward, _) = map.0.stand((LINE_UP.0 + side, LINE_UP.1 - 6.0));
        let place = facing(position, up, toward, 1.0);
        commands.spawn((Mesh3d(meshes.add(species.shape(true).into_mesh())), MeshMaterial3d(material.clone()), place));
    }
}

fn view(name: &str, map: &WorldMap) -> View {
    let site = &map.0.terrain.site;
    match name {
        "space" => View::space(site),
        "coast" => View { distance: 900.0, ..View::region(site) },
        "region" => View::region(site),
        "low" => View { distance: 85.0, ..View::village(site) },
        "village" => View::village(site),
        "creatures" => View { focus: site.direction(LINE_UP.0, LINE_UP.1 + 1.0), distance: 5.6, ..View::village(site) },
        _ => View { focus: site.direction(-2.0, 0.5), distance: 10.0, ..View::village(site) },
    }
}

fn read(path: &str) -> Option<Image> {
    let bytes = std::fs::read(path).ok()?;
    let kind = ImageType::Extension("png");
    Image::from_buffer(&bytes, kind, CompressedImageFormats::NONE, true, ImageSampler::Default, RenderAssetUsages::MAIN_WORLD).ok()
}

/// Checks or approves one finished picture. Returns false if it does not match the approved one.
fn judge(mode: Mode, name: &str, picture: &Image) -> bool {
    let pixels = |image: &Image| image.data.clone().expect("pictures have pixels");
    let new = Small::shrink(&pixels(picture), picture.width() as usize);
    let approved = format!("{APPROVED}/{name}.png");
    if mode == Mode::Approve {
        let size = Extent3d { width: new.width as u32, height: new.height as u32, depth_or_array_layers: 1 };
        let usage = RenderAssetUsages::MAIN_WORLD;
        let image = Image::new(size, TextureDimension::D2, new.pixels, TextureFormat::Rgba8UnormSrgb, usage);
        std::fs::create_dir_all(APPROVED).expect("can create the folder of approved pictures");
        image.try_into_dynamic().expect("a plain picture").save(&approved).expect("can write the approved picture");
        println!("{name}: approved");
        return true;
    }
    let Some(old) = read(&approved) else {
        println!("{name}: no approved picture yet");
        return false;
    };
    let old = Small { width: old.width() as usize, height: old.height() as usize, pixels: pixels(&old) };
    let difference = new.difference(&old);
    println!("{name}: {:.2}% changed, {:.0}% allowed", difference * 100.0, ALLOWED * 100.0);
    difference <= ALLOWED
}

#[allow(clippy::too_many_arguments)]
fn take_pictures(
    mut commands: Commands,
    map: Res<WorldMap>,
    picture: Res<WorldImage>,
    chunks: Res<Chunks>,
    mut rig: ResMut<Rig>,
    mut work: ResMut<Work>,
    mut time: ResMut<TimeUpdateStrategy>,
    mut exit: MessageWriter<AppExit>,
) {
    work.age += 1;
    if work.age < FRAMES_OF_LIFE {
        rig.view = View::village(&map.0.terrain.site);
        return;
    }
    *time = TimeUpdateStrategy::ManualDuration(Duration::ZERO);
    if let Some(path) = work.saving.clone() {
        // The file can exist before it is complete. Then it does not load yet.
        if let Some(finished) = read(&path) {
            work.saving = None;
            let name = work.left.pop().expect("a picture was being saved");
            if work.mode != Mode::Draw && !judge(work.mode, &name, &finished) {
                work.changed.push(name);
            }
            work.settled = 0;
            work.frames = 0;
        }
        return;
    }
    let Some(name) = work.left.last().cloned() else {
        if work.changed.is_empty() {
            exit.write(AppExit::Success);
        } else {
            let names = work.changed.join(" ");
            eprintln!("These pictures no longer match the approved ones: {names}");
            eprintln!("Look at them in the preview folder. If the change is wanted, run: cargo run --bin preview -- --approve {names}");
            exit.write(AppExit::error());
        }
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
