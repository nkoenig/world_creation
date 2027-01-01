//! Keeps the world safe: every 45 seconds, and at once when the player leaves (TDD-01 section 6).

use crate::{
    builder::Builder,
    lifecycle::{Session, folder},
    valley::{SEED, Valley},
};
use bevy::prelude::*;
use save::Loaded;
use std::{
    path::PathBuf,
    sync::{
        Mutex,
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const SAVE_EVERY: f32 = 45.0;
/// Android gives an app little time when it closes.
const LONGEST_WAIT: Duration = Duration::from_secs(2);

/// Writes worlds one at a time on its own thread.
#[derive(Resource)]
pub struct Saver {
    jobs: Sender<Vec<u8>>,
    done: Mutex<Receiver<bool>>,
    waiting: usize,
    since: f32,
    /// Text key of something the player should know.
    pub trouble: Option<&'static str>,
}

impl Saver {
    pub fn new(folder: PathBuf) -> Self {
        let (jobs, work) = channel::<Vec<u8>>();
        let (report, done) = channel();
        std::thread::spawn(move || {
            for world in work {
                let result = save::save(&folder, &world);
                if let Err(problem) = &result {
                    warn!("could not save: {problem}");
                }
                if report.send(result.is_ok()).is_err() {
                    return;
                }
            }
        });
        Self { jobs, done: Mutex::new(done), waiting: 0, since: 0.0, trouble: None }
    }

    fn start(&mut self, valley: &Valley) {
        self.since = 0.0;
        self.waiting += usize::from(self.jobs.send(valley.world().to_bytes()).is_ok());
    }

    fn note(&mut self, saved: bool) {
        self.waiting -= 1;
        if !saved {
            self.trouble = Some("news.saving");
        }
    }

    /// Saves and waits until it is safely on disk.
    pub fn save_now(&mut self, valley: &Valley) {
        self.start(valley);
        while self.waiting > 0 {
            let Ok(saved) = self.done.lock().unwrap().recv_timeout(LONGEST_WAIT) else { return };
            self.note(saved);
        }
    }
}

/// Reads the saved world, if there is one. Says so if something was wrong.
pub fn open(folder: &std::path::Path) -> (Option<Valley>, Option<&'static str>) {
    let read = |bytes: Vec<u8>, note| match Valley::from_bytes(&bytes) {
        Some(valley) => (Some(valley), note),
        None => (None, Some("news.damaged")),
    };
    match save::load(folder) {
        Loaded::Nothing => (None, None),
        Loaded::World(bytes) => read(bytes, None),
        Loaded::Backup(bytes) => read(bytes, Some("news.backup")),
        Loaded::Damaged => (None, Some("news.damaged")),
    }
}

/// Different for every new world.
pub fn dice() -> u32 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(SEED, |t| (t.as_millis() & 0xffff_ffff) as u32)
}

pub struct SavingPlugin;

impl Plugin for SavingPlugin {
    fn build(&self, app: &mut App) {
        let folder = folder().unwrap_or_else(|| "saves".into()).join("worlds/1");
        let (valley, trouble) = open(&folder);
        // Without a world, the player starts by making a creature.
        app.insert_resource(if valley.is_some() { Builder::default() } else { Builder::first() });
        app.insert_resource(valley.unwrap_or_else(|| Valley::new(dice())))
            .insert_resource(Saver { trouble, ..Saver::new(folder) })
            .add_systems(Last, keep);
    }
}

fn keep(
    time: Res<Time<Real>>,
    valley: Res<Valley>,
    (session, builder): (Res<Session>, Res<Builder>),
    mut saver: ResMut<Saver>,
    mut was_away: Local<bool>,
    mut exit: MessageReader<AppExit>,
) {
    let left = session.welcome_back && !*was_away;
    *was_away = session.welcome_back;
    if builder.is_first() {
        return;
    }
    if left || exit.read().next().is_some() {
        saver.save_now(&valley);
        return;
    }
    let finished: Vec<bool> = saver.done.lock().unwrap().try_iter().collect();
    finished.into_iter().for_each(|saved| saver.note(saved));
    saver.since += time.delta_secs();
    if saver.since > SAVE_EVERY && saver.waiting == 0 {
        saver.start(&valley);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::Player;
    use bevy::window::AppLifecycle;

    #[test]
    fn the_game_saves_by_itself_and_when_the_player_leaves() {
        let folder = std::env::temp_dir().join(format!("world-auto-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let mut player = Player::new();
        player.app.insert_resource(Saver { trouble: Some("news.backup"), ..Saver::new(folder.clone()) }).add_systems(Last, keep);
        player.wait(0.1);
        assert!(player.sees("The last save was damaged"));
        player.wait(SAVE_EVERY - 5.0);
        assert!(matches!(save::load(&folder), Loaded::Nothing));
        player.wait(6.0);
        for _ in 0..100 {
            std::thread::sleep(Duration::from_millis(10));
            player.wait(0.01);
            if player.get::<Saver>().waiting == 0 {
                break;
            }
        }
        let first = open(&folder).0.unwrap().world().state().tick;
        assert!(first > 100);

        player.app.world_mut().write_message(AppLifecycle::WillSuspend);
        player.wait(0.1);
        let (saved, trouble) = open(&folder);
        let saved = saved.unwrap();
        assert_eq!((saved.world().hash(), trouble), (player.get::<Valley>().world().hash(), None));
        assert!(saved.world().state().tick > first);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn nothing_is_saved_before_the_first_creature_is_done() {
        let folder = std::env::temp_dir().join(format!("world-first-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let mut player = Player::first_time();
        player.app.insert_resource(Saver::new(folder.clone())).add_systems(Last, keep);
        player.wait(SAVE_EVERY + 1.0);
        player.app.world_mut().write_message(AppLifecycle::WillSuspend);
        player.wait(0.1);
        player.press("Continue");
        player.wait(0.2);
        assert_eq!(player.state().tick, 0, "the world still waits");
        assert!(matches!(save::load(&folder), Loaded::Nothing), "the next start opens the builder again");
        player.press("Bring it to life");
        player.app.world_mut().write_message(AppLifecycle::WillSuspend);
        player.wait(0.1);
        assert!(open(&folder).0.is_some());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_world_comes_back_where_it_was_left() {
        let folder = std::env::temp_dir().join(format!("world-game-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        assert!(matches!(open(&folder), (None, None)));
        let species = sim::Species { skin: 0xffffff, ..sim::Species::STARTER };
        let valley = Valley::with_species(7, species);
        let mut saver = Saver::new(folder.clone());
        saver.save_now(&valley);
        saver.save_now(&valley);
        assert_eq!((saver.waiting, saver.trouble), (0, None));
        let (again, trouble) = open(&folder);
        let again = again.unwrap();
        assert_eq!(again.world().state().species, species);
        assert_eq!((again.world().hash(), trouble), (valley.world().hash(), None));

        std::fs::write(folder.join("world.sav"), "rubbish").unwrap();
        assert_eq!(open(&folder).1, Some("news.backup"));
        std::fs::write(folder.join("world.bak1"), "rubbish").unwrap();
        assert_eq!(open(&folder).1, Some("news.damaged"));
        // A good file that holds something else.
        save::save(&folder, b"not a world").unwrap();
        assert_eq!(open(&folder).1, Some("news.damaged"));
        std::fs::remove_dir_all(&folder).unwrap();

        // A file is in the way of the folder.
        std::fs::write(&folder, "").unwrap();
        let mut saver = Saver::new(folder.clone());
        saver.save_now(&valley);
        assert_eq!(saver.trouble, Some("news.saving"));
        std::fs::remove_file(folder).unwrap();
    }
}
