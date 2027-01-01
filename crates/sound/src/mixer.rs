//! Adds everything up, as it is heard. The sound hardware asks it for the next few milliseconds again and again.

use crate::{
    Clip, RATE,
    library::{Cue, Library, Note, Rank},
    music::{Composer, Tune},
    voice::Voice,
};
use sim::noise::Rng;
use std::sync::{Arc, mpsc::Receiver};

/// More sounds than this at once turn into mud.
pub const MOST_SOUNDS: usize = 24;
/// Music has its own room, so that it never pushes other sounds out.
const MOST_NOTES: usize = 24;
/// Softer than this is silence.
const SILENT: f32 = 0.0005;

/// A sound that goes on for as long as the camera is there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Space,
    Wind,
    Water,
    Rain,
}

/// What the world around the camera sounds like. Changes are heard slowly.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Scene {
    /// 0 stops everything at once.
    pub volume: f32,
    /// One for each `Place`, from 0 to 1.
    pub places: [f32; 4],
    pub music: f32,
    pub tune: Tune,
}

impl Scene {
    /// How loud music is in the game. It stays behind the creatures.
    pub const MUSIC: f32 = 0.7;
    pub const SILENT: Self = Self { volume: 0.0, places: [0.0; 4], music: 0.0, tune: Tune::Stars };
}

pub enum Order {
    Scene(Scene),
    Play {
        cue: Cue,
        volume: f32,
        /// From -1, left, to 1, right.
        side: f32,
    },
    /// The creatures have changed, and so has their voice.
    Voice(Arc<Voice>),
}

struct Playing {
    clip: Clip,
    at: f32,
    speed: f32,
    gains: [f32; 2],
    echo: f32,
    spoken: bool,
    rank: Rank,
    /// Samples to wait.
    wait: u32,
}

impl Playing {
    fn new(note: Note, volume: f32, side: f32, rank: Rank) -> Self {
        let angle = (side.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
        let volume = note.volume * volume;
        Self {
            clip: note.clip,
            at: 0.0,
            speed: note.speed,
            gains: [angle.cos() * volume, angle.sin() * volume],
            echo: note.echo,
            spoken: note.spoken,
            rank,
            wait: (note.after * RATE as f32) as u32,
        }
    }

    /// The next sample, or nothing when it is over.
    fn next(&mut self) -> Option<f32> {
        if self.wait > 0 {
            self.wait -= 1;
            return Some(0.0);
        }
        let k = self.at as usize;
        let (a, b) = (*self.clip.get(k)?, self.clip.get(k + 1).copied().unwrap_or(0.0));
        let part = self.at - k as f32;
        self.at += self.speed;
        Some(a + (b - a) * part)
    }
}

pub struct Mixer {
    orders: Receiver<Order>,
    library: &'static Library,
    voice: Arc<Voice>,
    scene: Scene,
    /// The volumes that are heard now. They follow the scene.
    volume: f32,
    places: [f32; 4],
    music: f32,
    /// The music gets softer while someone speaks. 1 is not at all.
    duck: f32,
    composer: Composer,
    sounds: Vec<Playing>,
    notes: Vec<Playing>,
    echo: Echo,
    at: usize,
    rng: Rng,
}

impl Mixer {
    pub fn new(orders: Receiver<Order>) -> Self {
        Self {
            orders,
            library: Library::get(),
            voice: Arc::new(Voice::new(&sim::Species::STARTER)),
            scene: Scene::SILENT,
            volume: 0.0,
            places: [0.0; 4],
            music: 0.0,
            duck: 1.0,
            composer: Composer::new(Tune::Stars),
            sounds: Vec::with_capacity(MOST_SOUNDS),
            notes: Vec::with_capacity(MOST_NOTES),
            echo: Echo::default(),
            at: 0,
            rng: Rng::new(4),
        }
    }

    /// How many short sounds are playing or about to.
    pub fn sounds(&self) -> usize {
        self.sounds.len()
    }

    fn listen(&mut self) {
        while let Ok(order) = self.orders.try_recv() {
            match order {
                Order::Scene(scene) => {
                    self.composer.play(scene.tune);
                    self.scene = scene;
                }
                Order::Voice(voice) => self.voice = voice,
                Order::Play { cue, volume, side } if self.scene.volume > 0.0 => {
                    for note in self.library.score(cue, &self.voice, &mut self.rng) {
                        add(&mut self.sounds, Playing::new(note, volume, side, cue.rank()));
                    }
                }
                Order::Play { .. } => {}
            }
        }
    }

    /// Fills `out` with left and right samples in turn. `hushed` fades out within a few
    /// milliseconds, whatever the game wants, because the app has lost the right to be heard.
    pub fn render(&mut self, out: &mut [f32], hushed: bool) {
        self.listen();
        let volume = if hushed { 0.0 } else { self.scene.volume };
        for frame in out.as_chunks_mut::<2>().0 {
            self.volume += (volume - self.volume) * 0.002;
            if volume == 0.0 && self.volume < SILENT {
                if self.volume > 0.0 {
                    // What was playing is over when the sound comes back.
                    self.volume = 0.0;
                    self.sounds.clear();
                    self.notes.clear();
                    self.echo.clear();
                }
                frame.fill(0.0);
                continue;
            }
            let heard = self.frame();
            // Loud moments are rounded off instead of cut off.
            frame[0] = (heard[0] * self.volume).tanh();
            frame[1] = (heard[1] * self.volume).tanh();
        }
    }

    fn frame(&mut self) -> [f32; 2] {
        let mut sum = [0.0; 2];
        for ((clip, now), goal) in self.library.places.iter().zip(&mut self.places).zip(self.scene.places) {
            // About half a second.
            *now += (goal - *now) * 0.00005;
            if *now > SILENT {
                // Each ear hears a different part of the same recording, which makes it wide.
                sum[0] += clip[self.at % clip.len()] * *now;
                sum[1] += clip[(self.at + clip.len() / 2) % clip.len()] * *now;
            }
        }
        self.at += 1;
        self.music += (self.scene.music - self.music) * 0.00003;
        if self.music > SILENT {
            let (notes, rng) = (&mut self.notes, &mut self.rng);
            self.composer.tick(self.library, |note| add(notes, Playing::new(note, 1.0, rng.range(-0.45, 0.45), Rank::Normal)));
        }
        // A voice close by pushes the music back a lot, and one far away only a little.
        let speaking = self.sounds.iter().filter(|p| p.spoken && p.wait == 0).map(|p| p.gains[0] + p.gains[1]).fold(0.0, f32::max);
        let goal = 1.0 - 0.5 * (speaking / 0.5).min(1.0);
        // Quick to step back and slow to return, so that it does not pump between words.
        self.duck += (goal - self.duck) * if goal < self.duck { 0.0005 } else { 0.00002 };
        let mut wet = 0.0;
        for (playing, gain) in [(&mut self.sounds, 1.0), (&mut self.notes, self.music * self.duck)] {
            playing.retain_mut(|p| {
                let Some(sample) = p.next() else { return false };
                let sample = sample * gain;
                sum[0] += sample * p.gains[0];
                sum[1] += sample * p.gains[1];
                wet += sample * p.echo * (p.gains[0] + p.gains[1]);
                true
            });
        }
        let echo = self.echo.next(wet * 0.5);
        [sum[0] + echo[0], sum[1] + echo[1]]
    }
}

/// Adds a sound. When there are too many, the least important one gives way, and among equals the one that is nearest its end.
fn add(playing: &mut Vec<Playing>, new: Playing) {
    if playing.len() == playing.capacity() {
        let left = |p: &Playing| p.clip.len() as f32 - p.at;
        let weakest = (0..playing.len())
            .min_by(|a, b| playing[*a].rank.cmp(&playing[*b].rank).then(left(&playing[*a]).total_cmp(&left(&playing[*b]))))
            .expect("the list is full");
        if playing[weakest].rank > new.rank {
            return;
        }
        playing.swap_remove(weakest);
    }
    playing.push(new);
}

/// The sound of a wide valley: many soft echoes that melt together.
struct Echo {
    combs: [[Delay; 4]; 2],
    spread: [[Delay; 2]; 2],
}

struct Delay {
    line: Vec<f32>,
    at: usize,
    dull: f32,
}

impl Delay {
    fn new(length: usize) -> Self {
        Self { line: vec![0.0; length], at: 0, dull: 0.0 }
    }

    fn comb(&mut self, input: f32) -> f32 {
        let out = self.line[self.at];
        // Far echoes lose their high tones first.
        self.dull += (out - self.dull) * 0.55;
        self.put(input + self.dull * 0.83);
        out
    }

    fn blur(&mut self, input: f32) -> f32 {
        let old = self.line[self.at];
        self.put(input + old * 0.5);
        old - input * 0.5
    }

    fn put(&mut self, value: f32) {
        self.line[self.at] = value;
        self.at = (self.at + 1) % self.line.len();
    }
}

impl Default for Echo {
    fn default() -> Self {
        let side = |extra: usize| [1693, 1867, 2053, 2251].map(|n| Delay::new(n + extra));
        let blur = |extra: usize| [605, 480].map(|n| Delay::new(n + extra));
        Self { combs: [side(0), side(31)], spread: [blur(0), blur(23)] }
    }
}

impl Echo {
    fn next(&mut self, input: f32) -> [f32; 2] {
        [0, 1].map(|ear| {
            let sum: f32 = self.combs[ear].iter_mut().map(|c| c.comb(input)).sum();
            self.spread[ear].iter_mut().fold(sum * 0.25, |x, s| s.blur(x))
        })
    }

    fn clear(&mut self) {
        for delay in self.combs.iter_mut().flatten().chain(self.spread.iter_mut().flatten()) {
            delay.line.fill(0.0);
            delay.dull = 0.0;
        }
    }
}
