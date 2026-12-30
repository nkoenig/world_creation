//! Pausing when the app leaves the screen, and recovering from failed starts (TDD-01 section 4).

use crate::{Clock, quality::Quality};
use bevy::{
    prelude::*,
    window::{AppLifecycle, WindowFocused},
    winit::{UpdateMode, WinitSettings},
};
use sim::Speed;
use std::{path::PathBuf, time::Duration};

/// A longer gap between frames means the app was away, even if Android sent no message.
const AWAY_GAP: f32 = 3.0;
/// Building the first pictures can be slow, so gaps before this do not count.
const START_UP: f32 = 12.0;
/// The start counts as good once the game has run this long.
const GOOD_START: f32 = 8.0;

/// What the player should be told, and how often the game has been left.
#[derive(Resource, Default)]
pub struct Session {
    pub welcome_back: bool,
    pub returns: u32,
    /// Shown after a crash, so that a tester can send a screenshot of it.
    pub last_problem: Option<String>,
    start_marked: bool,
}

pub struct LifecyclePlugin;

impl Plugin for LifecyclePlugin {
    fn build(&self, app: &mut App) {
        let mut session = Session::default();
        if cfg!(target_os = "android") {
            record_panics();
            if let Some(text) = read("problem.txt") {
                session.last_problem = Some(text);
                forget("problem.txt");
            }
            // The marker is still there when the last start ended early, as in a graphics driver crash.
            if read("starting.txt").is_some() {
                app.insert_resource(Quality::Low);
                session.last_problem.get_or_insert_with(|| "The last start did not finish. Using Low quality.".into());
            }
            write("starting.txt", "1");
        }
        app.insert_resource(session)
            .insert_resource(WinitSettings {
                focused_mode: UpdateMode::Continuous,
                unfocused_mode: UpdateMode::reactive_low_power(Duration::from_secs(1)),
            })
            .add_systems(First, watch)
            .add_systems(PreUpdate, run_clock);
    }
}

fn watch(
    time: Res<Time<Real>>,
    mut lifecycle: MessageReader<AppLifecycle>,
    mut focus: MessageReader<WindowFocused>,
    mut session: ResMut<Session>,
    mut clock: ResMut<Clock>,
) {
    let mut left = false;
    for message in lifecycle.read() {
        info!("lifecycle: {message:?}");
        left |= matches!(message, AppLifecycle::WillSuspend | AppLifecycle::Suspended);
    }
    if cfg!(target_os = "android") {
        left |= focus.read().any(|f| !f.focused);
        left |= time.elapsed_secs() > START_UP && time.delta_secs() > AWAY_GAP;
        if !session.start_marked && time.elapsed_secs() > GOOD_START {
            session.start_marked = true;
            forget("starting.txt");
        }
    }
    if left {
        if !session.start_marked {
            // Leaving during the start is not a crash.
            forget("starting.txt");
        }
        if !session.welcome_back {
            session.returns += 1;
        }
        session.welcome_back = true;
        clock.0.speed = Speed::Paused;
    }
}

fn run_clock(time: Res<Time<Real>>, mut clock: ResMut<Clock>) {
    clock.0.advance(time.delta_secs_f64());
}

fn folder() -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    return bevy::android::ANDROID_APP.get()?.internal_data_path();
    #[cfg(not(target_os = "android"))]
    None
}

fn read(name: &str) -> Option<String> {
    std::fs::read_to_string(folder()?.join(name)).ok()
}

fn write(name: &str, text: &str) {
    if let Some(folder) = folder()
        && let Err(problem) = std::fs::write(folder.join(name), text)
    {
        warn!("could not write {name}: {problem}");
    }
}

fn forget(name: &str) {
    if let Some(folder) = folder() {
        // It is fine if the file is already gone.
        let _ = std::fs::remove_file(folder.join(name));
    }
}

fn record_panics() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        write("problem.txt", &info.to_string().chars().take(600).collect::<String>());
        usual(info);
    }));
}
