//! Hands the finished sound to Android. Computers stay silent, because the game is only tested there.
//!
//! We talk to Android's own sound interface (AAudio) directly. It is asked for steady playback
//! instead of the shortest delay, because short delays are what makes sound crackle on phones.

use sound::Order;
use std::sync::mpsc::{Sender, channel};

#[cfg(not(target_os = "android"))]
pub fn open() -> Sender<Order> {
    channel().0
}

/// Whether the game has anything to play. Without it, the phone's sound hardware can sleep.
#[cfg(not(target_os = "android"))]
pub fn want(_wanted: bool) {}

#[cfg(target_os = "android")]
pub use android::{open, want};

#[cfg(target_os = "android")]
mod android {
    use super::*;
    use bevy::log::{info, warn};
    use ndk::audio::{
        AudioCallbackResult, AudioContentType, AudioError, AudioFormat, AudioPerformanceMode, AudioStream, AudioStreamBuilder, AudioUsage,
    };
    use sound::{Mixer, RATE};
    use std::{
        ffi::c_void,
        sync::{
            Arc, Condvar, Mutex,
            atomic::{AtomicBool, Ordering},
        },
        time::Duration,
    };

    /// Long enough for a fade, so that stopping does not click.
    const FADE: Duration = Duration::from_millis(40);
    const TRY_AGAIN: Duration = Duration::from_secs(3);

    struct Line {
        /// The game has something to play.
        wanted: bool,
        /// Android lets us be heard: the app is on the screen and no call is going on.
        allowed: bool,
        /// Headphones were plugged in or taken out, so the line has to be opened again.
        broken: bool,
    }

    static LINE: Mutex<Line> = Mutex::new(Line { wanted: false, allowed: false, broken: false });
    static CHANGED: Condvar = Condvar::new();
    /// A copy for the sound thread, which must never wait.
    static HUSHED: AtomicBool = AtomicBool::new(true);

    fn change(change: impl FnOnce(&mut Line)) {
        let mut line = LINE.lock().unwrap();
        change(&mut line);
        HUSHED.store(!(line.wanted && line.allowed), Ordering::Relaxed);
        CHANGED.notify_all();
    }

    pub fn want(wanted: bool) {
        change(|line| line.wanted = wanted);
    }

    /// Called by `MainActivity` when the app comes and goes, and when a call takes the sound away.
    #[unsafe(no_mangle)]
    pub extern "C" fn Java_io_github_nkoenig_worldcreation_MainActivity_soundAllowed(_env: *mut c_void, _class: *mut c_void, allowed: u8) {
        change(|line| line.allowed = allowed != 0);
    }

    pub fn open() -> Sender<Order> {
        let (sender, orders) = channel();
        std::thread::spawn(move || {
            let mixer = Arc::new(Mutex::new(Mixer::new(orders)));
            let mut stream: Option<AudioStream> = None;
            let mut line = LINE.lock().unwrap();
            loop {
                let play = line.wanted && line.allowed;
                if line.broken {
                    line.broken = false;
                    stream = None;
                } else if play && stream.is_none() {
                    drop(line);
                    match start(mixer.clone()) {
                        Ok(new) => stream = Some(new),
                        Err(problem) => {
                            warn!("no sound: {problem}");
                            std::thread::sleep(TRY_AGAIN);
                        }
                    }
                    line = LINE.lock().unwrap();
                } else if !play && stream.is_some() {
                    drop(line);
                    std::thread::sleep(FADE);
                    stream = None;
                    line = LINE.lock().unwrap();
                } else {
                    line = CHANGED.wait(line).unwrap();
                }
            }
        });
        sender
    }

    fn start(mixer: Arc<Mutex<Mixer>>) -> Result<AudioStream, AudioError> {
        let stream = AudioStreamBuilder::new()?
            .usage(AudioUsage::Game)
            .content_type(AudioContentType::Music)
            .performance_mode(AudioPerformanceMode::None)
            .format(AudioFormat::PCM_Float)
            .sample_rate(RATE as i32)
            .channel_count(2)
            .data_callback(Box::new(move |_, data, frames| {
                // Safety: Android gives room for this many frames of two floats, until the callback returns.
                let out = unsafe { std::slice::from_raw_parts_mut(data.cast::<f32>(), frames as usize * 2) };
                match mixer.try_lock() {
                    Ok(mut mixer) => mixer.render(out, HUSHED.load(Ordering::Relaxed)),
                    Err(_) => out.fill(0.0),
                }
                AudioCallbackResult::Continue
            }))
            .error_callback(Box::new(|_, problem| {
                warn!("the sound line broke: {problem}");
                change(|line| line.broken = true);
            }))
            .open_stream()?;
        stream.request_start()?;
        info!("sound: {} samples a second, {} at a time", stream.sample_rate(), stream.frames_per_burst());
        Ok(stream)
    }
}
